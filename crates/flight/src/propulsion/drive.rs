//! Average electrical model over one ESC control interval. Back EMF and
//! motor torque share the SI speed constant. ESC switching is not resolved.
use super::Freestyle;
use crate::{STEP, pack::Pack};
use core::f32::consts::TAU;
use glam::Vec4;

const KT: f32 = 60. / (TAU * Freestyle::MOTOR_KV);
// Effective series resistance fitted at 24 V, including drive losses.
// This is not the measured phase-to-phase winding resistance.
const OHMS: f32 = 0.16776;
// Reserve modulation headroom above the nominal 21.02 V full-speed point.
const MAX_DUTY: f32 = 0.947;
const BURST_A: f32 = 60.;
const INERTIA_KG_M2: f32 = 3e-6;

/// Static shaft load inferred from three 24 V GF51466 bench samples.
/// Interpolate torque/thrust, holding the ratio outside the fitted span.
/// See scenarios/README.md for the electrical fit and its limitations.
pub(super) fn shaft_torque(force: Vec4) -> Vec4 {
    let fraction =
        |start, width: f32| ((force - Vec4::splat(start)) / width).clamp(Vec4::ZERO, Vec4::ONE);
    let arm = Vec4::splat(0.007939)
        + 0.00238 * fraction(8.473, 4.658)
        + 0.000639 * fraction(13.131, 3.393);
    force * arm
}

fn shaft_current(force: Vec4) -> Vec4 {
    shaft_torque(force) / KT
}

pub(super) fn advance(pack: &mut Pack, rpm: Vec4, target: Vec4, inflow: Vec4) -> Vec4 {
    let dt = STEP.as_secs_f32();
    let rpm_per_amp = KT * dt * 60. / (TAU * INERTIA_KG_M2);
    let force = rpm * rpm * Freestyle::THRUST_N_PER_RPM2;
    let drag = shaft_current(force) * inflow;
    // Keep differential commands and payload trim together during a punch.
    let acceleration = (target - rpm) * (dt / (Freestyle::SPIN_UP_S + dt) / rpm_per_amp);
    let scale = ((Vec4::splat(BURST_A) - drag) / acceleration.max(Vec4::splat(0.001)))
        .min_element()
        .clamp(0., 1.);
    let request = (drag + acceleration * scale).clamp(Vec4::splat(-BURST_A), Vec4::splat(BURST_A));
    let phase = pack.drive(rpm / Freestyle::MOTOR_KV, request, OHMS, MAX_DUTY);
    pack.load =
        (phase / shaft_current(Vec4::splat(Freestyle::MAX_MOTOR_N))).clamp(Vec4::ZERO, Vec4::ONE);
    (rpm + (phase - drag) * rpm_per_amp).clamp(Vec4::ZERO, Vec4::splat(Freestyle::MAX_RPM))
}

#[cfg(test)]
mod tests {
    use super::*;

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
            let rpm = (force / Freestyle::THRUST_N_PER_RPM2).sqrt().x;
            let phase = shaft_current(force).x;
            let applied = rpm / Freestyle::MOTOR_KV + OHMS * phase;
            let predicted = phase * applied / 24.;
            assert!(
                (predicted / amps - 1.).abs() < 0.05,
                "{grams} g: {predicted} A"
            );
            assert!(applied <= 24.001);
        }
    }

    #[test]
    fn loaded_rotors_share_bus_power_and_braking_does_not_recharge() {
        let mut pack = Pack::default();
        let rpm = Vec4::splat(30_100.);
        let load = Vec4::new(1.12, 0.95, 1.12, 0.95);
        let next = advance(&mut pack, rpm, Vec4::splat(Freestyle::MAX_RPM), load);
        assert!(next.x < next.y && next.x == next.z);
        let phase = (next - rpm) * (TAU * INERTIA_KG_M2 / (60. * KT * STEP.as_secs_f32()))
            + shaft_current(rpm * rpm * Freestyle::THRUST_N_PER_RPM2) * load;
        let watts = phase.dot(rpm / Freestyle::MOTOR_KV + OHMS * phase);
        assert!((watts - pack.volts() * pack.amps).abs() < 2.);
        let braking = advance(&mut pack, next, Vec4::ZERO, load);
        assert!(braking.cmplt(next).all());
        assert_eq!(pack.amps, 0.);
    }
}
