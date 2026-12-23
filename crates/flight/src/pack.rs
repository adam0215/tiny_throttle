//! Unlimited state of charge with an ohmic drop and slower polarization.
//! Coefficients describe the simulated 6S pack, not a discharge rating.
use super::{Freestyle, STEP};
use glam::Vec4;

const OPEN_V: f32 = Freestyle::CELLS as f32 * 3.95;
const OHMS: f32 = 0.012;
const POLARIZATION_OHMS: f32 = 0.005;
const RELAX_S: f32 = 0.223;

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

    /// The low-current root of I(Voc - Vpol - RI) = P, rationalized for idle.
    fn current(self, watts: f32) -> f32 {
        let emf = OPEN_V - self.polarization;
        let root = Vec4::splat((emf * emf - 4. * OHMS * watts).max(0.))
            .sqrt()
            .x;
        2. * watts / (emf + root)
    }

    /// Bound the ESCs by the same loaded rail. With headroom a single
    /// constant-power solution suffices. At full duty refine the common
    /// voltage with a fixed iteration bound, independent of motor order.
    pub(super) fn drive(&mut self, emf: Vec4, request: Vec4, resistance: f32, duty: f32) -> Vec4 {
        let desired = emf + request * resistance;
        let mut volts = OPEN_V - self.polarization;
        let mut phase = request;
        for _ in 0..6 {
            let applied = desired.min(Vec4::splat(volts * duty)).max(Vec4::ZERO);
            phase = (applied - emf) / resistance;
            // Active braking dissipates energy locally. No regeneration.
            self.amps = self.current(applied.dot(phase.max(Vec4::ZERO)));
            let terminal = self.volts();
            if desired.max_element() <= duty * terminal && desired.max_element() <= duty * volts
                || (terminal - volts).abs() < 0.0001
            {
                break;
            }
            volts += 0.8 * (terminal - volts);
        }
        let dt = STEP.as_secs_f32();
        self.polarization +=
            (POLARIZATION_OHMS * self.amps - self.polarization) * (dt / (RELAX_S + dt));
        phase
    }
}
