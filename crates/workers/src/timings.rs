//! Offscreen frame measurements only. Never pace the interactive loop.
use std::time::{Duration, Instant};

type Error = Box<dyn std::error::Error>;

// Wall time until GPU completion. An optional 60 Hz producer uses absolute
// release times. A late frame never moves the next deadline or gets dropped.
pub struct FrameTimings {
    samples: Vec<u64>,
    splits: Option<Vec<[u64; 4]>>,
    delay: Duration,
    previous: Instant,
    epoch: Instant,
    paced: bool,
}

impl FrameTimings {
    pub fn new(capacity: usize) -> Self {
        let now = Instant::now();
        let paced = std::env::var_os("TT_PACE").as_deref() == Some("60".as_ref());
        let trace = std::env::var_os("TT_FRAME_TRACE").as_deref() == Some("1".as_ref());
        Self {
            samples: Vec::with_capacity(capacity),
            splits: (paced || trace).then(|| Vec::with_capacity(capacity)),
            delay: Duration::ZERO,
            previous: now,
            epoch: now,
            paced,
        }
    }

    pub fn tracing(&self) -> bool {
        self.splits.is_some()
    }

    pub fn release(&mut self, frame: usize) {
        if frame == 0 {
            self.epoch = Instant::now();
            self.previous = self.epoch;
        }
        if self.paced {
            self.previous = self.epoch + Duration::from_secs_f64(frame as f64 / 60.);
            // The OS may coalesce a single 5 ms sleep with a timer more
            // than 2 ms later. Recheck the same deadline after each short
            // sleep. Never spin or reset the start to the wake-up time.
            for attempt in 1..=4 {
                let Some(wait) = self.previous.checked_duration_since(Instant::now()) else {
                    break;
                };
                if attempt == 4 || wait <= Duration::from_micros(90) {
                    std::thread::sleep(wait);
                    break;
                }
                std::thread::sleep(wait * 3 / 5);
            }
            self.delay = self.previous.elapsed();
        }
    }

    /// Bound the wake-up rate of offscreen probes. Completion time comes
    /// from GPU timestamps, never from this callback's delivery latency.
    pub fn until_complete(mut ready: impl FnMut() -> bool) -> Result<(), Error> {
        let start = Instant::now();
        while !ready() {
            if start.elapsed() >= Duration::from_secs(5) {
                return Err("No GPU completion within five seconds".into());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }

    pub fn count(&self) -> usize {
        self.samples.len()
    }

    pub fn finish(&mut self, measured: bool, wait_for_gpu: impl FnOnce()) -> Result<(), Error> {
        let submitted = self.splits.as_ref().map(|_| Instant::now());
        wait_for_gpu();
        let done = Instant::now();
        if measured {
            self.samples
                .push(u64::try_from((done - self.previous).as_nanos())?);
            if let (Some(series), Some(at)) = (&mut self.splits, submitted) {
                series.push([
                    u64::try_from((self.previous - self.epoch).as_nanos())?,
                    u64::try_from(self.delay.as_nanos())?,
                    u64::try_from((at - self.previous).as_nanos())?,
                    u64::try_from((done - at).as_nanos())?,
                ]);
            }
        }
        self.previous = done;
        Ok(())
    }

    pub fn save(&self, stem: &str) -> Result<(), Error> {
        crate::write_samples(&format!("{stem}.json"), &self.samples)?;
        if let Some(series) = &self.splits {
            use std::fmt::Write;
            let mut out = String::from("release_ns,start_delay_ns,through_submit_ns,wait_ns\n");
            for [start, delay, submit, wait] in series {
                writeln!(out, "{start},{delay},{submit},{wait}")?;
            }
            crate::write_flight_report(stem, &out, None)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_unpaced_lap_gets_a_new_trace_origin() -> Result<(), Error> {
        let mut clock = FrameTimings::new(2);
        clock.paced = false;
        clock.splits = Some(Vec::new());
        for _ in 0..2 {
            clock.release(0);
            clock.finish(true, || {})?;
        }
        let rows = clock.splits.ok_or("missing trace")?;
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter()
                .all(|[release, delay, ..]| *release == 0 && *delay == 0)
        );
        Ok(())
    }

    #[test]
    fn a_late_frame_keeps_its_original_deadline_after_warmup() -> Result<(), Error> {
        let mut clock = FrameTimings::new(1);
        clock.splits = Some(Vec::with_capacity(1));
        clock.paced = true;
        // Put both deadlines in the past so this test never has to sleep.
        clock.epoch = Instant::now() - Duration::from_secs(2);
        clock.release(59);
        clock.finish(false, || {})?;
        clock.release(60);
        let mut waited = 0;
        clock.finish(true, || waited += 1)?;
        assert_eq!(waited, 1);
        assert_eq!(clock.count(), 1);
        let Some([release, delay, submitted, wait]) =
            clock.splits.and_then(|rows| rows.first().copied())
        else {
            return Err("untraced sample".into());
        };
        assert_eq!(release, 1_000_000_000);
        assert!(submitted >= delay && delay >= 1_000_000_000);
        assert_eq!(clock.samples, [submitted + wait]);
        Ok(())
    }
}
