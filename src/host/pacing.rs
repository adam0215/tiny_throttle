//! Some Metal windows return several drawables in quick succession, then
//! withhold one for an extra refresh. Spread requests only after observing
//! this pattern. A fast display with regular arrivals stays uncapped.
use std::time::Duration;

#[derive(Default)]
pub(super) struct Pacing {
    quick: bool,
    stalls: u8,
    clear: u16,
    spacing: Duration,
}

impl Pacing {
    pub(super) fn observe(&mut self, interval: Duration, acquire: Duration) {
        // After spacing requests, part of the interval has already elapsed
        // before acquisition. A shorter wait can still miss a refresh.
        let paced = !self.spacing.is_zero();
        let burst = self.quick
            && interval >= Duration::from_millis(17)
            && acquire >= Duration::from_millis(if paced { 5 } else { 15 });
        self.quick = interval < Duration::from_millis(14);
        self.stalls = (self.stalls << 1) | u8::from(burst);

        if burst {
            self.clear = 0;
            if paced || self.stalls.count_ones() >= 2 {
                // Require two stalls within eight frames to start pacing.
                // Leave room for timer coalescing on battery power.
                self.spacing = (self.spacing + Duration::from_micros(500))
                    .clamp(Duration::from_micros(10_750), Duration::from_micros(11_100));
                self.stalls = 0;
            }
        } else if !self.spacing.is_zero() {
            self.clear += 1;
            if self.clear == 120 {
                self.clear = 0;
                self.spacing = self.spacing.saturating_sub(Duration::from_micros(500));
                if self.spacing < Duration::from_millis(9) {
                    self.spacing = Duration::ZERO;
                }
            }
        }
    }

    pub(super) fn remaining_ms(&self, elapsed: Duration) -> u32 {
        // Never carry debt across a slow frame or ask the CPU to spin.
        u32::try_from(self.spacing.saturating_sub(elapsed).as_millis()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn occasional_late_drawables_do_not_throttle_the_orchard() {
        let mut p = Pacing::default();
        for i in 0..120 {
            let (elapsed, wait) = match i {
                31 | 58 | 72 | 92 | 111 => (25, 23),
                _ => (8, 6),
            };
            p.observe(Duration::from_millis(elapsed), Duration::from_millis(wait));
            assert_eq!(p.remaining_ms(Duration::ZERO), 0);
        }
    }

    #[test]
    fn only_a_repeated_drawable_stall_spaces_the_next_request() {
        let mut p = Pacing::default();
        let ms = Duration::from_millis;
        for _ in 0..60 {
            p.observe(ms(8), ms(5));
            p.observe(ms(25), ms(1)); // slow CPU work
            p.observe(ms(17), ms(16)); // regular display cadence
        }
        assert_eq!(p.remaining_ms(Duration::ZERO), 0);
        p.observe(ms(8), ms(6));
        p.observe(ms(25), ms(22));
        assert_eq!(p.remaining_ms(Duration::ZERO), 0);
        p.observe(ms(8), ms(6));
        p.observe(ms(25), ms(22));
        assert_eq!(p.remaining_ms(ms(3)), 7);
        assert_eq!(p.remaining_ms(ms(12)), 0);
        p.observe(ms(12), ms(1));
        p.observe(ms(19), ms(8));
        assert_eq!(p.remaining_ms(ms(3)), 8);
        for _ in 0..600 {
            p.observe(ms(11), ms(1));
        }
        assert_eq!(p.remaining_ms(Duration::ZERO), 0);
    }
}
