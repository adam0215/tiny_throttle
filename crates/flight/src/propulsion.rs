//! One SI model drives the mixer, dynamics, telemetry and sound.
use glam::{Mat3, Quat, Vec3, Vec4};

use crate::{Course, GRAVITY, STEP, contact::supports};
mod inflow;

const AIR_DENSITY: f32 = 1.225;

/// Nominal 5-inch freestyle build. Loaded RPM and coefficients are estimates.
/// The training pack keeps its charge while terminal voltage follows load.
pub struct Freestyle;

impl Freestyle {
    /// Includes the pack. The mounted camera is a separate rigid payload.
    pub const FRAME_AND_PACK_KG: f32 = 0.620;
    pub const CAMERA_KG: f32 = 0.074;
    pub const CAMERA_CENTER_M: [f32; 3] = [0.041, 0., 0.047];
    pub const CAMERA_TILT_DEG: f32 = 25.;
    pub const CAMERA_SIDE_M: f32 = 0.038;
    pub const MASS_KG: f32 = Self::FRAME_AND_PACK_KG + Self::CAMERA_KG;
    pub const ARM_X_M: f32 = 0.075;
    pub const ARM_Y_M: f32 = 0.084;
    pub const PROP_RADIUS_M: f32 = 0.0635;
    const ROTOR_AREA_M2: f32 =
        4. * core::f32::consts::PI * Self::PROP_RADIUS_M * Self::PROP_RADIUS_M;
    pub const HEIGHT_TO_GROUND_M: f32 = 0.045;
    pub const CELLS: u8 = 6;
    pub const CAPACITY_MAH: u16 = 1400;
    pub const MOTOR_KV: f32 = 1850.;
    pub const NOMINAL_V: f32 = Self::CELLS as f32 * 3.7;
    pub const MAX_RPM: f32 = Self::MOTOR_KV * Self::NOMINAL_V * 0.74;
    pub const HOVER_STICK: f32 = 0.30;

    // Static bench coefficient at nominal pack voltage.
    const THRUST_N_PER_RPM2: f32 = 1.4712852e-8;
    pub const MAX_MOTOR_N: f32 = Self::THRUST_N_PER_RPM2 * Self::MAX_RPM * Self::MAX_RPM;
    pub(super) const CENTRE_M: Vec3 = {
        let [x, y, z] = Self::CAMERA_CENTER_M;
        let share = Self::CAMERA_KG / Self::MASS_KG;
        Vec3::new(x * share, y * share, z * share)
    };

    // Parallel-axis theorem for a rigid frame and a uniform cube about
    // their common centre. The high forward mount couples roll and yaw.
    pub(super) const INERTIA_KG_M2: Mat3 = {
        let [x, y, z] = Self::CAMERA_CENTER_M;
        let reduced = Self::FRAME_AND_PACK_KG * Self::CAMERA_KG / Self::MASS_KG;
        let cube = Self::CAMERA_KG * Self::CAMERA_SIDE_M * Self::CAMERA_SIDE_M / 6.;
        let xx = 0.0024 + cube + reduced * (y * y + z * z);
        let yy = 0.0027 + cube + reduced * (x * x + z * z);
        let zz = 0.0040 + cube + reduced * (x * x + y * y);
        let xy = -reduced * x * y;
        let xz = -reduced * x * z;
        let yz = -reduced * y * z;
        Mat3::from_cols(
            Vec3::new(xx, xy, xz),
            Vec3::new(xy, yy, yz),
            Vec3::new(xz, yz, zz),
        )
    };
    pub(super) const REACTION_NM_PER_N: f32 = 0.016;
    const TORQUE_ARMS: Vec3 = Vec3::new(Self::ARM_Y_M, Self::ARM_X_M, Self::REACTION_NM_PER_N);
    const SPIN_UP_S: f32 = 0.016;
}

// Motor order is front-left, front-right, rear-left, rear-right.
// Torque = arm × upward thrust plus opposite reaction on each diagonal.
const ROLL: Vec4 = Vec4::new(1., -1., 1., -1.);
const PITCH: Vec4 = Vec4::new(-1., -1., 1., 1.);
const YAW: Vec4 = Vec4::new(1., -1., -1., 1.);

/// Air mode. Move collective up or down to preserve torque even at idle or
/// full throttle. Scale only if the requested differential exceeds the rails.
fn mix(collective: f32, torque_nm: Vec3) -> (Vec4, bool) {
    let fraction = torque_nm / (4. * Freestyle::MAX_MOTOR_N * Freestyle::TORQUE_ARMS);
    let delta = ROLL * fraction.x + PITCH * fraction.y + YAW * fraction.z;
    // Move the collective's line of action through the loaded centre of mass.
    // At the upper rail the front motors run out of headroom first.
    let trim = Vec4::ONE - PITCH * (Freestyle::CENTRE_M.x / Freestyle::ARM_X_M)
        + ROLL * (Freestyle::CENTRE_M.y / Freestyle::ARM_Y_M);
    let low = -(delta / trim).min_element();
    let high = ((Vec4::ONE - delta) / trim).min_element();
    let command = delta + trim * collective.min(high).max(low);
    let peak = command.max_element();
    (command.max(Vec4::ZERO) / peak.max(1.), low > high)
}

fn moment_nm(lift: Vec4) -> Vec3 {
    let moments = Vec3::new(ROLL.dot(lift), PITCH.dot(lift), YAW.dot(lift));
    moments * Freestyle::TORQUE_ARMS - Freestyle::CENTRE_M.cross(Vec3::Z * lift.element_sum())
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Motors {
    pub rpm: Vec4,
    pub pack: crate::pack::Pack,
    pub saturated: bool,
    pub airflow: [f32; 2],
    wake: Vec4,
    seed: u32,
}

impl Motors {
    pub(super) fn step(
        &mut self,
        collective: f32,
        torque_nm: Vec3,
        local_velocity: Vec3,
        boundary: Boundary,
    ) -> (Vec3, Vec3) {
        let dt = STEP.as_secs_f32();
        // The ESC compensates voltage until it runs out of duty cycle.
        let rail = (self.pack.volts() / Freestyle::NOMINAL_V).min(1.);
        let available = rail * rail;
        let (command, saturated) = mix(collective / available, torque_nm / available);
        self.saturated = saturated;
        let target = command.sqrt() * (rail * Freestyle::MAX_RPM);
        self.rpm += (target - self.rpm) * (dt / (Freestyle::SPIN_UP_S + dt));

        let force = self.rpm * self.rpm * Freestyle::THRUST_N_PER_RPM2;
        let coupling = inflow::interference(local_velocity, force);
        let static_load = force / Freestyle::MAX_MOTOR_N;
        // An advancing prop unloads, while accelerating the rotor also
        // draws torque. A coasting motor cannot charge the training pack.
        let axial = 1. - (local_velocity.z * 0.004).clamp(-0.126, 0.053);
        let spin = (command * available - static_load) * 0.167;
        let load =
            (static_load * coupling * axial + spin).clamp(Vec4::ZERO, command * available * 1.25);
        self.pack.step(self.rpm, load);
        let total = force.element_sum();
        let (wash, exposure) = self.prop_wash(local_velocity, total);
        let lift = force * wash * coupling * boundary.factor;
        let thrust_n = lift.element_sum();

        // Wake exposure fades as the rotors unload. Negative thrust power
        // measures braking, scaled to one aircraft weight opposing 30 m/s.
        let weight = Freestyle::MASS_KG * GRAVITY;
        self.airflow = [
            exposure * (total / weight).min(1.),
            (-local_velocity.z * thrust_n / (30. * weight)).clamp(0., 1.),
        ];
        let lateral = boundary
            .draw
            .into_iter()
            .zip(lift.to_array())
            .fold(Vec3::ZERO, |v, (draw, n)| v + draw * n);
        (Vec3::Z * thrust_n + lateral, moment_nm(lift))
    }

    /// Descending into the slipstream spoils lift unevenly. Lateral motion
    /// leaves the wake. Filter seeded noise so each replay is reproducible.
    fn prop_wash(&mut self, v: Vec3, thrust: f32) -> (Vec4, f32) {
        let descent = (-v.z - 1.5).clamp(0., 5.) * 0.2;
        let sideways_squared = v.x * v.x + v.y * v.y;
        // The rotor can outrun its own wake. Use the instantaneous static
        // load to estimate induced speed squared, v_i² = T / (2ρA).
        // Fade only the recirculation term from 1.5 to 2 v_i. This is a
        // transition model, not an estimate of windmilling thrust.
        let induced2 = thrust / (2. * AIR_DENSITY * Freestyle::ROTOR_AREA_M2);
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
pub(super) fn rotor_cushion(p: Vec3, q: Quat, course: Course<'_>) -> Boundary {
    let forward = (q * Vec3::X) * Freestyle::ARM_X_M;
    let left = (q * Vec3::Y) * Freestyle::ARM_Y_M;
    let up = q * Vec3::Z;
    let centers = [
        p + forward + left,
        p + forward - left,
        p - forward + left,
        p - forward - left,
    ];
    // Double the axial envelope to include slopes up to 60°.
    let mut flow = [inflow::Surface::default(); 4];
    let reach = 4. * Freestyle::PROP_RADIUS_M;
    let planes = supports(centers, course, 2. * reach, reach, |low, high, part| {
        for (effect, p) in flow.iter_mut().zip(centers) {
            effect.inspect(p, up, low, high, part);
        }
    });
    let ground = Vec4::from_array(planes.map(|(gap, n)| ground_effect(gap * n.z, up.dot(n))));
    Boundary {
        factor: ground * Vec4::from_array(flow.map(inflow::Surface::lift)),
        draw: flow.map(|surface| q.conjugate() * surface.draw),
    }
}

/// Smooth, bounded ground cushion within two prop diameters of the surface.
fn ground_effect(distance: f32, alignment: f32) -> f32 {
    let proximity = (1. - distance / (4. * Freestyle::PROP_RADIUS_M)).clamp(0., 1.);
    1. + 0.20 * proximity * proximity * alignment.clamp(0., 1.)
}

pub(super) fn drag_n(velocity: Vec3) -> Vec3 {
    // Along the rotor plane, linear damping still matters at low speeds.
    // Leave the axial component quadratic so dives retain their acceleration.
    let planar = Vec3::new(velocity.x, velocity.y, 0.);
    let area_cd = Vec3::new(0.018, 0.023, 0.026);
    -0.5 * AIR_DENSITY * area_cd * velocity * velocity.abs()
        - planar * (0.32 * Freestyle::FRAME_AND_PACK_KG)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let open = motors.pack.volts();
        let air = || Boundary {
            factor: Vec4::ONE,
            draw: [Vec3::ZERO; 4],
        };
        let mut peaks = [0.; 2];
        for peak in &mut peaks {
            for _ in 0..1000 {
                motors.step(1., Vec3::ZERO, Vec3::ZERO, air());
            }
            *peak = motors.rpm.max_element();
            assert!(
                (120.0..160.0).contains(&motors.pack.amps),
                "{:?}",
                motors.pack
            );
            assert!(motors.pack.volts() < 22.2);
            assert!(*peak < Freestyle::MAX_RPM * 0.999);
            assert!(*peak > Freestyle::MAX_RPM * 0.964);
            motors.step(0., Vec3::ZERO, Vec3::ZERO, air());
            assert!(motors.rpm.max_element() > 20_000.);
            assert_eq!(motors.pack.amps, 0.);
            for _ in 0..1000 {
                motors.step(0., Vec3::ZERO, Vec3::ZERO, air());
            }
            assert!(motors.pack.amps < 0.0001);
            assert!((motors.pack.volts() - open).abs() < 0.001);
        }
        let [a, b] = peaks;
        assert!((a - b).abs() < 0.1);
    }

    #[test]
    fn mixer_keeps_torque_at_both_rails() {
        let torque = Vec3::new(0.2, -0.4, 0.03);
        for collective in [0., 0.5, 1.] {
            let (command, saturated) = mix(collective, torque);
            assert!(!saturated);
            assert!(command.min_element() >= 0. && command.max_element() <= 1.);
            let lift = command * Freestyle::MAX_MOTOR_N;
            assert!(moment_nm(lift).abs_diff_eq(torque, 1e-5));
        }
    }

    #[test]
    fn wash_is_local_to_descending_flow_and_ground_lift_is_local_to_floor() {
        let mut motors = Motors::default();
        let weight = Freestyle::MASS_KG * GRAVITY;
        assert_eq!(motors.prop_wash(Vec3::Z * 10., weight), (Vec4::ONE, 0.));
        let (wash, _) = motors.prop_wash(Vec3::NEG_Z * 8., weight);
        assert!(wash.max_element() < 1.);
        assert!(wash.min_element() < wash.max_element());
        assert!(
            motors
                .prop_wash(Vec3::new(20., 0., -8.), weight)
                .0
                .min_element()
                > 0.99
        );
        assert!(ground_effect(0.05, 1.) > 1.1);
        assert_eq!(ground_effect(0.05, -1.), 1.);
        assert_eq!(ground_effect(1., 1.), 1.);
    }

    #[test]
    fn a_deep_dive_outruns_the_hover_wake_until_the_motors_load() {
        let weight = Freestyle::MASS_KG * GRAVITY;
        let mut motors = Motors::default();
        let dive = Vec3::NEG_Z * 17.;
        assert_eq!(motors.prop_wash(dive, 0.), (Vec4::ONE, 0.));
        assert_eq!(motors.prop_wash(dive, weight), (Vec4::ONE, 0.));
        assert_eq!(motors.prop_wash(dive, 4. * weight).1, 1.);
        let mut last = 1.;
        for i in 0..=50_u16 {
            let v = Vec3::NEG_Z * (10. + 0.1 * f32::from(i));
            let exposure = motors.prop_wash(v, weight).1;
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
        let left = rotor_cushion(p, Quat::IDENTITY, course);
        assert!(left.factor.abs_diff_eq(Vec4::new(1.05, 1., 1.05, 1.), 1e-6));
        let front = rotor_cushion(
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
            rotor_cushion(p + Vec3::Z, Quat::IDENTITY, course).factor,
            Vec4::ONE
        );
        Ok(())
    }
}
