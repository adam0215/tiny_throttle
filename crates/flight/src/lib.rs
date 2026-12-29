//! Fixed simulation time. The caller supplies elapsed time, never an arbitrary physics delta.
#![no_std]
mod acro;
mod contact;
mod course;
mod drone;
mod mooring;
mod motion;
mod pack;
mod propulsion;
mod quad;
mod water;
mod wind;

pub use acro::{Gains, Input, Tune};
pub use contact::{Obstacle, SurfaceContact};
pub use course::{Cell, ContactMaterial, Course, Fixture, HeightField};
pub use drone::{Drone, Freestyle};
pub use mooring::Mooring;
pub use motion::{Body, Control, GRAVITY};
pub use quad::Quad;
pub use water::{
    Incident, Ripple, WakePatch, WaterBand, WaterCell, WaterField, WaterSample, WaveGauge,
};
pub use wind::Canopy;

use core::time::Duration;

/// One 500 Hz step. Rendering and menu updates have independent clocks.
pub const STEP: Duration = Duration::from_millis(2);
pub const MAX_STEPS: u8 = 16;
const BUDGET: Duration = STEP.saturating_mul(MAX_STEPS as u32);
const TICK_NS: u32 = STEP.subsec_nanos();

// Only convert to nanoseconds after bounding the interval. Even Duration::MAX
// keeps its full precision in the amount reported as dropped.
const _: () = assert!(BUDGET.as_secs() == 0 && TICK_NS > 0);

#[derive(Default, Debug)]
pub struct Clock {
    remainder: Duration,
}

/// Only Clock can issue steps. Consuming a batch prevents accidental double integration.
///
/// ```compile_fail
/// let mut clock = frottle_flight::Clock::default();
/// let batch = clock.advance(frottle_flight::STEP);
/// for _ in batch {}
/// for _ in batch {}
/// ```
#[derive(Debug)]
#[must_use]
pub struct Steps {
    pending: u8,
    /// Elapsed time dropped after a stall, not deferred to the next frame.
    pub dropped: Duration,
}

impl Clock {
    /// Blend from the previous to the current fixed step at display time.
    pub fn alpha(&self) -> f32 {
        self.remainder.as_secs_f32() / STEP.as_secs_f32()
    }

    pub fn advance(&mut self, elapsed: Duration) -> Steps {
        let total = self.remainder.saturating_add(elapsed);
        let ns = total.min(BUDGET).subsec_nanos();
        self.remainder = Duration::new(0, ns % TICK_NS);
        Steps {
            pending: u8::try_from(ns / TICK_NS).unwrap_or(MAX_STEPS),
            dropped: total.saturating_sub(BUDGET),
        }
    }

    /// Restore one recorded state per step. Borrow whole ticks so a direction
    /// change keeps the fractional position between the same two poses.
    pub fn rewind(&mut self, elapsed: Duration) -> Steps {
        let duration = elapsed.min(BUDGET);
        let ns = duration.saturating_sub(self.remainder).subsec_nanos();
        let pending = ns.div_ceil(TICK_NS);
        self.remainder = self.remainder + STEP * pending - duration;
        Steps {
            pending: u8::try_from(pending).unwrap_or(MAX_STEPS),
            dropped: elapsed - duration,
        }
    }
}

impl Iterator for Steps {
    type Item = Duration;

    fn next(&mut self) -> Option<Duration> {
        self.pending = self.pending.checked_sub(1)?;
        Some(STEP)
    }

    fn count(self) -> usize {
        usize::from(self.pending)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let pending = usize::from(self.pending);
        (pending, Some(pending))
    }
}

impl ExactSizeIterator for Steps {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subdivision_keeps_the_same_time() {
        let mut clock = Clock::default();
        let ticks = [1, 16, 13, 10]
            .into_iter()
            .flat_map(|ms| clock.advance(Duration::from_millis(ms)));
        assert!(ticks.eq([STEP; 20]));
    }

    #[test]
    fn interpolation_stays_between_ticks() {
        let mut clock = Clock::default();
        assert_eq!(clock.advance(Duration::from_millis(3)).count(), 1);
        assert_eq!(clock.alpha(), 0.5);
        assert_eq!(clock.advance(Duration::from_millis(1)).count(), 1);
        assert_eq!(clock.alpha(), 0.);
    }

    #[test]
    fn rewind_preserves_fractional_time_across_direction_changes() {
        let mut clock = Clock::default();
        assert_eq!(clock.advance(Duration::from_micros(15_750)).count(), 7);
        assert_eq!(clock.rewind(Duration::from_micros(9_500)).count(), 4);
        assert!((clock.alpha() - 0.125).abs() < 1e-6);
        assert_eq!(clock.rewind(Duration::from_micros(250)).count(), 0);
        assert_eq!(clock.alpha(), 0.);
        assert_eq!(clock.rewind(Duration::from_micros(1)).count(), 1);
        assert_eq!(clock.advance(Duration::from_micros(1)).count(), 1);
        assert_eq!(clock.alpha(), 0.);
        let batch = clock.rewind(Duration::MAX);
        assert_eq!(batch.dropped, Duration::MAX - STEP * u32::from(MAX_STEPS));
        assert_eq!(batch.count(), usize::from(MAX_STEPS));
    }

    #[test]
    fn suspend_does_not_create_an_unbounded_backlog() {
        let mut clock = Clock::default();
        let batch = clock.advance(Duration::MAX);
        assert_eq!(batch.dropped, Duration::MAX - BUDGET);
        assert_eq!(batch.count(), usize::from(MAX_STEPS));
        assert_eq!(clock.advance(Duration::ZERO).count(), 0);
    }

    #[test]
    fn changing_direction_keeps_the_position_to_the_nanosecond() {
        let mut clock = Clock::default();
        for start in [0, 1, 999_999, TICK_NS - 1] {
            let offset = Duration::new(0, start);
            assert_eq!(clock.advance(offset).count(), 0);
            for n in 0..MAX_STEPS {
                for fraction in [0, 1, 733_333, TICK_NS - 1] {
                    let elapsed = STEP * u32::from(n) + Duration::new(0, fraction);
                    if offset + elapsed > BUDGET {
                        continue;
                    }
                    let batch = clock.advance(elapsed);
                    assert_eq!(batch.dropped, Duration::ZERO);
                    assert_eq!(
                        STEP * u32::from(batch.pending) + clock.remainder,
                        offset + elapsed
                    );
                    assert!((0.0..1.0).contains(&clock.alpha()));
                    assert_eq!(clock.rewind(elapsed).count(), batch.count());
                    assert_eq!(clock.remainder, offset);
                }
            }
            assert_eq!(clock.rewind(offset).count(), 0);
        }
    }
}
