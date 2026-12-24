//! Average electrical model over one ESC control interval. Back EMF and
//! motor torque share the SI speed constant. ESC switching is not resolved.
use crate::{
    STEP,
    drone::{Esc, Motor, Profile, Prop},
    pack::Pack,
};
use core::f32::consts::TAU;
use glam::Vec4;

/// Static shaft load inferred from bench data. See scenarios/README.md
/// for the electrical fit, held-out samples and low-load assumptions.
pub(super) fn shaft_torque(motor: &Motor, force: Vec4) -> Vec4 {
    let fraction =
        |start, width: f32| ((force - Vec4::splat(start)) / width).clamp(Vec4::ZERO, Vec4::ONE);
    match motor.prop {
        Prop::Gf51466 => {
            let arm = Vec4::splat(0.007939)
                + 0.00238 * fraction(8.473, 4.658)
                + 0.000639 * fraction(13.131, 3.393);
            force * arm
        }
        Prop::Gf1219s => {
            // Interpolate torque directly. The decreasing torque/thrust
            // ratio would otherwise allow a negative local yaw response.
            let gf = crate::GRAVITY * 0.001;
            0.0012543 * fraction(0., 18.75 * gf)
                + 0.0001393 * fraction(18.75 * gf, 9.85 * gf)
                + 0.0002457 * fraction(28.6 * gf, 8.6 * gf)
        }
    }
}

fn shaft_current(motor: &Motor, force: Vec4) -> Vec4 {
    shaft_torque(motor, force) / motor.kt()
}

pub(super) fn advance(
    flight: &Profile,
    pack: &mut Pack,
    rpm: Vec4,
    target: Vec4,
    inflow: Vec4,
) -> Vec4 {
    let motor = &flight.motor;
    let dt = STEP.as_secs_f32();
    let rpm_per_amp = motor.kt() * dt * 60. / (TAU * motor.inertia);
    let force = rpm * rpm * motor.thrust_n_per_rpm2;
    let drag = shaft_current(motor, force) * inflow;
    // Keep differential commands and payload trim together during a punch.
    let acceleration = (target - rpm) * (dt / (motor.spin_up_s + dt) / rpm_per_amp);
    let peak = Vec4::splat(motor.burst_a);
    let emf = rpm / motor.kv;
    let (request, duty) = match motor.esc {
        Esc::Limited { duty } => {
            let scale = ((peak - drag) / acceleration.max(Vec4::splat(0.001)))
                .min_element()
                .clamp(0., 1.);
            (drag + acceleration * scale, duty)
        }
        Esc::FullDuty { .. } => {
            // Reserve enough voltage for every accelerating rotor. Reduce
            // common speed first, preserving the requested rate difference
            // even while the pack sags. Speed follows the square root of lift.
            let request = drag + acceleration;
            let load = request.clamp(Vec4::ZERO, peak).element_sum();
            let volts = pack.at_load(&flight.battery, load);
            let cap = ((Vec4::splat(volts) - emf) / motor.ohms).min(peak);
            let balance = super::trim(flight).sqrt();
            let excess = ((request - cap) / balance).max_element().max(0.);
            (request - balance * excess, 1.)
        }
    };
    let phase = pack.drive(
        &flight.battery,
        emf,
        request.clamp(-peak, peak),
        motor.ohms,
        duty,
    );
    pack.load = (phase / shaft_current(motor, Vec4::splat(motor.max_motor_n())))
        .clamp(Vec4::ZERO, Vec4::ONE);
    (rpm + (phase - drag) * rpm_per_amp).clamp(Vec4::ZERO, Vec4::splat(motor.max_rpm))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Drone, Freestyle};
    const FIVE: &Profile = Drone::Freestyle.profile();

    #[test]
    fn static_electrical_fit_includes_three_held_out_bench_points() {
        for (grams, amps) in [
            (864., 8.23),
            (1021., 11.86),
            (1208., 17.63),
            (1339., 22.48),
            (1509., 27.38),
            (1685., 35.08),
        ] {
            let force = Vec4::splat(grams * crate::GRAVITY / 1000.);
            let rpm = (force / FIVE.motor.thrust_n_per_rpm2).sqrt().x;
            let phase = shaft_current(&FIVE.motor, force).x;
            let applied = rpm / Freestyle::MOTOR_KV + FIVE.motor.ohms * phase;
            let predicted = phase * applied / 24.;
            assert!(
                (predicted / amps - 1.).abs() < 0.05,
                "{grams} g: {predicted} A"
            );
            assert!(applied <= 24.001);
        }
    }

    #[test]
    fn one_cell_drive_matches_the_0702_ii_on_three_blade_31_mm_props() {
        let motor = &Drone::Whoop.profile().motor;
        for (grams, amps) in [
            (18.75, 2.87),
            (24., 3.30),
            (28.6, 3.80),
            (32.4, 4.23),
            (37.2, 5.15),
        ] {
            let force = Vec4::splat(grams * crate::GRAVITY / 1000.);
            let rpm = (force / motor.thrust_n_per_rpm2).sqrt().x;
            let phase = shaft_current(motor, force).x;
            let applied = rpm / motor.kv + motor.ohms * phase;
            let predicted = phase * applied / 4.;
            assert!(
                (predicted / amps - 1.).abs() < 0.04,
                "{grams} g: {predicted} A"
            );
            assert!(applied <= 4.001);
        }
    }

    #[test]
    fn loaded_rotors_share_bus_power_and_braking_does_not_recharge() {
        let mut pack = Pack::default();
        let rpm = Vec4::splat(30_100.);
        let load = Vec4::new(1.12, 0.95, 1.12, 0.95);
        let next = advance(FIVE, &mut pack, rpm, Vec4::splat(Freestyle::MAX_RPM), load);
        assert!(next.x < next.y && next.x == next.z);
        let phase = (next - rpm)
            * (TAU * FIVE.motor.inertia / (60. * FIVE.motor.kt() * STEP.as_secs_f32()))
            + shaft_current(&FIVE.motor, rpm * rpm * FIVE.motor.thrust_n_per_rpm2) * load;
        let watts = phase.dot(rpm / Freestyle::MOTOR_KV + FIVE.motor.ohms * phase);
        assert!((watts - pack.volts(&FIVE.battery) * pack.amps).abs() < 2.);
        let braking = advance(FIVE, &mut pack, next, Vec4::ZERO, load);
        assert!(braking.cmplt(next).all());
        assert_eq!(pack.amps, 0.);
    }
}
