//! Apple Silicon baseline captured before the Blood port. Hash the observed
//! values in tick order without retaining a flight or depending on JSON floats.
use crate::{Result, replay};
use frottle_flight::{Body, Course, Quad};
use serde::Deserialize;
use std::{fs, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reference {
    path: String,
    ticks: u32,
    crc32: u32,
}

#[derive(Default)]
pub(super) struct Fingerprint(crc32fast::Hasher);

impl Fingerprint {
    fn floats<const N: usize>(&mut self, values: [f32; N]) {
        // Normalise signed zero only. The remaining bits are significant.
        let bytes = values.map(|x| if x == 0. { [0; 4] } else { x.to_le_bytes() });
        self.0.update(bytes.as_flattened());
    }

    pub(super) fn observe(
        &mut self,
        body: &Body,
        quad: Option<&Quad>,
        course: Course<'_>,
        peak: f32,
        first: &[Option<u32>],
    ) {
        self.floats(body.position_m());
        self.floats(body.velocity_mps());
        self.floats(body.orientation_xyzw());
        let Some(q) = quad else {
            for contact in first {
                self.0.update(&contact.unwrap_or_default().to_le_bytes());
            }
            return;
        };
        self.floats(q.body_rates_dps());
        self.floats(q.rpm());
        self.floats(q.airflow());
        self.floats(q.wind_mps());
        self.floats(q.rotor_loss());
        self.floats(q.motor_load());
        self.floats(q.water_drag_ns());
        self.floats([
            q.airspeed_mps(),
            q.voltage_v(),
            q.current_a(),
            q.impact_mps(),
            peak,
            q.water_impact_mps(),
            course.at_time(q.elapsed_s()).height(q.position_m()),
        ]);
        self.0.update(&[u8::from(q.crashed())]);
    }

    pub(super) fn verify(self, ticks: u32, expected: &Reference) -> Result<()> {
        let crc = self.0.finalize();
        if (ticks, crc) != (expected.ticks, expected.crc32) {
            return Err(format!(
                "trajectory changed · expected {} ticks and {:08x}, got {ticks} and {crc:08x}",
                expected.ticks, expected.crc32
            )
            .into());
        }
        Ok(())
    }
}

pub(super) fn check() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let references: Vec<Reference> = serde_json::from_str(include_str!("../reference.json"))?;
    if references.is_empty() {
        return Err("missing reference scenarios".into());
    }
    let mut ticks = 0u64;
    for reference in &references {
        let path = &reference.path;
        let data = fs::read(root.join(path)).map_err(|e| format!("{path}: {e}"))?;
        replay::run(&data, replay::Output::Parity(reference))
            .map_err(|e| format!("{path}: {e}"))?;
        ticks += u64::from(reference.ticks);
    }
    println!(
        "{}",
        serde_json::json!({"ok":true, "trajectories":references.len(), "ticks":ticks})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_sign_is_ignored_but_one_bit_or_one_tick_changes_the_result() {
        let expected = Reference {
            path: String::new(),
            ticks: 1,
            crc32: crc32fast::hash(&[0; 4]),
        };
        let single = |x| {
            let mut crc = Fingerprint::default();
            crc.floats([x]);
            crc
        };
        assert!(single(-0.).verify(1, &expected).is_ok());
        assert!(single(f32::from_bits(1)).verify(1, &expected).is_err());
        assert!(single(0.).verify(2, &expected).is_err());
    }
}
