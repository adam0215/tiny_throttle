//! Unmuting opens a new mono Opus take. Its filename gives the
//! capture time of sample zero in microseconds on the telemetry clock.
mod voice;

use super::{LIVE, MUTED, OPENING, Signals, UNAVAILABLE, micros};
use kira::backend::cpal::cpal::{
    self, FromSample, Sample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, atomic::Ordering, mpsc};
use std::time::{Duration, Instant};

const BLOCK: usize = 1024;
struct Packet {
    us: u64,
    index: u64,
    len: usize,
    mono: [i16; BLOCK],
}

struct Input {
    stream: cpal::Stream,
    rate: u32,
    rx: mpsc::Receiver<Packet>,
}

fn stream<T: SizedSample>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    signals: &Arc<Signals>,
    origin: Instant,
) -> Result<Input, cpal::Error>
where
    f32: FromSample<T>,
{
    let (tx, rx) = mpsc::sync_channel(64);
    let channels = usize::from(config.channels);
    let rate = config.sample_rate;
    let gate = signals.clone();
    let failure = signals.clone();
    let mut index = 0;
    let stream = device.build_input_stream(
        config,
        move |data: &[T], info| {
            if gate.mic.load(Ordering::Acquire) != LIVE {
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
                    index,
                    len: chunk.len() / channels,
                    mono: [0; BLOCK],
                };
                for (dst, frame) in packet.mono.iter_mut().zip(chunk.chunks_exact(channels)) {
                    let v =
                        frame.iter().map(|&s| f32::from_sample(s)).sum::<f32>() / channels as f32;
                    *dst = i16::from_sample(v.clamp(-1., 1.));
                }
                index += packet.len as u64;
                let _ = tx.try_send(packet);
            }
        },
        move |_| {
            let _ = failure.mic.compare_exchange(
                LIVE,
                UNAVAILABLE,
                Ordering::AcqRel,
                Ordering::Relaxed,
            );
        },
        None,
    )?;
    Ok(Input { stream, rate, rx })
}

fn open(signals: &Arc<Signals>, origin: Instant) -> Result<Input, Box<dyn std::error::Error>> {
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
        SampleFormat::F32 => stream::<f32>(&device, config.into(), signals, origin)?,
        SampleFormat::I16 => stream::<i16>(&device, config.into(), signals, origin)?,
        SampleFormat::I32 => stream::<i32>(&device, config.into(), signals, origin)?,
        _ => return Err("Unsupported microphone format".into()),
    };
    input.stream.play()?;
    Ok(input)
}

struct Take {
    voice: voice::Voice,
    rate: u32,
    start: u64,
    first: u64,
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
            first: packet.index,
            samples: 0,
            missing: 0,
        })
    }

    fn append(&mut self, packet: &Packet) -> io::Result<()> {
        // Preserve the clock if the callback ever outruns the disk.
        let gap = packet.index.saturating_sub(self.first + self.samples);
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
        let mut log = File::options()
            .create(true)
            .append(true)
            .open(folder.join("voice.jsonl"))?;
        let start = self.start;
        writeln!(
            log,
            r#"{{"file":"voice-{start}.opus","us":{start},"hz":{},"samples":{},"missing":{}}}"#,
            self.rate, self.samples, self.missing
        )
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

fn capture(folder: &Path, origin: Instant, signals: &Arc<Signals>) -> io::Result<()> {
    let input = match open(signals, origin) {
        Ok(input) => input,
        Err(error) => {
            eprintln!("Cannot open microphone: {error}");
            let _ = signals.mic.compare_exchange(
                OPENING,
                UNAVAILABLE,
                Ordering::AcqRel,
                Ordering::Relaxed,
            );
            return Ok(());
        }
    };
    if signals
        .mic
        .compare_exchange(OPENING, LIVE, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return Ok(());
    }
    let mut take = None;
    let mut last = Instant::now();
    loop {
        if signals.mic.load(Ordering::Acquire) != LIVE {
            break;
        }
        match input.rx.recv_timeout(Duration::from_millis(25)) {
            Ok(packet) => {
                save(&mut take, &packet, folder, input.rate)?;
                last = Instant::now();
            }
            Err(mpsc::RecvTimeoutError::Timeout) if last.elapsed() < Duration::from_secs(2) => {}
            Err(_) => {
                let _ = signals.mic.compare_exchange(
                    LIVE,
                    UNAVAILABLE,
                    Ordering::AcqRel,
                    Ordering::Relaxed,
                );
                break;
            }
        }
    }
    drop(input.stream);
    for packet in input.rx.try_iter() {
        save(&mut take, &packet, folder, input.rate)?;
    }
    if let Some(take) = take {
        take.finish(folder)?;
    }
    Ok(())
}

pub(super) fn run(folder: &Path, origin: Instant, signals: &Arc<Signals>) -> io::Result<()> {
    let mut result = Ok(());
    while signals.stop_us.load(Ordering::Acquire) == 0 {
        if signals.mic.load(Ordering::Acquire) == OPENING {
            if let Err(error) = capture(folder, origin, signals) {
                signals.mic.store(UNAVAILABLE, Ordering::Release);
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
    #[test]
    fn opus_granule_matches_input_duration_including_a_queue_gap()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = std::env::temp_dir().join(format!("tiny-voice-{}", std::process::id()));
        std::fs::create_dir(&folder)?;
        for rate in [44100, 48000] {
            let packet = Packet {
                us: u64::from(rate),
                index: 0,
                len: 441,
                mono: [0; BLOCK],
            };
            let mut take = Take::new(&folder, rate, &packet)?;
            take.append(&packet)?;
            take.append(&Packet {
                index: 4400,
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
                index,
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
