//! One monotonic clock per visit, independent of flight time, pauses and rewind.
//! The producer only tries a bounded send. Formatting, microphone setup, Opus
//! finalization and disk access are confined to the recording workers.
mod mic;
mod track;

use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc,
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};
pub use track::{Trace, read_at};

// Low bits hold the state. Each toggle changes the ticket so a late device
// callback or permission reply can only affect the take that requested it.
const STATE: u64 = 3;
const MUTED: u64 = 0;
const OPENING: u64 = 1;
const LIVE: u64 = 2;
const UNAVAILABLE: u64 = 3;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Microphone {
    #[default]
    Muted,
    Opening,
    Live,
    Unavailable,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Status {
    #[default]
    Off,
    Active(Microphone),
    Saving,
    Saved,
    Failed,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Active(_) => "On",
            Self::Off => "Off",
            Self::Saving => "Saving",
            Self::Saved => "Saved",
            Self::Failed => "Save failed",
        }
    }

    pub fn microphone(self) -> &'static str {
        match self {
            Self::Active(Microphone::Muted) => "Muted",
            Self::Active(Microphone::Live) => "Live",
            Self::Active(Microphone::Opening) => "Opening",
            Self::Active(Microphone::Unavailable) => "Unavailable",
            Self::Off | Self::Saving | Self::Saved | Self::Failed => "Off",
        }
    }
}

struct Sample<T> {
    us: u64,
    frame: T,
}

#[derive(Default)]
struct Signals {
    mic: AtomicU64,
    voice_error: AtomicBool,
    lost: AtomicU64,
    stop_us: AtomicU64,
}

impl Signals {
    fn resume(&self, request: u64, play: impl FnOnce() -> bool) -> bool {
        if self.mic.load(Ordering::Acquire) != request || self.stop_us.load(Ordering::Acquire) != 0
        {
            return false;
        }
        let started = play();
        let next = if started { request + 1 } else { request + 2 };
        self.mic
            .compare_exchange(request, next, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
            && started
    }

    fn interrupt(&self, live: u64) {
        if self
            .mic
            .compare_exchange(live, live + 1, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            self.voice_error.store(true, Ordering::Release);
        }
    }
}

struct Feed<T> {
    origin: Instant,
    control: Arc<Signals>,
    tx: mpsc::SyncSender<Sample<T>>,
}

pub struct Recorder<T> {
    feed: Option<Feed<T>>,
    writer: Option<JoinHandle<io::Result<PathBuf>>>,
    last: Status,
}

impl<T> Default for Recorder<T> {
    fn default() -> Self {
        Self {
            feed: None,
            writer: None,
            last: Status::Off,
        }
    }
}

fn micros(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
}

pub fn directory() -> io::Result<PathBuf> {
    let home = std::env::home_dir().ok_or_else(|| io::Error::other("Missing home directory"))?;
    Ok(home.join("Library/Application Support/Tiny Throttle/Recordings"))
}

impl<T: Trace> Recorder<T> {
    pub fn toggle(&mut self) {
        if self.feed.is_some() {
            self.stop();
        } else if self.writer.is_none()
            && let Err(error) = directory().and_then(|root| self.start_in(root))
        {
            eprintln!("Cannot start debug recording: {error}");
            self.last = Status::Failed;
        }
    }

    pub fn start_in(&mut self, root: PathBuf) -> io::Result<()> {
        if self.writer.is_some() {
            return Err(io::Error::other("Recording already in progress"));
        }
        let origin = Instant::now();
        let control = Arc::new(Signals::default());
        let signals = control.clone();
        let (tx, rx) = mpsc::sync_channel(256);
        self.writer = Some(
            thread::Builder::new()
                .name("flight notes".into())
                .spawn(move || write(root, origin, &signals, rx))?,
        );
        self.feed = Some(Feed {
            origin,
            control,
            tx,
        });
        Ok(())
    }

    pub fn sample(&self, at: Instant, frame: impl FnOnce() -> T) {
        let Some(feed) = &self.feed else { return };
        let us = micros(at.saturating_duration_since(feed.origin));
        if feed.tx.try_send(Sample { us, frame: frame() }).is_err() {
            feed.control.lost.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn toggle_mic(&self) {
        if let Some(feed) = &self.feed {
            // Gate the callback immediately, independently of disk latency.
            let _ = feed
                .control
                .mic
                .try_update(Ordering::AcqRel, Ordering::Acquire, |old| {
                    if feed.control.stop_us.load(Ordering::Acquire) != 0 {
                        return None;
                    }
                    let ticket = (old & !STATE).wrapping_add(4);
                    let open = matches!(old & STATE, MUTED | UNAVAILABLE);
                    Some(ticket | if open { OPENING } else { MUTED })
                });
        }
    }
}

impl<T> Recorder<T> {
    pub fn active(&self) -> bool {
        self.feed.is_some()
    }

    pub fn status(&self) -> Status {
        if let Some(feed) = &self.feed {
            let microphone = match feed.control.mic.load(Ordering::Acquire) & STATE {
                OPENING => Microphone::Opening,
                LIVE => Microphone::Live,
                UNAVAILABLE => Microphone::Unavailable,
                _ => Microphone::Muted,
            };
            Status::Active(microphone)
        } else if self.writer.is_some() {
            Status::Saving
        } else {
            self.last
        }
    }

    pub fn poll(&mut self) {
        if self.writer.as_ref().is_some_and(JoinHandle::is_finished) {
            self.finish();
        }
    }

    pub fn stop(&mut self) {
        if let Some(feed) = self.feed.take() {
            feed.control.mic.store(MUTED, Ordering::Release);
            feed.control
                .stop_us
                .store(micros(feed.origin.elapsed()).max(1), Ordering::Release);
            // Dropping the sole sender closes even a completely full queue.
        }
    }

    /// Shutdown only. Close the gate and wait for both motion and voice.
    pub fn finish(&mut self) {
        self.stop();
        if let Some(writer) = self.writer.take() {
            self.last = match writer
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("Worker failed")))
            {
                Ok(folder) => {
                    eprintln!("Saved debug recording: {}", folder.display());
                    Status::Saved
                }
                Err(error) => {
                    eprintln!("Cannot save debug recording: {error}");
                    Status::Failed
                }
            };
        }
    }
}

impl<T> Drop for Recorder<T> {
    fn drop(&mut self) {
        self.finish();
    }
}

fn write<T: Trace>(
    root: PathBuf,
    origin: Instant,
    signals: &Arc<Signals>,
    rx: mpsc::Receiver<Sample<T>>,
) -> io::Result<PathBuf> {
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis();
    std::fs::create_dir_all(&root)?;
    let folder = root.join(format!("{id}-{}", std::process::id()));
    let mut dir = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        dir.mode(0o700);
    }
    dir.create(&folder)?;
    let mut log = BufWriter::with_capacity(
        64 * 1024,
        std::fs::File::create(folder.join("timeline.jsonl"))?,
    );
    writeln!(
        log,
        r#"{{"format":"tiny-throttle-1","clock":"monotonic_us"}}"#
    )?;
    let mut track = track::Track::new(&folder)?;
    let mut audio = None;
    let frames = (|| -> io::Result<()> {
        let mut last = Instant::now();
        loop {
            let request = signals.mic.load(Ordering::Acquire);
            if audio.is_none() && request & STATE == OPENING {
                let path = folder.clone();
                let shared = signals.clone();
                match thread::Builder::new()
                    .name("voice notes".into())
                    .spawn(move || mic::run(&path, origin, &shared))
                {
                    Ok(job) => audio = Some(job),
                    Err(_) => {
                        signals.resume(request, || false);
                        signals.voice_error.store(true, Ordering::Release);
                    }
                }
            }
            match rx.recv_timeout(Duration::from_millis(40)) {
                Ok(sample) => {
                    track.append(&mut log, sample)?;
                    last = Instant::now();
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if last.elapsed() > Duration::from_secs(1) {
                        track.flush(&mut log)?;
                    }
                }
            }
        }
        track.flush(&mut log)
    })();
    // A disk error must close the capture gate even if the host is loading
    // a world and cannot poll the writer for several seconds.
    if frames.is_err() {
        signals.mic.store(MUTED, Ordering::Release);
        signals
            .stop_us
            .store(micros(origin.elapsed()).max(1), Ordering::Release);
    }
    let voice = audio
        .map_or(Ok(()), |job| {
            job.join()
                .unwrap_or_else(|_| Err(io::Error::other("Microphone worker failed")))
        })
        .and_then(|()| {
            if signals.voice_error.load(Ordering::Acquire) {
                Err(io::Error::other("Microphone signal was interrupted"))
            } else {
                Ok(())
            }
        });
    frames?;
    writeln!(
        log,
        r#"{{"end_us":{},"dropped_frames":{},"voice_error":{}}}"#,
        signals.stop_us.load(Ordering::Acquire),
        signals.lost.load(Ordering::Relaxed),
        voice.is_err()
    )?;
    log.flush()?;
    // Even if a take failed, leave the motion index complete and seekable.
    voice?;
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_permission_cannot_start_a_second_recording() {
        let control = Arc::new(Signals::default());
        let (tx, _rx) = mpsc::sync_channel(1);
        let mut writer = Recorder::<[u32; 2]> {
            feed: Some(Feed {
                origin: Instant::now(),
                control: control.clone(),
                tx,
            }),
            writer: None,
            last: Status::Off,
        };
        writer.toggle_mic();
        let first = control.mic.load(Ordering::Acquire);
        writer.toggle_mic();
        writer.toggle_mic();
        assert_eq!(writer.status(), Status::Active(Microphone::Opening));
        let second = control.mic.load(Ordering::Acquire);
        assert_ne!(first, second);
        assert!(!control.resume(first, || unreachable!()));
        assert!(!control.resume(second, || {
            writer.toggle_mic();
            true
        }));
        assert_eq!(writer.status(), Status::Active(Microphone::Muted));
        writer.toggle_mic();
        let third = control.mic.load(Ordering::Acquire);
        assert!(!control.resume(third, || false));
        assert_eq!(writer.status(), Status::Active(Microphone::Unavailable));
        assert!(!control.voice_error.load(Ordering::Acquire));
        writer.toggle_mic();
        let fourth = control.mic.load(Ordering::Acquire);
        assert!(control.resume(fourth, || true));
        control.interrupt(first + 1);
        assert_eq!(writer.status(), Status::Active(Microphone::Live));
        assert!(!control.voice_error.load(Ordering::Acquire));
        control.interrupt(fourth + 1);
        assert_eq!(writer.status(), Status::Active(Microphone::Unavailable));
        assert!(control.voice_error.load(Ordering::Acquire));
        writer.stop();
        writer.toggle_mic();
        assert_eq!(control.mic.load(Ordering::Acquire), MUTED);
        assert!(control.stop_us.load(Ordering::Acquire) > 0);
    }

    impl Trace for [u32; 2] {
        type State = u32;
        fn pack(self, row: &mut Vec<i32>) -> u32 {
            let [world, tick] = self;
            row.push(i32::from_ne_bytes(tick.to_ne_bytes()));
            world
        }
    }

    #[test]
    fn interrupted_voice_still_leaves_seekable_motion() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("tiny-interrupted-{}", std::process::id()));
        let mut writer = Recorder::<[u32; 2]>::default();
        writer.start_in(root.clone())?;
        let feed = writer
            .feed
            .as_ref()
            .ok_or_else(|| io::Error::other("no feed"))?;
        feed.control.voice_error.store(true, Ordering::Release);
        writer.sample(feed.origin, || [3, 42]);
        writer.finish();
        assert_eq!(writer.status(), Status::Failed);
        let folder = std::fs::read_dir(&root)?
            .next()
            .ok_or_else(|| io::Error::other("no recording"))??
            .path();
        let log = std::fs::read_to_string(folder.join("timeline.jsonl"))?;
        assert!(
            log.lines()
                .last()
                .is_some_and(|s| s.contains(r#""voice_error":true"#))
        );
        assert_eq!(read_at::<u32>(&folder, Duration::ZERO)?, (3, vec![42]));
        std::fs::remove_dir_all(root)
    }

    #[test]
    fn disabled_is_lazy_and_quit_drains_frames_across_clock_resets() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("tiny-throttle-{}", std::process::id()));
        let mut writer = Recorder::<[u32; 2]>::default();
        writer.sample(Instant::now(), || {
            unreachable!("inactive recorder evaluated frame")
        });
        writer.toggle_mic();
        assert_eq!(writer.status(), Status::Off);
        writer.start_in(root.clone())?;
        assert_eq!(writer.status().microphone(), "Muted");
        // Simulate a long pause between the last pose and quitting.
        let start = Instant::now() - Duration::from_secs(8);
        writer
            .feed
            .as_mut()
            .ok_or_else(|| io::Error::other("No feed"))?
            .origin = start;
        for (i, tick) in [120, 130, 10, 0].into_iter().enumerate() {
            writer.sample(start + Duration::from_secs(i as u64), || {
                [u32::from(i > 2), tick]
            });
        }
        let worker = writer
            .writer
            .take()
            .ok_or_else(|| io::Error::other("No writer"))?;
        drop(writer);
        let path = worker
            .join()
            .map_err(|_| io::Error::other("writer failed"))??;
        assert_eq!(
            read_at::<u32>(&path, Duration::from_millis(2500))?,
            (0, vec![10])
        );
        assert_eq!(read_at::<u32>(&path, Duration::from_secs(5))?, (1, vec![0]));
        assert!(read_at::<u32>(&path, Duration::from_secs(60)).is_err());
        assert_eq!(std::fs::read_dir(&path)?.count(), 2);
        let text = std::fs::read_to_string(path.join("timeline.jsonl"))?;
        assert!(text.contains("\"dropped_frames\":0"));

        // An abrupt quit can leave a partial line after the last good pose.
        let (complete, _) = text
            .rsplit_once("{\"end_us\"")
            .ok_or_else(|| io::Error::other("No end marker"))?;
        std::fs::write(path.join("timeline.jsonl"), format!("{complete}{{\"us\":"))?;
        assert_eq!(read_at::<u32>(&path, Duration::from_secs(5))?, (1, vec![0]));

        // Corruption of the last gzip member must not hide an earlier flight.
        let motion = path.join("motion.gz");
        let mut bytes = std::fs::read(&motion)?;
        bytes.pop();
        std::fs::write(motion, bytes)?;
        assert!(read_at::<u32>(&path, Duration::from_secs(5)).is_err());
        assert_eq!(
            read_at::<u32>(&path, Duration::from_millis(2500))?,
            (0, vec![10])
        );
        std::fs::remove_dir_all(path)?;
        std::fs::remove_dir(root)
    }

    // Use a seven-second TT_RECORD=1 lap when supplied. Otherwise exercise
    // the same 40 fixed-point channels and four independent rotor angles
    // without starting a renderer or reading a pilot's recordings.
    fn synthetic_pose(n: u64) -> (serde_json::Value, Vec<i32>) {
        let t = n as f32 / 70.;
        let state = serde_json::json!({"lap": "synthetic", "size": [2560, 1440]});
        let mut row = Vec::with_capacity(44);
        for channel in 1..=40 {
            let f = channel as f32;
            let wave = (t * std::f32::consts::TAU * f / 7.).sin();
            #[expect(
                clippy::cast_possible_truncation,
                reason = "Bounded fixed-point signal"
            )]
            row.push((wave * 100_000.).round() as i32);
        }
        for rpm in [12_043., 11_951., 12_029., 11_963.] {
            let phase = (rpm * t / 60.).fract() * std::f32::consts::TAU;
            row.push(phase.to_bits().cast_signed());
        }
        (state, row)
    }

    // Only the test producer waits for space.
    #[test]
    #[ignore = "writes and seeks one hour of motion at 70 Hz"]
    fn hour_of_flight() -> io::Result<()> {
        type Pose = (serde_json::Value, Vec<i32>);
        struct Replay(Arc<Pose>);

        impl Trace for Replay {
            type State = serde_json::Value;

            fn pack(self, row: &mut Vec<i32>) -> Self::State {
                row.extend_from_slice(&self.0.1);
                self.0.0.clone()
            }
        }

        let source = std::env::var_os("TT_TRACE").map(PathBuf::from);
        let root = std::env::temp_dir().join(format!("tiny-throttle-soak-{}", std::process::id()));
        let mut lap = Vec::new();
        for n in 0..490 {
            let at = Duration::from_micros(n * 1_000_000 / 70);
            let pose = match &source {
                Some(path) => read_at(path, at)?,
                None => synthetic_pose(n),
            };
            lap.push(Arc::new(pose));
        }

        let writer = Arc::new(Signals::default());
        let signals = writer.clone();
        let base = root.clone();
        let (tx, rx) = mpsc::sync_channel(256);
        let start = Instant::now();
        let job = thread::spawn(move || write(base, start, &signals, rx));
        let count = 3600 * 70;
        let mut last = None;
        for (i, pose) in lap.iter().cycle().take(count).enumerate() {
            tx.send(Sample {
                us: i as u64 * 1_000_000 / 70,
                frame: Replay(pose.clone()),
            })
            .map_err(|_| io::Error::other("Writer stopped"))?;
            last = Some(pose);
        }
        writer.stop_us.store(3_600_000_000, Ordering::Release);
        drop(tx);
        let folder = job
            .join()
            .map_err(|_| io::Error::other("Writer failed"))??;
        let elapsed = start.elapsed();
        let log = std::fs::read_to_string(folder.join("timeline.jsonl"))?;
        let mut recorded = 0;
        for line in log.lines() {
            let block: serde_json::Value = serde_json::from_str(line)?;
            if let Some(frames) = block.get("frames").and_then(serde_json::Value::as_u64) {
                assert!(frames <= 256);
                recorded += frames;
            }
        }
        assert_eq!(recorded, count as u64);
        assert!(log.contains("\"dropped_frames\":0"));
        let motion = std::fs::metadata(folder.join("motion.gz"))?.len();
        let seek = Instant::now();
        let pose: Pose = read_at(&folder, Duration::from_secs(3600))?;
        assert_eq!(Some(&pose), last.map(Arc::as_ref));
        eprintln!(
            "{recorded} frames in {elapsed:?}, {motion} bytes + {} index bytes, seek {:?}",
            log.len(),
            seek.elapsed()
        );
        std::fs::remove_dir_all(folder)?;
        std::fs::remove_dir(root)
    }
}
