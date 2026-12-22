//! One SI model drives the mixer, dynamics, telemetry and sound.
use glam::{Vec3, Vec4};

use crate::{GRAVITY, STEP};

/// Nominal 5-inch freestyle build. Loaded RPM and coefficients are estimates.
/// The 6S pack holds nominal voltage indefinitely in the training world.
pub struct Freestyle;

impl Freestyle {
    pub const MASS_KG: f32 = 0.620;
    pub const ARM_X_M: f32 = 0.075;
    pub const ARM_Y_M: f32 = 0.084;
    pub const PROP_RADIUS_M: f32 = 0.0635;
    pub const HEIGHT_TO_GROUND_M: f32 = 0.045;
    pub const CELLS: u8 = 6;
    pub const CAPACITY_MAH: u16 = 1400;
    pub const MOTOR_KV: f32 = 1850.;
    pub const MAX_RPM: f32 = Self::MOTOR_KV * (Self::CELLS as f32 * 3.7) * 0.74;
    pub const HOVER_STICK: f32 = 0.30;

    // Same propeller coefficient, now about 8.94:1 at full loaded RPM.
    const THRUST_N_PER_RPM2: f32 = 1.4712852e-8;
    pub const MAX_MOTOR_N: f32 = Self::THRUST_N_PER_RPM2 * Self::MAX_RPM * Self::MAX_RPM;
    pub(super) const INERTIA_KG_M2: Vec3 = Vec3::new(0.0024, 0.0027, 0.0040);
    const REACTION_NM_PER_N: f32 = 0.016;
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
    let low = delta.min_element();
    let high = delta.max_element();
    let range = high - low;
    let applied = collective.min(1. - high).max(-low);
    ((delta + applied) / range.max(1.), range > 1.)
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Motors {
    pub rpm: Vec4,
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
        height: f32,
        upright: f32,
    ) -> (f32, Vec3) {
        let dt = STEP.as_secs_f32();
        let (command, saturated) = mix(collective, torque_nm);
        self.saturated = saturated;
        let target = command.sqrt() * Freestyle::MAX_RPM;
        self.rpm += (target - self.rpm) * (dt / (Freestyle::SPIN_UP_S + dt));

        let force = self.rpm * self.rpm * Freestyle::THRUST_N_PER_RPM2;
        let (wash, exposure) = self.prop_wash(local_velocity);
        let lift = force * wash * ground_effect(height, upright);
        let thrust_n = lift.element_sum();

        // Wake exposure fades as the rotors unload. Negative thrust power
        // measures braking, scaled to one aircraft weight opposing 30 m/s.
        let weight = Freestyle::MASS_KG * GRAVITY;
        self.airflow = [
            exposure * (force.element_sum() / weight).min(1.),
            (-local_velocity.z * thrust_n / (30. * weight)).clamp(0., 1.),
        ];
        let moments = Vec3::new(ROLL.dot(lift), PITCH.dot(lift), YAW.dot(lift));
        (thrust_n, moments * Freestyle::TORQUE_ARMS)
    }

    /// Descending into the slipstream spoils lift unevenly. Lateral motion
    /// leaves the wake. Filter seeded noise so each replay is reproducible.
    fn prop_wash(&mut self, v: Vec3) -> (Vec4, f32) {
        let descent = (-v.z - 1.5).clamp(0., 5.) * 0.2;
        let sideways_squared = v.x * v.x + v.y * v.y;
        let exposure = descent / (1. + sideways_squared / 16.);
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

/// Smooth, bounded ground cushion within two prop diameters of the surface.
fn ground_effect(height: f32, upright: f32) -> f32 {
    let proximity = (1. - height / (4. * Freestyle::PROP_RADIUS_M)).clamp(0., 1.);
    1. + 0.20 * proximity * proximity * upright.max(0.)
}

pub(super) fn drag_n(velocity: Vec3) -> Vec3 {
    // Along the rotor plane, linear damping still matters at low speeds.
    // Leave the axial component quadratic so dives retain their acceleration.
    let planar = Vec3::new(velocity.x, velocity.y, 0.);
    let area_cd = Vec3::new(0.018, 0.023, 0.026);
    -0.5 * 1.225 * area_cd * velocity * velocity.abs() - planar * (0.32 * Freestyle::MASS_KG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_keeps_torque_at_both_rails() {
        let torque = Vec3::new(0.2, -0.4, 0.03);
        for collective in [0., 0.5, 1.] {
            let (command, saturated) = mix(collective, torque);
            assert!(!saturated);
            assert!(command.min_element() >= 0. && command.max_element() <= 1.);
            let lift = command * Freestyle::MAX_MOTOR_N;
            let angular = Vec3::new(ROLL.dot(lift), PITCH.dot(lift), YAW.dot(lift));
            assert!((angular * Freestyle::TORQUE_ARMS).abs_diff_eq(torque, 1e-5));
        }
    }

    #[test]
    fn wash_is_local_to_descending_flow_and_ground_lift_is_local_to_floor() {
        let mut motors = Motors::default();
        assert_eq!(motors.prop_wash(Vec3::Z * 10.), (Vec4::ONE, 0.));
        let (wash, _) = motors.prop_wash(Vec3::NEG_Z * 8.);
        assert!(wash.max_element() < 1.);
        assert!(wash.min_element() < wash.max_element());
        assert!(motors.prop_wash(Vec3::new(20., 0., -8.)).0.min_element() > 0.99);
        assert!(ground_effect(0.05, 1.) > 1.1);
        assert_eq!(ground_effect(0.05, -1.), 1.);
        assert_eq!(ground_effect(1., 1.), 1.);
    }
}
