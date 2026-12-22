//! Diagnostics use the last 120 displayed frame intervals. The queue callback
//! measures time until completion is observed, including polling delay.

use std::fmt::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use arrayvec::{ArrayString, ArrayVec};

const WINDOW: usize = 120;
const REFRESH: Duration = Duration::from_millis(250);
const GPU_INTERVAL: Duration = Duration::from_millis(500);
type Lines = [ArrayString<96>; 3];

#[derive(Default, Clone, Copy)]
struct Sample {
    frame: f32,
    simulation: f32,
    submission: f32,
    dropped: f32,
    pad_age: Option<f32>,
}

#[derive(Default)]
struct Completion {
    pending: AtomicBool,
    micros: AtomicU64,
}

#[derive(Default)]
pub(crate) struct Metrics {
    current: Sample,
    after_sim: Option<Instant>,
    history: ArrayVec<Sample, WINDOW>,
    cursor: usize,
    completion: Arc<Completion>,
    probe_time: Option<Instant>,
    refresh_time: Option<Instant>,
    display: Lines,
}

fn ms(duration: Duration) -> f32 {
    duration.as_secs_f32() * 1000.0
}

impl Metrics {
    pub(crate) fn begin(&mut self, dt: Duration, report: Option<Instant>) {
        self.current = Sample {
            frame: ms(dt),
            pad_age: report.map(|at| ms(at.elapsed())),
            ..Sample::default()
        };
        self.after_sim = None;
    }

    pub(crate) fn simulated(&mut self, elapsed: Duration, dropped: Duration) {
        self.current.simulation = ms(elapsed);
        self.current.dropped = ms(dropped);
        self.after_sim = Some(Instant::now());
    }

    pub(crate) fn submitted(&mut self, queue: &wgpu::Queue) {
        let now = Instant::now();
        if let Some(start) = self.after_sim {
            self.current.submission = ms(now.saturating_duration_since(start));
        }
        self.record(now);
        // Keep at most one outstanding callback. Never poll or wait in the frame loop.
        if self
            .probe_time
            .is_none_or(|t| now.duration_since(t) >= GPU_INTERVAL)
            && !self.completion.pending.swap(true, Ordering::Acquire)
        {
            self.probe_time = Some(now);
            let result = self.completion.clone();
            queue.on_submitted_work_done(move || {
                let elapsed = u64::try_from(now.elapsed().as_micros()).unwrap_or(u64::MAX);
                result.micros.store(elapsed.max(1), Ordering::Relaxed);
                result.pending.store(false, Ordering::Release);
            });
        }
    }

    fn record(&mut self, now: Instant) {
        if self.current.frame <= 0.0 {
            return;
        }
        if let Some(slot) = self.history.get_mut(self.cursor) {
            *slot = self.current;
        } else {
            self.history.push(self.current);
        }
        self.cursor = (self.cursor + 1) % WINDOW;
        if self
            .refresh_time
            .is_none_or(|t| now.duration_since(t) >= REFRESH)
        {
            self.refresh_time = Some(now);
            self.display = self.summarize();
        }
    }

    fn summarize(&self) -> Lines {
        let mut frames = ArrayVec::<f32, WINDOW>::new();
        let mut total = Sample::default();
        for sample in &self.history {
            frames.push(sample.frame);
            total.frame += sample.frame;
            total.simulation += sample.simulation;
            total.submission += sample.submission;
            total.dropped += sample.dropped;
        }

        // Same nearest-rank p95 as cargo lab budget. Report dropped time as a
        // window sum so an occasional stall is not hidden by averaging.
        frames.sort_unstable_by(f32::total_cmp);
        let rank = frames.len() - frames.len() / 20;
        let p95 = frames
            .get(rank.saturating_sub(1))
            .copied()
            .unwrap_or_default();
        let n = frames.len().max(1) as f32;
        let mean = total.frame / n;
        let mut fps = ArrayString::new();
        let mut work = ArrayString::new();
        let mut input = ArrayString::new();
        let _ = write!(
            fps,
            "{:.0} FPS  {mean:.1} ms  P95 {p95:.1} ms",
            1000.0 / mean
        );
        let _ = write!(
            work,
            "SIM {:.2}  CPU {:.2}  QUEUE ",
            total.simulation / n,
            total.submission / n
        );
        match self.completion.micros.load(Ordering::Relaxed) {
            0 => work.push_str("--"),
            us => {
                let _ = write!(work, "{:.1}", ms(Duration::from_micros(us)));
            }
        }
        work.push_str(" ms");

        // Latest report age is meaningful even when a controller reports only changes.
        match self.current.pad_age {
            Some(age) => {
                let _ = write!(input, "PAD AGE {age:.1} ms");
            }
            None => input.push_str("PAD --"),
        }
        let _ = write!(input, "  DROP {:.1} ms", total.dropped);
        [fps, work, input]
    }

    pub(crate) fn lines(&self) -> Lines {
        self.display
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolling_window_uses_mean_interval_nearest_rank_p95_and_total_dropped_time() {
        let mut metrics = Metrics::default();
        let start = Instant::now();
        metrics.completion.micros.store(8750, Ordering::Relaxed);
        for i in 0..=120 {
            let frame = match i {
                0 => 100,
                1..=114 => 10,
                _ => 30,
            };
            metrics.begin(Duration::from_millis(frame), None);
            metrics.simulated(Duration::from_micros(450), Duration::from_millis(1));
            metrics.record(start + REFRESH * i);
        }
        let [fps, work, input] = metrics.lines();
        assert_eq!(fps.as_str(), "91 FPS  11.0 ms  P95 10.0 ms");
        assert!(work.starts_with("SIM 0.45  CPU 0.00  QUEUE 8."));
        assert_eq!(input.as_str(), "PAD --  DROP 120.0 ms");
    }
}
