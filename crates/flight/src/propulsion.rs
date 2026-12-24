//! One SI model drives the mixer, dynamics, telemetry and sound.
use glam::{Quat, Vec3, Vec4};

use crate::{
    Course, GRAVITY,
    contact::supports,
    drone::{Esc, Profile},
};
mod drive;
mod inflow;

const AIR_DENSITY: f32 = 1.225;

// Motor order is front-left, front-right, rear-left, rear-right.
// Torque = arm × upward thrust plus opposite reaction on each diagonal.
const ROLL: Vec4 = Vec4::new(1., -1., 1., -1.);
const PITCH: Vec4 = Vec4::new(-1., -1., 1., 1.);
const YAW: Vec4 = Vec4::new(1., -1., -1., 1.);

/// Move collective through the loaded centre of mass. With a camera up
/// front, the forward pair runs out of headroom first.
fn trim(flight: &Profile) -> Vec4 {
    Vec4::ONE - PITCH * (flight.centre_m.x / flight.arm_x_m)
        + ROLL * (flight.centre_m.y / flight.arm_y_m)
}

/// Air mode. Move collective up or down to preserve torque even at idle or
/// full throttle. Scale only if the requested differential exceeds the rails.
fn mix(flight: &Profile, collective: f32, torque_nm: Vec3) -> (Vec4, bool) {
    let fraction = torque_nm / (4. * flight.motor.max_motor_n() * flight.torque_arms());
    let delta = ROLL * fraction.x + PITCH * fraction.y + YAW * fraction.z;
    let trim = trim(flight);
    let low = -(delta / trim).min_element();
    let high = ((Vec4::ONE - delta) / trim).min_element();
    let command = delta + trim * collective.min(high).max(low);
    let peak = command.max_element();
    (command.max(Vec4::ZERO) / peak.max(1.), low > high)
}

fn moment_nm(flight: &Profile, lift: Vec4) -> Vec3 {
    let moments = Vec3::new(ROLL.dot(lift), PITCH.dot(lift), YAW.dot(lift));
    moments * flight.torque_arms() - flight.centre_m.cross(Vec3::Z * lift.element_sum())
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Motors {
    pub rpm: Vec4,
    pub pack: crate::pack::Pack,
    pub saturated: bool,
    pub airflow: [f32; 2],
    pub rotor_loss: Vec4,
    transport: inflow::Transport,
    wake: Vec4,
    seed: u32,
}

impl Motors {
    pub(super) fn step(
        &mut self,
        flight: &Profile,
        collective: f32,
        torque_nm: Vec3,
        local_velocity: Vec3,
        boundary: Boundary,
    ) -> (Vec3, Vec3) {
        // The ESC compensates voltage until it runs out of duty cycle.
        let battery = &flight.battery;
        let supply = match flight.motor.esc {
            Esc::Limited { .. } => self.pack.volts(battery),
            // Predict the fully loaded rail instead of reacting to each
            // 2 ms current spike. A 1S pack has little voltage headroom.
            Esc::FullDuty { bench_amps } => self.pack.at_load(battery, 4. * bench_amps),
        };
        let rail = (supply / battery.full_speed_v).min(1.);
        let available = rail * rail;
        let (command, saturated) = mix(flight, collective / available, torque_nm / available);
        self.saturated = saturated;
        let target = command.sqrt() * (rail * flight.motor.max_rpm);
        let previous = self.rpm * self.rpm * flight.motor.thrust_n_per_rpm2;
        let coupling = self
            .transport
            .step(flight, local_velocity, previous, self.wake);
        self.rotor_loss = Vec4::ONE - coupling;
        let axial = 1. - (local_velocity.z * 0.004).clamp(-0.126, 0.053);
        self.rpm = drive::advance(flight, &mut self.pack, self.rpm, target, coupling * axial);
        let force = self.rpm * self.rpm * flight.motor.thrust_n_per_rpm2;
        let total = force.element_sum();
        let (wash, exposure) = self.prop_wash(flight, local_velocity, total);
        let lift = force * wash * coupling * boundary.factor;
        let thrust_n = lift.element_sum();

        // Wake exposure fades as the rotors unload. Negative thrust power
        // measures braking, scaled to one aircraft weight opposing 30 m/s.
        let weight = flight.mass_kg * GRAVITY;
        self.airflow = [
            exposure * (total / weight).min(1.),
            (-local_velocity.z * thrust_n / (30. * weight)).clamp(0., 1.),
        ];
        let lateral = boundary
            .draw
            .into_iter()
            .zip(lift.to_array())
            .fold(Vec3::ZERO, |v, (draw, n)| v + draw * n);
        let mut torque = moment_nm(flight, lift);
        torque.z = YAW.dot(drive::shaft_torque(&flight.motor, force) * coupling * axial * wash);
        (Vec3::Z * thrust_n + lateral, torque)
    }

    /// Descending into the slipstream spoils lift unevenly. Lateral motion
    /// leaves the wake. Filter seeded noise so each replay is reproducible.
    fn prop_wash(&mut self, flight: &Profile, v: Vec3, thrust: f32) -> (Vec4, f32) {
        let descent = (-v.z - 1.5).clamp(0., 5.) * 0.2;
        let sideways_squared = v.x * v.x + v.y * v.y;
        // The rotor can outrun its own wake. Use the instantaneous static
        // load to estimate induced speed squared, v_i² = T / (2ρA).
        // Fade only the recirculation term from 1.5 to 2 v_i. This is a
        // transition model, not an estimate of windmilling thrust.
        let induced2 = thrust / (2. * AIR_DENSITY * flight.disc_area_m2());
        let axial2 = v.z * v.z;
        let retained = if axial2 >= 4. * induced2 {
            0.
        } else if axial2 <= 2.25 * induced2 {
            1.
        } else {
            let t = (4. - axial2 / induced2) / 1.75;
            t * t * (3. - 2. * t)
        };
        let exposure = descent * retained / (1. + sideways_squared / 16.);
        let noise = Vec4::from_array([(); 4].map(|()| {
            self.seed = self
                .seed
                .wrapping_mul(1_664_525)
                .wrapping_add(1_013_904_223);
            let [first, ..] = self.seed.to_be_bytes();
            f32::from(first) * (2. / 255.) - 1.
        }));
        self.wake += (noise - self.wake) * 0.18;
        (Vec4::ONE + exposure * (0.32 * self.wake - 0.10), exposure)
    }
}

pub(super) struct Boundary {
    factor: Vec4,
    draw: [Vec3; 4],
}

/// Trace the rotor centres in mixer order. On a bank the shortest gap
/// to the local plane is its vertical distance times the normal's Z.
/// Retain the calibrated envelope on level ground at equal rotor height.
pub(super) fn rotor_cushion(flight: &Profile, p: Vec3, q: Quat, course: Course<'_>) -> Boundary {
    let forward = (q * Vec3::X) * flight.arm_x_m;
    let left = (q * Vec3::Y) * flight.arm_y_m;
    let up = q * Vec3::Z;
    let centers = [
        p + forward + left,
        p + forward - left,
        p - forward + left,
        p - forward - left,
    ];
    // Double the axial envelope to include slopes up to 60°.
    let mut flow = [inflow::Surface::default(); 4];
    let reach = 4. * flight.prop_radius_m;
    let planes = supports(centers, course, 2. * reach, reach, |low, high, part| {
        for (effect, p) in flow.iter_mut().zip(centers) {
            effect.inspect(flight.prop_radius_m, p, up, low, high, part);
        }
    });
    let ground =
        Vec4::from_array(planes.map(|(gap, n)| ground_effect(reach, gap * n.z, up.dot(n))));
    Boundary {
        factor: ground * Vec4::from_array(flow.map(inflow::Surface::lift)),
        draw: flow.map(|surface| q.conjugate() * surface.draw),
    }
}

/// Smooth, bounded ground cushion within two prop diameters of the surface.
fn ground_effect(reach: f32, distance: f32, alignment: f32) -> f32 {
    let proximity = (1. - distance / reach).clamp(0., 1.);
    1. + 0.20 * proximity * proximity * alignment.clamp(0., 1.)
}

pub(super) fn drag_n(flight: &Profile, velocity: Vec3) -> Vec3 {
    // Along the rotor plane, linear damping still matters at low speeds.
    // Leave the axial component quadratic so dives retain their acceleration.
    let planar = Vec3::new(velocity.x, velocity.y, 0.);
    -0.5 * AIR_DENSITY * flight.area_cd * velocity * velocity.abs() - planar * flight.planar_drag
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Drone, Freestyle};
    const FIVE: &Profile = Drone::Freestyle.profile();

    #[test]
    fn camera_moves_the_balance_point_and_couples_roll_and_yaw() {
        assert!(Freestyle::CENTRE_M.abs_diff_eq(Vec3::new(0.004372, 0., 0.005012), 1e-6));
        let inertia = Freestyle::INERTIA_KG_M2;
        let roll = inertia * Vec3::X;
        assert!(roll.abs_diff_eq(Vec3::new(0.002564, 0., -0.000127), 1e-6));
        assert!((inertia.y_axis.y - 0.002975).abs() < 1e-6);
        assert!((inertia.z_axis.z - 0.004129).abs() < 1e-6);
        assert_eq!(inertia.transpose(), inertia);
    }

    #[test]
    fn loaded_voltage_limits_rpm_and_recovers_without_charge_depletion() {
        let mut motors = Motors::default();
        let open = motors.pack.volts(&FIVE.battery);
        let air = || Boundary {
            factor: Vec4::ONE,
            draw: [Vec3::ZERO; 4],
        };
        let mut peaks = [0.; 2];
        for peak in &mut peaks {
            for _ in 0..1000 {
                motors.step(FIVE, 1., Vec3::ZERO, Vec3::ZERO, air());
            }
            *peak = motors.rpm.max_element();
            assert!(
                (89.0..94.0).contains(&motors.pack.amps),
                "{:?}",
                motors.pack
            );
            assert!(motors.pack.volts(&FIVE.battery) < 22.2);
            assert!(*peak < Freestyle::MAX_RPM * 0.999);
            assert!(*peak > Freestyle::MAX_RPM * 0.964);
            motors.step(FIVE, 0., Vec3::ZERO, Vec3::ZERO, air());
            assert!(motors.rpm.max_element() > 20_000.);
            assert_eq!(motors.pack.amps, 0.);
            for _ in 0..1000 {
                motors.step(FIVE, 0., Vec3::ZERO, Vec3::ZERO, air());
            }
            assert!(motors.pack.amps < 0.0001);
            assert!((motors.pack.volts(&FIVE.battery) - open).abs() < 0.001);
        }
        let [a, b] = peaks;
        assert!((a - b).abs() < 0.1);
    }

    #[test]
    fn whoop_loaded_thrust_tracks_the_four_volt_bench_and_cell_sag() {
        let frame = Drone::Whoop.profile();
        let bench_ratio = 4. * 37.2 / 24.51;
        let weight = frame.mass_kg * GRAVITY;
        assert!((4. * frame.motor.max_motor_n() / weight - bench_ratio).abs() < 1e-5);

        let mut motors = Motors::default();
        let mut thrust = 0.;
        for _ in 0..1000 {
            let air = Boundary {
                factor: Vec4::ONE,
                draw: [Vec3::ZERO; 4],
            };
            let (force, torque) = motors.step(frame, 1., Vec3::ZERO, Vec3::ZERO, air);
            assert!(torque.length() < 1e-6);
            thrust = force.z;
        }
        // 4.35 V open circuit, about 20 A at 28 milliohms. The ESC
        // targets about 3.79/4 of bench speed, thrust varies as speed².
        let loaded = bench_ratio * (3.79 / 4.) * (3.79 / 4.);
        assert!(
            (thrust / weight - loaded).abs() < 0.1,
            "{}",
            thrust / weight
        );
        assert!((17.0..20.6).contains(&motors.pack.amps));
    }

    #[test]
    fn whoop_wake_and_floor_effect_follow_the_smaller_discs() {
        let frame = Drone::Whoop.profile();
        let mut motors = Motors::default();
        let weight = frame.mass_kg * GRAVITY;
        // Hover disc loading gives induced speeds of 5.70 m/s and 7.40 m/s.
        let dive = Vec3::NEG_Z * 12.;
        assert_eq!(motors.prop_wash(frame, dive, weight), (Vec4::ONE, 0.));
        assert!(motors.prop_wash(FIVE, dive, FIVE.mass_kg * GRAVITY).1 > 0.8);
        assert_eq!(motors.prop_wash(frame, dive, 3. * weight).1, 1.);
        let lift = |z| rotor_cushion(frame, Vec3::Z * z, Quat::IDENTITY, Course::default()).factor;
        assert!(lift(0.031).abs_diff_eq(Vec4::splat(1.05), 1e-6));
        assert_eq!(lift(0.063), Vec4::ONE);
    }

    #[test]
    fn mixer_keeps_torque_at_both_rails() {
        let torque = Vec3::new(0.2, -0.4, 0.03);
        for collective in [0., 0.5, 1.] {
            let (command, saturated) = mix(FIVE, collective, torque);
            assert!(!saturated);
            assert!(command.min_element() >= 0. && command.max_element() <= 1.);
            let lift = command * Freestyle::MAX_MOTOR_N;
            assert!(moment_nm(FIVE, lift).abs_diff_eq(torque, 1e-5));
        }
    }

    #[test]
    fn wash_is_local_to_descending_flow_and_ground_lift_is_local_to_floor() {
        let mut motors = Motors::default();
        let weight = Freestyle::MASS_KG * GRAVITY;
        assert_eq!(
            motors.prop_wash(FIVE, Vec3::Z * 10., weight),
            (Vec4::ONE, 0.)
        );
        let (wash, _) = motors.prop_wash(FIVE, Vec3::NEG_Z * 8., weight);
        assert!(wash.max_element() < 1.);
        assert!(wash.min_element() < wash.max_element());
        assert!(
            motors
                .prop_wash(FIVE, Vec3::new(20., 0., -8.), weight)
                .0
                .min_element()
                > 0.99
        );
        assert!(ground_effect(4. * FIVE.prop_radius_m, 0.05, 1.) > 1.1);
        assert_eq!(ground_effect(4. * FIVE.prop_radius_m, 0.05, -1.), 1.);
        assert_eq!(ground_effect(4. * FIVE.prop_radius_m, 1., 1.), 1.);
    }

    #[test]
    fn a_deep_dive_outruns_the_hover_wake_until_the_motors_load() {
        let weight = Freestyle::MASS_KG * GRAVITY;
        let mut motors = Motors::default();
        let dive = Vec3::NEG_Z * 17.;
        assert_eq!(motors.prop_wash(FIVE, dive, 0.), (Vec4::ONE, 0.));
        assert_eq!(motors.prop_wash(FIVE, dive, weight), (Vec4::ONE, 0.));
        assert_eq!(motors.prop_wash(FIVE, dive, 4. * weight).1, 1.);
        let mut last = 1.;
        for i in 0..=50_u16 {
            let v = Vec3::NEG_Z * (10. + 0.1 * f32::from(i));
            let exposure = motors.prop_wash(FIVE, v, weight).1;
            assert!((0. ..=last).contains(&exposure));
            last = exposure;
        }
        assert_eq!(last, 0.);
    }

    #[test]
    fn only_rotors_above_a_partial_deck_receive_extra_lift() -> Result<(), &'static str> {
        let deck = crate::Fixture::new([0., 1., 1.], [2.; 3], Quat::IDENTITY.into(), false)
            .ok_or("deck")?;
        let course = Course {
            parts: &[deck],
            ..Course::default()
        };
        let p = Vec3::new(0., 0., 2.127);
        // Halfway through the 254 mm envelope gives 0.20 × 0.5².
        let left = rotor_cushion(FIVE, p, Quat::IDENTITY, course);
        assert!(left.factor.abs_diff_eq(Vec4::new(1.05, 1., 1.05, 1.), 1e-6));
        let front = rotor_cushion(
            FIVE,
            p,
            Quat::from_rotation_z(core::f32::consts::FRAC_PI_2),
            course,
        );
        assert!(
            front
                .factor
                .abs_diff_eq(Vec4::new(1.05, 1.05, 1., 1.), 1e-6)
        );
        assert_eq!(
            rotor_cushion(FIVE, p + Vec3::Z, Quat::IDENTITY, course).factor,
            Vec4::ONE
        );
        Ok(())
    }
}
