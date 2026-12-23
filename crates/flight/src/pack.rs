//! Unlimited state of charge with an ohmic drop and slower polarization.
//! Coefficients describe the simulated 6S pack, not a discharge rating.
use super::{Freestyle, STEP};
use glam::Vec4;

const OPEN_V: f32 = Freestyle::CELLS as f32 * 3.95;
const OHMS: f32 = 0.0085;
const POLARIZATION_OHMS: f32 = 0.0035;
const RELAX_S: f32 = 0.223;
const EFFICIENCY: f32 = 0.84;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pack {
    pub load: Vec4,
    pub amps: f32,
    polarization: f32,
}

impl Pack {
    pub(super) fn volts(self) -> f32 {
        OPEN_V - OHMS * self.amps - self.polarization
    }

    pub(super) fn step(&mut self, rpm: Vec4, torque_fraction: Vec4) {
        let shaft_nm = Freestyle::MAX_MOTOR_N * Freestyle::REACTION_NM_PER_N;
        let watts =
            rpm.dot(torque_fraction) * (core::f32::consts::TAU / 60.) * shaft_nm / EFFICIENCY;
        // Low-current root of I(Voc - Vpol - RI) = P, rationalized for idle.
        let emf = OPEN_V - self.polarization;
        let root = Vec4::splat((emf * emf - 4. * OHMS * watts).max(0.))
            .sqrt()
            .x;
        self.amps = 2. * watts / (emf + root);
        self.load = torque_fraction.clamp(Vec4::ZERO, Vec4::ONE);
        let dt = STEP.as_secs_f32();
        self.polarization +=
            (POLARIZATION_OHMS * self.amps - self.polarization) * (dt / (RELAX_S + dt));
    }
}
