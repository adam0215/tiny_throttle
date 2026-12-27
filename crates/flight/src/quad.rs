//! One acro tick. Host and headless replays use identical state and inputs.
use core::time::Duration;
use glam::{Quat, Vec3};

use crate::{
    Body, Control, Course, Drone, Input, Obstacle, STEP, Tune,
    acro::Controller,
    contact::{height_over, resolve_course},
    propulsion::{Motors, drag_n, rotor_cushion},
};

#[derive(Clone, Copy, Debug)]
pub struct Quad {
    drone: Drone,
    body: Body,
    wind: crate::wind::Wind,
    omega: Vec3,
    pid: Controller,
    motors: Motors,
    crashed: bool,
    solid: crate::SurfaceContact,
    impact: f32,
    water_impact: f32,
    water_drag: Vec3,
    flooded: bool,
    elapsed: Duration,
}

impl Quad {
    /// Level and at rest. X forward, Y left, Z up.
    pub fn new(position: [f32; 3], yaw_radians: f32) -> Self {
        Self::launch(Drone::default(), position, yaw_radians)
    }

    pub fn launch(drone: Drone, position: [f32; 3], yaw_radians: f32) -> Self {
        let mut position = Vec3::from_array(position.map(|v| if v.is_finite() { v } else { 0. }));
        position.z = position.z.max(drone.ground_height_m());
        let orientation = if yaw_radians.is_finite() {
            Quat::from_rotation_z(yaw_radians)
        } else {
            Quat::IDENTITY
        };

        Self::from_state(
            drone,
            Body {
                position,
                velocity: Vec3::ZERO,
                orientation,
            },
        )
    }

    /// Begin a recording with an existing position, velocity and attitude.
    pub fn from_body(body: Body) -> Self {
        Self::from_state(Drone::default(), body)
    }

    pub fn from_state(drone: Drone, body: Body) -> Self {
        Self {
            drone,
            body,
            wind: crate::wind::Wind::default(),
            omega: Vec3::ZERO,
            pid: Controller::default(),
            motors: Motors::default(),
            crashed: false,
            solid: crate::SurfaceContact::default(),
            impact: 0.,
            water_impact: 0.,
            water_drag: Vec3::ZERO,
            flooded: false,
            elapsed: Duration::ZERO,
        }
    }

    /// Keep weather, wave phase and the simulation clock across respawns.
    pub fn respawn(&mut self, position: [f32; 3], yaw_radians: f32) {
        *self = Self {
            elapsed: self.elapsed,
            wind: self.wind.relocated(),
            ..Self::launch(self.drone, position, yaw_radians)
        };
    }

    pub fn drone(&self) -> Drone {
        self.drone
    }

    pub fn elapsed_s(&self) -> f32 {
        self.elapsed.as_secs_f32()
    }

    /// Mean wind in world axes at 10 m, in m/s. Zero disables wind.
    pub fn set_wind(&mut self, mean_mps: [f32; 3]) {
        self.wind.set(mean_mps);
    }

    /// The local flow including gusts, shelter and terrain deflection.
    pub fn wind_mps(&self) -> [f32; 3] {
        self.wind.velocity.into()
    }

    pub fn airspeed_mps(&self) -> f32 {
        (self.body.velocity - self.wind.velocity).length()
    }

    /// Fraction of each disk's thrust lost to upstream rotors.
    pub fn rotor_loss(&self) -> [f32; 4] {
        self.motors.rotor_loss.into()
    }

    /// Relative shaft torque in motor order, normalized to static full load.
    pub fn motor_load(&self) -> [f32; 4] {
        self.motors.pack.load.into()
    }

    /// Terminal voltage of the fitted battery under load.
    pub fn voltage_v(&self) -> f32 {
        self.motors.pack.volts(&self.drone.profile().battery)
    }

    /// Combined current drawn by the motor controllers.
    pub fn current_a(&self) -> f32 {
        self.motors.pack.amps
    }

    /// Advance exactly one 500 Hz tick. A crash cuts power until respawn.
    pub fn step(&mut self, input: Input, tune: &Tune, boxes: &[Obstacle]) {
        self.step_in(input, tune, Course::flat(boxes));
    }

    pub fn step_in(&mut self, input: Input, tune: &Tune, course: Course<'_>) {
        let timestamp = self.elapsed_s();
        let course = course.at_time(timestamp);
        self.elapsed = self.elapsed.saturating_add(STEP);
        let start = self.body.position;
        let flooded = self.flooded.then_some(self.body.velocity);
        let wind = self.wind.sample(start, timestamp, course);
        let local = self.body.orientation.conjugate() * (self.body.velocity - wind);
        let flight = self.drone.profile();
        let inertia = flight.inertia;
        let angular_drag = flight.angular_drag * self.omega * self.omega.abs();
        let precession = self.omega.cross(inertia * self.omega);

        let (throttle, request) = if self.crashed {
            (0., Vec3::ZERO)
        } else {
            let accel = self
                .pid
                .command(input, tune, self.omega, self.motors.saturated);
            (
                tune.collective_for(self.drone, input.throttle),
                inertia * accel + precession,
            )
        };
        let (force, torque) = self.motors.step(
            flight,
            throttle,
            request,
            local,
            rotor_cushion(flight, start, self.body.orientation, course),
        );

        let angular_accel = inertia.inverse() * (torque - precession - angular_drag);
        let delta = angular_accel * STEP.as_secs_f32();
        let acceleration = (force + drag_n(flight, local)) / flight.mass_kg;
        let old_offset = self.body.orientation * flight.centre_m;
        self.body.step(Control::from_dynamics(
            acceleration,
            self.omega + delta * 0.5,
        ));
        // Integrate the centre of mass, then return the original frame
        // origin for the camera, collision geometry and launch points.
        self.body.position += old_offset - self.body.orientation * flight.centre_m;
        self.omega += delta;
        let contacts = resolve_course(flight, &mut self.body, start, course, flooded);
        self.solid = contacts.solid;
        self.impact = contacts.impact;
        self.water_impact = contacts.water.unwrap_or(0.);
        self.water_drag += contacts.drag_ns;
        self.flooded |= contacts.water.is_some();
        self.crashed |= self.solid.normal_mps >= flight.crash_mps || contacts.water.is_some();
        if self.flooded {
            self.omega *= 0.966;
        } else if self.crashed && self.impact > 0. {
            self.omega *= 0.9;
        }
    }

    pub fn position_m(&self) -> [f32; 3] {
        self.body.position_m()
    }

    pub fn body(&self) -> Body {
        self.body
    }

    /// Vertical distance from the centre to the nearest surface below.
    pub fn height_agl_m(&self, boxes: &[Obstacle]) -> f32 {
        height_over(self.body.position, Course::flat(boxes))
    }

    pub fn velocity_mps(&self) -> [f32; 3] {
        self.body.velocity_mps()
    }

    pub fn orientation_xyzw(&self) -> [f32; 4] {
        self.body.orientation_xyzw()
    }

    pub fn body_rates_dps(&self) -> [f32; 3] {
        self.omega.to_array().map(f32::to_degrees)
    }

    /// Front-left, front-right, rear-left, rear-right.
    pub fn rpm(&self) -> [f32; 4] {
        self.motors.rpm.to_array()
    }

    /// Last tick's loaded prop wash and opposing thrust power, each in [0, 1].
    pub fn airflow(&self) -> [f32; 2] {
        self.motors.airflow
    }

    pub fn crashed(&self) -> bool {
        self.crashed
    }

    pub fn surface_contact(&self) -> crate::SurfaceContact {
        self.solid
    }

    /// Highest approach speed along a contact normal during the last tick.
    pub fn impact_mps(&self) -> f32 {
        self.impact
    }

    /// Tangential impulse transferred to the water since launch, in N·s.
    /// Use the difference between samples to combine arbitrary tick counts.
    pub fn water_drag_ns(&self) -> [f32; 3] {
        self.water_drag.to_array()
    }

    /// Relative approach speed along the free-surface normal.
    pub fn water_impact_mps(&self) -> f32 {
        self.water_impact
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Freestyle, GRAVITY};

    fn run(quad: &mut Quad, ticks: u32, throttle: f32, axes: Vec3) {
        let input = Input {
            throttle,
            axes: axes.to_array(),
        };
        let tune = Tune::for_drone(quad.drone());
        for _ in 0..ticks {
            quad.step(input, &tune, &[]);
        }
    }

    #[test]
    fn wash_requires_loaded_rotors_and_braking_requires_opposing_thrust() {
        let mut quad = Quad::new([0., 0., 30.], 0.);
        quad.body.velocity = Vec3::NEG_Z * 8.;
        run(&mut quad, 10, 0., Vec3::ZERO);
        assert_eq!(quad.airflow(), [0., 0.]);
        run(&mut quad, 100, Freestyle::HOVER_STICK, Vec3::ZERO);
        let [wash, brake] = quad.airflow();
        assert!((0.95..=1.).contains(&wash));
        assert!((0.18..0.32).contains(&brake));
        quad.body.velocity = Vec3::new(20., 0., -8.);
        run(&mut quad, 1, Freestyle::HOVER_STICK, Vec3::ZERO);
        let [wash, brake] = quad.airflow();
        assert!(wash < 0.05 && brake > 0.2);
        quad.body.velocity = Vec3::Z * 8.;
        run(&mut quad, 1, Freestyle::HOVER_STICK, Vec3::ZERO);
        assert_eq!(quad.airflow(), [0., 0.]);
    }

    #[test]
    fn free_fall_then_motor_cut_on_impact() {
        let mut quad = Quad::new([0., 0., 10.], 0.);
        run(&mut quad, 250, 0., Vec3::ZERO);
        // Quadratic drag gives distance ln(cosh(t√(gk)))/k at t = 0.5 s,
        // with k = 0.5 × 1.225 × 0.026 / 0.694 per metre.
        assert!((quad.body.position.z - (10. - 1.2145071)).abs() < 0.001);
        assert!(!quad.crashed());
        run(&mut quad, 600, 0., Vec3::ZERO);
        assert!(quad.crashed());
        run(&mut quad, 250, 1., Vec3::X);
        assert_eq!(quad.rpm(), [0.; 4]);
        assert!(quad.body.position.z <= 0.046);
    }

    #[test]
    fn static_weight_balance_and_inverted_thrust() {
        let mut quad = Quad::new([0., 0., 20.], 0.);
        // F_front/F_total = (75 + 4.372) / 150 with distances in millimetres.
        // Splitting each pair's load and solving F = k RPM² gives this trim.
        let trim = glam::Vec4::new(11062.773, 11062.773, 10435.667, 10435.667);
        quad.motors.rpm = trim;
        run(&mut quad, 2000, Freestyle::HOVER_STICK, Vec3::ZERO);
        assert!(quad.motors.rpm.abs_diff_eq(trim, 0.02));
        assert!((quad.body.position.z - 20.).abs() < 0.001);
        assert!(quad.body.velocity.length() < 0.001);
        quad.body.orientation = Quat::from_rotation_x(core::f32::consts::PI);
        run(&mut quad, 50, Freestyle::HOVER_STICK, Vec3::ZERO);
        assert!((quad.body.velocity.z + 0.2 * GRAVITY).abs() < 0.02);
    }

    #[test]
    fn sustained_stick_tracks_target_even_at_idle_or_full_throttle() {
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            for throttle in [0., Freestyle::HOVER_STICK, 1.] {
                let mut quad = Quad::new([0., 0., 40.], 0.);
                run(&mut quad, 250, throttle, axis);
                let actual = Vec3::from_array(quad.body_rates_dps());
                let target = Vec3::from_array(Tune::default().rates) * axis;
                assert!(
                    actual.abs_diff_eq(target, 12.),
                    "{throttle} {actual:?} {target:?}"
                );
                run(&mut quad, 250, throttle, Vec3::ZERO);
                assert!(
                    quad.omega.length() < 0.12,
                    "{throttle} {axis:?} {:?}",
                    quad.body_rates_dps()
                );
            }
        }
    }

    #[test]
    fn whoop_holds_a_level_punch_on_one_sagging_cell() {
        let mut quad = Quad::launch(Drone::Whoop, [0., 0., 1.], 0.);
        assert_eq!(quad.voltage_v(), 4.35);
        for _ in 0..500 {
            run(&mut quad, 1, 1., Vec3::ZERO);
            let rate = Vec3::from_array(quad.body_rates_dps()).length();
            assert!(rate < 5., "t={} s, rate={rate}", quad.elapsed_s());
        }
        assert!(quad.body.velocity.z > 20.);
        assert!(quad.body.velocity.truncate().length() < 0.1);
        assert!((3.7..3.95).contains(&quad.voltage_v()));
        assert!((16.0..21.0).contains(&quad.current_a()));

        run(&mut quad, 500, 0., Vec3::ZERO);
        assert!(quad.voltage_v() > 4.349);
        let stamp = quad.elapsed_s();
        quad.respawn([0.; 3], 0.);
        assert_eq!(quad.drone(), Drone::Whoop);
        assert_eq!(quad.elapsed_s(), stamp);
        assert_eq!(quad.body.position.z, 0.016);
    }

    #[test]
    fn scout_retains_flip_power_but_climbs_gently_next_to_the_race_build() {
        let scout = Drone::Scout;
        let tune = Tune::for_drone(scout);
        let hover = tune.collective(tune.throttle_mid);
        assert!((2.2..2.3).contains(&(1. / hover)));
        assert!((1.02..1.035).contains(&(tune.collective(0.5) / hover)));
        let climb = |drone: Drone| {
            let mut quad = Quad::launch(drone, [0., 0., 1.55], 0.);
            run(&mut quad, 125, drone.hover_stick(), Vec3::ZERO);
            run(&mut quad, 250, 1., Vec3::ZERO);
            quad.body.velocity.z
        };
        let speed = climb(scout);
        assert!((5.0..5.6).contains(&speed));
        assert!(speed < 0.35 * climb(Drone::Whoop));
    }

    #[test]
    fn ducted_models_track_rates_and_stop_at_both_rails() {
        for drone in [Drone::Whoop, Drone::Scout] {
            check_rail_tracking(drone);
        }
    }

    fn check_rail_tracking(drone: Drone) {
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            for throttle in [0., drone.hover_stick(), 0.6, 1.] {
                let mut quad = Quad::launch(drone, [0., 0., 40.], 0.);
                let target = Vec3::from_array(Tune::for_drone(quad.drone()).rates) * axis;
                run(&mut quad, 200, throttle, axis);
                // A full-power roll crosses the aircraft's own wake.
                // Bound every transient and the tracking error over 100 ms.
                let mut mean = Vec3::ZERO;
                for _ in 0..50 {
                    run(&mut quad, 1, throttle, axis);
                    let actual = Vec3::from_array(quad.body_rates_dps());
                    assert!(
                        actual.abs_diff_eq(target, 30.),
                        "{throttle} {actual:?} {target:?}"
                    );
                    mean += actual / 50.;
                }
                assert!(
                    mean.abs_diff_eq(target, 8.),
                    "{throttle} {mean:?} {target:?}"
                );
                run(&mut quad, 250, throttle, Vec3::ZERO);
                assert!(
                    quad.omega.length() < 0.15,
                    "{throttle} {axis:?} {:?}",
                    quad.body_rates_dps()
                );
            }
        }
    }

    #[test]
    fn release_stops_rotation_without_levelling() {
        let mut quad = Quad::new([0., 0., 40.], 0.);
        run(&mut quad, 50, Freestyle::HOVER_STICK, Vec3::X);
        run(&mut quad, 125, Freestyle::HOVER_STICK, Vec3::ZERO);
        let up = quad.body.orientation * Vec3::Z;
        assert!(up.y < -0.95, "{up:?}");
        run(&mut quad, 250, Freestyle::HOVER_STICK, Vec3::ZERO);
        assert!(up.abs_diff_eq(quad.body.orientation * Vec3::Z, 0.02));
    }

    #[test]
    fn a_counter_height_drop_crashes_the_whoop_but_a_chair_height_drop_does_not() {
        for (drone, drop_m, crashed) in [
            (Drone::Whoop, 0.45, false),
            (Drone::Whoop, 0.90, true),
            (Drone::Freestyle, 0.90, false),
        ] {
            let z = drone.ground_height_m() + drop_m;
            let mut quad = Quad::launch(drone, [0., 0., z], 0.);
            run(&mut quad, 300, 0., Vec3::ZERO);
            assert!((quad.body.position.z - drone.ground_height_m()).abs() < 0.001);
            assert_eq!(quad.crashed(), crashed, "{drone:?} dropped {drop_m} m");
        }
    }

    #[test]
    fn soft_landing_and_takeoff_at_zero_yaw() {
        let mut quad = Quad::new([0., 0., 0.5], 0.);
        run(&mut quad, 300, 0., Vec3::ZERO);
        assert!(!quad.crashed());
        assert!(quad.body.position.z < 0.046);
        run(&mut quad, 100, 1., Vec3::ZERO);
        assert!(quad.body.position.z > 1.);
        assert!(quad.body.velocity.z > 10.);
    }

    #[test]
    fn landing_on_a_raised_deck_ignores_overhead_structure() {
        let boxes = [
            Obstacle {
                min: [-3., -3., 0.],
                max: [3., 3., 2.],
            },
            Obstacle {
                min: [-3., -3., 4.],
                max: [3., 3., 5.],
            },
        ];
        let mut quad = Quad::new([0., 0., 3.], 0.);
        assert_eq!(quad.height_agl_m(&boxes), 1.);
        for _ in 0..400 {
            quad.step(Input::default(), &Tune::default(), &boxes);
        }
        assert!(!quad.crashed());
        assert!((quad.height_agl_m(&boxes) - Freestyle::HEIGHT_TO_GROUND_M).abs() < 0.001);
    }

    #[test]
    fn repeated_saturation_stays_finite_and_within_motor_limits() {
        for &drone in Drone::ALL {
            let mut quad = Quad::launch(drone, [0., 0., 1200.], 0.);
            let tune = Tune {
                rates: [1500.; 3],
                ..Tune::for_drone(drone)
            };
            for tick in 0..10_000 {
                let sign = |period| if tick / period % 2 == 0 { 1. } else { -1. };
                let input = Input {
                    axes: [sign(181), sign(149), sign(213)],
                    throttle: sign(27).max(0.),
                };
                quad.step(input, &tune, &[]);
                assert!(quad.body.is_finite() && quad.body.orientation.is_normalized());
                assert!(
                    quad.rpm()
                        .into_iter()
                        .all(|rpm| (0. ..=drone.max_rpm()).contains(&rpm))
                );
            }
            assert!(!quad.crashed());
        }
    }
}
