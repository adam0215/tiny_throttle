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
pub use water::{Ripple, WakePatch, WaterBand, WaterCell, WaterField, WaterSample};
pub use wind::Canopy;

use core::time::Duration;

/// One 500 Hz step. Rendering and menu updates have independent clocks.
pub const STEP: Duration = Duration::from_millis(2);
pub const MAX_STEPS: u8 = 16;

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
        let budget = STEP.saturating_mul(u32::from(MAX_STEPS));
        let mut available = total.min(budget);
        let mut pending = 0_u8;

        while let Some(rest) = available.checked_sub(STEP) {
            pending = pending.saturating_add(1);
            available = rest;
        }

        self.remainder = available;
        Steps {
            pending,
            dropped: total.saturating_sub(budget),
        }
    }

    /// Restore one recorded state per step. Borrow whole ticks so a direction
    /// change keeps the fractional position between the same two poses.
    pub fn rewind(&mut self, elapsed: Duration) -> Steps {
        let duration = elapsed.min(STEP * u32::from(MAX_STEPS));
        let mut pending = 0;
        while self.remainder < duration {
            self.remainder += STEP;
            pending += 1;
        }
        self.remainder -= duration;
        Steps {
            pending,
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
}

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
        assert!(batch.dropped > Duration::ZERO);
        assert_eq!(batch.count(), usize::from(MAX_STEPS));
        assert_eq!(clock.advance(Duration::ZERO).count(), 0);
    }
}
