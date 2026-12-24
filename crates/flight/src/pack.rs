//! Unlimited state of charge with an ohmic drop and slower polarization.
use super::{STEP, drone::Battery};
use glam::Vec4;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pack {
    pub load: Vec4,
    pub amps: f32,
    polarization: f32,
}

impl Pack {
    pub(super) fn volts(self, cell: &Battery) -> f32 {
        self.at_load(cell, self.amps)
    }

    pub(super) fn at_load(self, cell: &Battery, amps: f32) -> f32 {
        cell.open_v - cell.ohms * amps - self.polarization
    }

    /// The low-current root of I(Voc - Vpol - RI) = P, rationalized for idle.
    fn current(self, cell: &Battery, watts: f32) -> f32 {
        let emf = cell.open_v - self.polarization;
        let root = Vec4::splat((emf * emf - 4. * cell.ohms * watts).max(0.))
            .sqrt()
            .x;
        2. * watts / (emf + root)
    }

    /// Bound the ESCs by the same loaded rail. With headroom a single
    /// constant-power solution suffices. At full duty refine the common
    /// voltage with a fixed iteration bound, independent of motor order.
    pub(super) fn drive(
        &mut self,
        cell: &Battery,
        emf: Vec4,
        request: Vec4,
        resistance: f32,
        duty: f32,
    ) -> Vec4 {
        let desired = emf + request * resistance;
        let mut volts = cell.open_v - self.polarization;
        let mut phase = request;
        for _ in 0..6 {
            let applied = desired.min(Vec4::splat(volts * duty)).max(Vec4::ZERO);
            phase = (applied - emf) / resistance;
            // Active braking dissipates energy locally. No regeneration.
            self.amps = self.current(cell, applied.dot(phase.max(Vec4::ZERO)));
            let terminal = self.volts(cell);
            if desired.max_element() <= duty * terminal && desired.max_element() <= duty * volts
                || (terminal - volts).abs() < 0.0001
            {
                break;
            }
            volts += 0.8 * (terminal - volts);
        }
        let dt = STEP.as_secs_f32();
        self.polarization +=
            (cell.polarization_ohms * self.amps - self.polarization) * (dt / (cell.relax_s + dt));
        phase
    }
}
