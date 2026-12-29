//! Unmuting opens a new mono Opus take. Its filename gives the
//! capture time of sample zero in microseconds on the telemetry clock.
mod voice;

use super::{MUTED, OPENING, STATE, Signals, micros};
use kira::backend::cpal::cpal::{
    self, FromSample, Sample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::fs::File;
use std::io::{self, BufReader, Write};
use std::path::Path;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

const BLOCK: usize = 1024;
struct Packet {
    us: u64,
    gap: u64,
    len: usize,
    mono: [i16; BLOCK],
}

// Single producer. After closing the stream, the writer can also account for
// the last gap, even if no subsequent audio packet ever fit in the queue.
#[derive(Default)]
struct Missing {
    us: AtomicU64,
    samples: AtomicU64,
}

impl Missing {
    fn offer(
        &self,
        signals: &Signals,
        live: u64,
        tx: &mpsc::SyncSender<Packet>,
        mut packet: Packet,
    ) -> bool {
        packet.gap = self.samples.load(Ordering::Relaxed);
        if packet.gap != 0 {
            packet.us = self.us.load(Ordering::Relaxed);
        }
        if signals.mic.load(Ordering::Acquire) != live {
            return false;
        }
        match tx.try_send(packet) {
            Ok(()) => self.samples.store(0, Ordering::Release),
            Err(mpsc::TrySendError::Full(packet)) => {
                self.us.store(packet.us, Ordering::Relaxed);
                self.samples
                    .store(packet.gap + packet.len as u64, Ordering::Release);
                signals.voice_error.store(true, Ordering::Release);
            }
            Err(mpsc::TrySendError::Disconnected(_)) => return false,
        }
        true
    }

    fn tail(&self) -> Option<Packet> {
        let gap = self.samples.swap(0, Ordering::AcqRel);
        (gap > 0).then(|| Packet {
            us: self.us.load(Ordering::Relaxed),
            gap,
            len: 0,
            mono: [0; BLOCK],
        })
    }
}

struct Input {
    stream: cpal::Stream,
    rate: u32,
    rx: mpsc::Receiver<Packet>,
    missing: Arc<Missing>,
}

fn stream_event(signals: &Signals, live: u64, kind: cpal::ErrorKind) {
    use cpal::ErrorKind;
    // Core Audio can reroute a live stream or report an overload without
    // closing it. The packet timeout still catches a stalled input.
    if !matches!(
        kind,
        ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied | ErrorKind::Xrun
    ) {
        signals.interrupt(live);
    }
}

fn stream<T: SizedSample>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    signals: &Arc<Signals>,
    origin: Instant,
    live: u64,
) -> Result<Input, cpal::Error>
where
    f32: FromSample<T>,
{
    let (tx, rx) = mpsc::sync_channel(256);
    let channels = usize::from(config.channels);
    let rate = config.sample_rate;
    let gate = signals.clone();
    let failure = signals.clone();
    let missing = Arc::new(Missing::default());
    let pending = missing.clone();
    let stream = device.build_input_stream(
        config,
        move |data: &[T], info| {
            if gate.mic.load(Ordering::Acquire) != live {
                return;
            }
            let stamp = info.timestamp();
            let start = origin
                .elapsed()
                .saturating_sub(stamp.callback.duration_since(stamp.capture));
            for (i, chunk) in data.chunks(BLOCK * channels).enumerate() {
                let time = start + Duration::from_secs_f64((i * BLOCK) as f64 / f64::from(rate));
                let mut packet = Packet {
                    us: micros(time),
                    gap: 0,
                    len: chunk.len() / channels,
                    mono: [0; BLOCK],
                };
                for (dst, frame) in packet.mono.iter_mut().zip(chunk.chunks_exact(channels)) {
                    let v =
                        frame.iter().map(|&s| f32::from_sample(s)).sum::<f32>() / channels as f32;
                    *dst = i16::from_sample(v.clamp(-1., 1.));
                }
                if !pending.offer(&gate, live, &tx, packet) {
                    break;
                }
            }
        },
        move |error| stream_event(&failure, live, error.kind()),
        None,
    )?;
    Ok(Input {
        stream,
        rate,
        rx,
        missing,
    })
}

fn open(
    signals: &Arc<Signals>,
    origin: Instant,
    live: u64,
) -> Result<Input, Box<dyn std::error::Error>> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("No default microphone")?;
    let config = device.default_input_config()?;
    if config.channels() == 0 || !(8000..=384000).contains(&config.sample_rate()) {
        return Err("Invalid microphone format".into());
    }
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "Accept only formats with a typed PCM callback"
    )]
    let input = match config.sample_format() {
        SampleFormat::F32 => stream::<f32>(&device, config.into(), signals, origin, live)?,
        SampleFormat::I16 => stream::<i16>(&device, config.into(), signals, origin, live)?,
        SampleFormat::I32 => stream::<i32>(&device, config.into(), signals, origin, live)?,
        _ => return Err("Unsupported microphone format".into()),
    };
    Ok(input)
}

struct Take {
    voice: voice::Voice,
    rate: u32,
    start: u64,
    samples: u64,
    missing: u64,
}

impl Take {
    fn new(folder: &Path, rate: u32, packet: &Packet) -> io::Result<Self> {
        let start = packet.us;
        let path = folder.join(format!("voice-{start}.opus"));
        Ok(Self {
            voice: voice::Voice::new(&path, rate)?,
            rate,
            start,
            samples: 0,
            missing: 0,
        })
    }

    fn append(&mut self, packet: &Packet) -> io::Result<()> {
        // Preserve the clock if the callback ever outruns the disk.
        let gap = packet.gap;
        self.missing += gap;
        for _ in 0..gap {
            self.voice.push(0)?;
        }
        for &v in packet.mono.iter().take(packet.len) {
            self.voice.push(v)?;
        }
        self.samples += gap + packet.len as u64;
        Ok(())
    }

    fn finish(self, folder: &Path) -> io::Result<()> {
        self.voice.finish()?;
        let path = folder.join("voice.jsonl");
        let start = self.start;
        crate::atomic_file::replace(&path, |log| {
            match File::open(&path) {
                Ok(file) => {
                    let mut old = BufReader::new(file);
                    let mut row = Vec::new();
                    while super::track::read_line(&mut old, &mut row)? {
                        log.write_all(&row)?;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            writeln!(
                log,
                r#"{{"file":"voice-{start}.opus","us":{start},"hz":{},"samples":{},"missing":{}}}"#,
                self.rate, self.samples, self.missing
            )
        })
    }
}

fn save(take: &mut Option<Take>, packet: &Packet, folder: &Path, rate: u32) -> io::Result<()> {
    // Re-anchor to the hardware timestamp every two minutes. This limits
    // drift between the device and the host, and makes long notes seekable.
    if take
        .as_ref()
        .is_some_and(|t| t.samples >= 120 * u64::from(rate))
        && let Some(previous) = take.take()
    {
        previous.finish(folder)?;
    }
    let current = match take {
        Some(current) => current,
        None => take.insert(Take::new(folder, rate, packet)?),
    };
    current.append(packet)
}

fn capture(folder: &Path, origin: Instant, signals: &Arc<Signals>, request: u64) -> io::Result<()> {
    if signals.mic.load(Ordering::Acquire) != request
        || signals.stop_us.load(Ordering::Acquire) != 0
    {
        return Ok(());
    }
    let live = request + 1;
    let input = match open(signals, origin, live) {
        Ok(input) => input,
        Err(error) => {
            signals.resume(request, || {
                eprintln!("Cannot open microphone: {error}");
                false
            });
            return Ok(());
        }
    };
    if !signals.resume(request, || input.stream.play().is_ok()) {
        return Ok(());
    }
    let mut take = None;
    let mut last = Instant::now();
    loop {
        if signals.mic.load(Ordering::Acquire) != live {
            break;
        }
        match input.rx.recv_timeout(Duration::from_millis(25)) {
            Ok(packet) => {
                save(&mut take, &packet, folder, input.rate)?;
                last = Instant::now();
            }
            Err(mpsc::RecvTimeoutError::Timeout) if last.elapsed() < Duration::from_secs(2) => {}
            Err(_) => {
                signals.interrupt(live);
                break;
            }
        }
    }
    drop(input.stream);
    for packet in input.rx.try_iter() {
        save(&mut take, &packet, folder, input.rate)?;
    }
    if let Some(gap) = input.missing.tail() {
        save(&mut take, &gap, folder, input.rate)?;
    }
    if let Some(take) = take {
        take.finish(folder)?;
    }
    Ok(())
}

pub(super) fn run(folder: &Path, origin: Instant, signals: &Arc<Signals>) -> io::Result<()> {
    let mut result = Ok(());
    while signals.stop_us.load(Ordering::Acquire) == 0 {
        let request = signals.mic.load(Ordering::Acquire);
        if request & STATE == OPENING {
            if let Err(error) = capture(folder, origin, signals, request) {
                signals.interrupt(request + 1);
                eprintln!("Cannot save voice note: {error}");
                result = Err(error);
            }
        } else {
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    signals.mic.store(MUTED, Ordering::Release);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(us: u64, len: usize) -> Packet {
        Packet {
            us,
            len,
            gap: 0,
            mono: [0; BLOCK],
        }
    }

    #[test]
    fn a_route_notification_keeps_the_take_open_until_the_device_is_lost() {
        let signals = Signals::default();
        let live = 6;
        signals.mic.store(live, Ordering::Release);
        for kind in [
            cpal::ErrorKind::DeviceChanged,
            cpal::ErrorKind::RealtimeDenied,
            cpal::ErrorKind::Xrun,
        ] {
            stream_event(&signals, live, kind);
            assert_eq!(signals.mic.load(Ordering::Acquire), live);
            assert!(!signals.voice_error.load(Ordering::Acquire));
        }
        stream_event(&signals, live, cpal::ErrorKind::DeviceNotAvailable);
        assert_eq!(signals.mic.load(Ordering::Acquire), live + 1);
        assert!(signals.voice_error.load(Ordering::Acquire));
    }

    #[test]
    fn slow_writer_preserves_the_first_lost_stamp_and_final_gap()
    -> Result<(), Box<dyn std::error::Error>> {
        let signals = Signals::default();
        let live = 6;
        signals.mic.store(live, Ordering::Release);
        let (tx, rx) = mpsc::sync_channel(1);
        let pending = Missing::default();
        let offer = |us, len| pending.offer(&signals, live, &tx, block(us, len));
        assert!(offer(0, 480));
        assert!(offer(10_000, 512));
        assert!(offer(20_666, 256));
        assert_eq!(rx.try_recv()?.len, 480);
        assert!(offer(26_000, 192));
        let resumed = rx.try_recv()?;
        assert_eq!((resumed.us, resumed.gap, resumed.len), (10_000, 768, 192));
        assert!(pending.tail().is_none());
        assert!(offer(30_000, 480));
        assert!(offer(40_000, 240));
        signals.mic.store(live + 4, Ordering::Release);
        assert!(!offer(45_000, 480));
        assert_eq!(rx.try_recv()?.us, 30_000);
        let tail = pending.tail().ok_or("lost final gap")?;
        assert_eq!((tail.us, tail.gap, tail.len), (40_000, 240, 0));
        assert!(pending.tail().is_none());
        assert!(signals.voice_error.load(Ordering::Acquire));
        drop(rx);
        assert!(!pending.offer(&signals, live + 4, &tx, block(50_000, 480)));
        Ok(())
    }

    #[test]
    fn new_take_keeps_initial_silence_and_never_overwrites_a_previous_note() -> io::Result<()> {
        let folder = std::env::temp_dir().join(format!("tiny-voice-gap-{}", std::process::id()));
        std::fs::create_dir(&folder)?;
        let packet = Packet {
            gap: 768,
            ..block(10_000, 192)
        };
        let mut take = Take::new(&folder, 48_000, &packet)?;
        take.append(&packet)?;
        assert_eq!((take.start, take.samples, take.missing), (10_000, 960, 768));
        take.finish(&folder)?;
        let path = folder.join("voice-10000.opus");
        let original = std::fs::read(&path)?;
        assert!(Take::new(&folder, 48_000, &packet).is_err());
        assert_eq!(std::fs::read(path)?, original);
        std::fs::remove_dir_all(folder)
    }

    #[test]
    fn replacing_an_interrupted_voice_index_preserves_every_complete_line() -> io::Result<()> {
        let folder = std::env::temp_dir().join(format!("tiny-voice-index-{}", std::process::id()));
        std::fs::create_dir(&folder)?;
        let index = folder.join("voice.jsonl");
        let previous = b"{\"us\":4000}\n";
        std::fs::write(
            &index,
            [previous.as_slice(), b"{\"partial\":\"\\x"].concat(),
        )?;
        let packet = block(5000, 96);
        let mut take = Take::new(&folder, 48_000, &packet)?;
        take.append(&packet)?;
        take.finish(&folder)?;
        let saved = std::fs::read(&index)?;
        std::fs::remove_dir_all(&folder)?;
        let tail = saved
            .strip_prefix(previous)
            .ok_or_else(|| io::Error::other("lost first take"))?;
        let row: serde_json::Value = serde_json::from_slice(tail)?;
        assert_eq!(
            row.get("us").and_then(serde_json::Value::as_u64),
            Some(5000)
        );
        Ok(())
    }
    #[test]
    fn opus_granule_matches_input_duration_including_a_queue_gap()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = std::env::temp_dir().join(format!("tiny-voice-{}", std::process::id()));
        std::fs::create_dir(&folder)?;
        for rate in [44100, 48000] {
            let packet = Packet {
                us: u64::from(rate),
                gap: 0,
                len: 441,
                mono: [0; BLOCK],
            };
            let mut take = Take::new(&folder, rate, &packet)?;
            take.append(&packet)?;
            take.append(&Packet {
                gap: 3959,
                ..packet
            })?;
            assert_eq!(take.missing, 3959);
            take.finish(&folder)?;

            let file = File::open(folder.join(format!("voice-{rate}.opus")))?;
            let mut reader = ogg::reading::PacketReader::new(file);
            let head = reader.read_packet_expected()?.data;
            assert!(head.starts_with(b"OpusHead"));
            let delay = u16::from_le_bytes(head.get(10..12).ok_or("short header")?.try_into()?);
            assert!(reader.read_packet_expected()?.data.starts_with(b"OpusTags"));
            let mut decoder = opus::Decoder::new(48000, opus::Channels::Mono)?;
            let mut decoded = 0;
            let end = loop {
                let packet = reader.read_packet_expected()?;
                decoded += decoder.decode(&packet.data, &mut [0; 1920], false)? as u64;
                if packet.last_in_stream() {
                    break packet.absgp_page();
                }
            };
            assert!(decoded >= end && decoded - end < 1920);
            assert_eq!(
                end - u64::from(delay),
                (4841u64 * 48000).div_ceil(u64::from(rate))
            );
        }
        std::fs::remove_dir_all(folder)?;
        Ok(())
    }

    #[test]
    #[ignore = "encodes an hour of silent callback data without opening a device"]
    fn hour_of_silence() -> io::Result<()> {
        const RATE: u32 = 48_000;
        const SAMPLES: u64 = 3600 * RATE as u64;
        let folder = std::env::temp_dir().join(format!("tiny-voice-hour-{}", std::process::id()));
        std::fs::create_dir(&folder)?;
        let mut take = None;
        for index in (0..SAMPLES).step_by(BLOCK) {
            let packet = Packet {
                us: index * 1_000_000 / u64::from(RATE),
                gap: 0,
                len: BLOCK.min(usize::try_from(SAMPLES - index).map_err(io::Error::other)?),
                mono: [0; BLOCK],
            };
            save(&mut take, &packet, &folder, RATE)?;
        }
        if let Some(take) = take {
            take.finish(&folder)?;
        }
        let log = std::fs::read_to_string(folder.join("voice.jsonl"))?;
        let mut samples = 0;
        let mut bytes = log.len() as u64;
        #[derive(serde::Deserialize)]
        struct Segment {
            file: String,
            us: u64,
            samples: u64,
            missing: u64,
        }
        for line in log.lines() {
            let entry: Segment = serde_json::from_str(line)?;
            assert_eq!(entry.missing, 0);
            assert_eq!(entry.us, samples * 1_000_000 / u64::from(RATE));
            samples += entry.samples;
            bytes += std::fs::metadata(folder.join(entry.file))?.len();
        }
        assert_eq!(samples, SAMPLES);
        assert_eq!(log.lines().count(), 30);
        eprintln!("{samples} silent samples in 30 synchronized Opus takes, {bytes} bytes");
        std::fs::remove_dir_all(folder)
    }
}
