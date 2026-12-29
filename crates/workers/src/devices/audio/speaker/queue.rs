//! The synthesizer runs at the output rate, so the callback and the queue
//! count the same stereo frames. Leave one pull plus at least 21 ms in reserve.
use super::BLOCK;

pub(super) const CAPACITY: usize = 2 * 32768 + 12 * BLOCK;

pub(super) fn depth(rate: u32, period: u32) -> usize {
    if !(8000..=768_000).contains(&rate) || !(1..=32768).contains(&period) {
        return 2048;
    }
    let reserve = (rate * 1024).div_ceil(48000);
    ((period + period.max(reserve)) as usize).next_multiple_of(BLOCK)
}

#[derive(Default)]
pub(super) struct Buffering {
    goal: usize,
    extra: usize,
    misses: u64,
    blocks: usize,
}

impl Buffering {
    pub(super) fn target(&self) -> usize {
        self.goal + self.extra
    }

    pub(super) fn pushed(&mut self) {
        self.blocks += 1;
    }

    /// A delayed shortfall report may meet a healthy queue. In that case
    /// raise the reserve, but leave the current motor tone uninterrupted.
    pub(super) fn refresh(&mut self, rate: u32, period: u32, misses: u64, queued: usize) -> bool {
        let goal = depth(rate, period);
        if self.goal != goal {
            self.goal = goal;
            self.extra = 0;
        }
        let missed = misses != self.misses;
        if missed {
            self.misses = misses;
            self.extra = (self.extra + 4 * BLOCK).min(12 * BLOCK);
            self.blocks = 0;
        } else if self.blocks * BLOCK >= rate as usize {
            self.extra = self.extra.saturating_sub(BLOCK);
            self.blocks = 0;
        }
        missed && queued == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_sample_rate_leaves_a_full_period_and_scheduling_margin() {
        assert_eq!(depth(48000, 1024), 2048);
        assert_eq!(depth(48000, 512), 1536);
        assert_eq!(depth(48000, 256), 1280);
        assert_eq!(depth(0, 0), 2048);
        for rate in [8000, 32000, 44100, 48000, 88200, 96000, 192000, 768000] {
            for period in [64, 128, 256, 480, 512, 960, 1024, 2048, 4096, 32768] {
                let goal = depth(rate, period);
                assert!(goal <= CAPACITY - 3072 && goal.is_multiple_of(BLOCK));
                assert!(goal >= 2 * period as usize);
                assert!((goal - period as usize) * 48000 >= 1024 * rate as usize);
            }
        }
    }

    #[test]
    fn only_a_live_gap_fades_and_healthy_playback_sheds_the_extra_latency() {
        let mut q = Buffering::default();
        assert!(!q.refresh(48000, 1024, 0, 0));
        assert_eq!(q.target(), 2048);
        assert!(q.refresh(48000, 1024, 1, 0));
        assert_eq!(q.target(), 3072);
        assert!(!q.refresh(48000, 1024, 2, 256));
        assert_eq!(q.target(), 4096);
        for miss in 3..=12 {
            assert!(q.refresh(48000, 1024, miss, 0));
            assert_eq!(q.target(), 5120);
        }
        for i in 1..=12 {
            for _ in 0..188 {
                q.pushed();
            }
            assert!(!q.refresh(48000, 1024, 12, 0));
            assert_eq!(q.target(), 5120 - i * BLOCK);
        }
        assert!(q.refresh(48000, 1024, 13, 0));
        assert!(!q.refresh(48000, 256, 13, 0));
        assert_eq!(q.target(), 1280);
    }
}
