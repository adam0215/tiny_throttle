//! Fixed simulation time. The caller supplies elapsed time, never an arbitrary physics delta.
#![no_std]
mod motion;

pub use motion::{Body, Control, GRAVITY};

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
/// let mut clock = tt_flight::Clock::default();
/// let batch = clock.advance(tt_flight::STEP);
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
    fn suspend_does_not_create_an_unbounded_backlog() {
        let mut clock = Clock::default();
        let batch = clock.advance(Duration::MAX);
        assert!(batch.dropped > Duration::ZERO);
        assert_eq!(batch.count(), usize::from(MAX_STEPS));
        assert_eq!(clock.advance(Duration::ZERO).count(), 0);
    }
}
