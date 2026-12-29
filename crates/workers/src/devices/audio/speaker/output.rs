//! The Core Audio callback only copies ready frames. The optional window
//! check compares the final interleaved buffer with a second copy of the
//! producer's frames, including the initial silence.
use super::{BLOCK, Playback, queue};
use kira::Frame;
use kira::backend::cpal::cpal::{
    self,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use rtrb::{Consumer, Producer, RingBuffer};
use std::io;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
};
use std::thread;
use std::time::Instant;

#[derive(Default)]
struct Counters {
    failed: AtomicBool,
    period: AtomicU32,
    callbacks: AtomicU64,
    shortfalls: AtomicU64,
    overloads: AtomicU64,
    frames: AtomicU64,
    active: AtomicU64,
    changed: AtomicU64,
    longest_ns: AtomicU64,
}

impl Counters {
    fn event(&self, kind: cpal::ErrorKind) {
        use cpal::ErrorKind;
        // Core Audio reports system overloads even when we supplied a full
        // buffer. Only the pull itself knows how many frames were missing.
        if kind == ErrorKind::Xrun {
            self.overloads.fetch_add(1, Ordering::Relaxed);
        } else if !matches!(kind, ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied) {
            self.failed.store(true, Ordering::Release);
        }
    }
}

struct Pull {
    read: Consumer<Frame>,
    reference: Option<Consumer<Frame>>,
    shared: Arc<Counters>,
    last: Option<Instant>,
}

impl Pull {
    fn fill(&mut self, data: &mut [f32], channels: usize) {
        let n = data.len() / channels;
        let ready = n.min(self.read.slots());
        data.fill(0.);
        if let Ok(chunk) = self.read.read_chunk(ready) {
            for (dst, frame) in data.chunks_exact_mut(channels).zip(chunk) {
                match dst {
                    [left, right, ..] => (*left, *right) = (frame.left, frame.right),
                    [mono] => *mono = (frame.left + frame.right) * 0.5,
                    [] => {}
                }
            }
        }

        let stats = &self.shared;
        if let Some(reference) = &mut self.reference {
            let now = Instant::now();
            if let Some(last) = self.last.replace(now) {
                let elapsed = u64::try_from((now - last).as_nanos()).unwrap_or(u64::MAX);
                stats.longest_ns.fetch_max(elapsed, Ordering::Relaxed);
            }
            let mut active = 0;
            let mut changed = 0;
            for &[left, right] in data.as_chunks::<2>().0.iter().take(ready) {
                active += u64::from(left != 0. || right != 0.);
                changed += u64::from(reference.pop() != Ok(Frame::new(left, right)));
            }
            stats.active.fetch_add(active, Ordering::Relaxed);
            stats.changed.fetch_add(changed, Ordering::Relaxed);
        }
        if ready < n {
            stats.shortfalls.fetch_add(1, Ordering::Release);
        }
        stats
            .period
            .store(u32::try_from(n).unwrap_or_default(), Ordering::Relaxed);
        stats.frames.fetch_add(ready as u64, Ordering::Relaxed);
        stats.callbacks.fetch_add(1, Ordering::Release);
    }
}

struct Feed {
    write: Producer<Frame>,
    reference: Option<Producer<Frame>>,
}

impl Feed {
    fn pair(monitor: bool, capacity: usize) -> (Self, Pull) {
        let (write, read) = RingBuffer::new(capacity);
        let (tx, rx) = monitor.then(|| RingBuffer::new(capacity)).unzip();
        let feed = Self {
            write,
            reference: tx,
        };
        let pull = Pull {
            read,
            reference: rx,
            shared: Arc::default(),
            last: None,
        };
        (feed, pull)
    }

    fn send(&mut self, data: &[Frame]) -> io::Result<()> {
        if let Some(reference) = &mut self.reference {
            reference
                .push_entire_slice(data)
                .map_err(|_| io::Error::other("Audio monitor full"))?;
        }
        self.write
            .push_entire_slice(data)
            .map_err(|_| io::Error::other("Audio queue full"))
    }
}

pub(super) struct Output {
    stream: cpal::Stream,
    feed: Feed,
    stats: Arc<Counters>,
    pub(super) rate: u32,
}

impl Output {
    pub(super) fn open(monitor: bool) -> io::Result<Self> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| io::Error::other("No output device"))?;
        let config = device
            .default_output_config()
            .map_err(io::Error::other)?
            .config();
        let channels = usize::from(config.channels);
        let rate = config.sample_rate;
        if channels == 0 || !(8000..=768_000).contains(&rate) {
            return Err(io::Error::other("Invalid output format"));
        }
        if monitor && channels != 2 {
            return Err(io::Error::other(
                "Output comparison requires a stereo device",
            ));
        }

        let (feed, mut pull) = Feed::pair(monitor, queue::CAPACITY);
        let stats = pull.shared.clone();
        let error = stats.clone();
        let worker = thread::current();
        let stream = device
            .build_output_stream(
                config,
                move |data: &mut [f32], _| {
                    pull.fill(data, channels);
                    worker.unpark();
                },
                move |e| error.event(e.kind()),
                None,
            )
            .map_err(io::Error::other)?;
        let period = stream.buffer_size().unwrap_or(1024);
        stats.period.store(period, Ordering::Release);
        let mut output = Self {
            stream,
            feed,
            stats,
            rate,
        };
        let target = queue::depth(rate, period);
        while output.queued() < target {
            output.send(&[Frame::ZERO; BLOCK])?;
        }
        output.stream.play().map_err(io::Error::other)?;
        Ok(output)
    }

    pub(super) fn send(&mut self, block: &[Frame; BLOCK]) -> io::Result<()> {
        self.feed.send(block)
    }

    pub(super) fn queued(&self) -> usize {
        queue::CAPACITY - self.feed.write.slots()
    }

    pub(super) fn period(&self) -> u32 {
        self.stats.period.load(Ordering::Acquire)
    }

    pub(super) fn shortfalls(&self) -> u64 {
        self.stats.shortfalls.load(Ordering::Acquire)
    }

    pub(super) fn callbacks(&self) -> u64 {
        self.stats.callbacks.load(Ordering::Acquire)
    }

    pub(super) fn failed(&self) -> bool {
        self.stats.failed.load(Ordering::Acquire)
    }

    pub(super) fn finish(self, report: &mut Playback) {
        drop(self.stream);
        report.callbacks += self.stats.callbacks.load(Ordering::Acquire);
        report.shortfalls += self.stats.shortfalls.load(Ordering::Acquire);
        report.overloads += self.stats.overloads.load(Ordering::Relaxed);
        report.frames += self.stats.frames.load(Ordering::Relaxed);
        report.active += self.stats.active.load(Ordering::Relaxed);
        report.changed += self.stats.changed.load(Ordering::Relaxed);
        report.longest_ns = report
            .longest_ns
            .max(self.stats.longest_ns.load(Ordering::Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overloads_and_automatic_reroutes_do_not_disconnect_a_playing_device() {
        let out = Counters::default();
        for kind in [
            cpal::ErrorKind::Xrun,
            cpal::ErrorKind::DeviceChanged,
            cpal::ErrorKind::RealtimeDenied,
        ] {
            out.event(kind);
        }
        assert!(!out.failed.load(Ordering::Acquire));
        assert_eq!(out.overloads.load(Ordering::Relaxed), 1);
        assert_eq!(out.shortfalls.load(Ordering::Relaxed), 0);
        out.event(cpal::ErrorKind::StreamInvalidated);
        assert!(out.failed.load(Ordering::Acquire));
    }

    #[test]
    fn exact_drain_is_healthy_and_a_partial_read_only_pads_the_tail() -> io::Result<()> {
        let (mut feed, mut pull) = Feed::pair(true, 4096);
        let frame = Frame::new(0.125, -0.125);
        let mut out = [1.; 2048];
        feed.send(&[frame; 768])?;
        pull.fill(&mut out, 2);
        let (actual, tail) = out.split_at(1536);
        assert!(
            actual
                .as_chunks::<2>()
                .0
                .iter()
                .all(|&p| p == [0.125, -0.125])
        );
        assert!(tail.iter().all(|&s| s == 0.));
        for _ in 0..10 {
            feed.send(&[frame; 1024])?;
            pull.fill(&mut out, 2);
            assert!(out.as_chunks::<2>().0.iter().all(|&p| p == [0.125, -0.125]));
        }
        assert_eq!(pull.shared.shortfalls.load(Ordering::Acquire), 1);
        assert_eq!(pull.shared.active.load(Ordering::Acquire), 768 + 10240);
        assert_eq!(pull.shared.changed.load(Ordering::Acquire), 0);
        Ok(())
    }

    #[test]
    fn monitor_catches_a_wrong_channel_and_the_mono_path_averages() -> io::Result<()> {
        let (mut feed, mut pull) = Feed::pair(true, 4);
        let reference = feed
            .reference
            .as_mut()
            .ok_or_else(|| io::Error::other("no monitor"))?;
        reference
            .push(Frame::new(-1., 0.))
            .map_err(|_| io::Error::other("full"))?;
        feed.write
            .push(Frame::new(0., -1.))
            .map_err(|_| io::Error::other("full"))?;
        pull.fill(&mut [0.; 2], 2);
        assert_eq!(pull.shared.changed.load(Ordering::Acquire), 1);

        let (mut feed, mut pull) = Feed::pair(false, 4);
        feed.send(&[Frame::new(0.75, -0.25)])?;
        let mut mono = [0.];
        pull.fill(&mut mono, 1);
        assert_eq!(mono, [0.25]);
        Ok(())
    }
}
