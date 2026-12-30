//! Offline monitor. Feed the same command reader as the speaker callback
//! and preserve fractional samples between simulation frames.
use super::{Ambient, Mix, Synth};
use kira::{Frame, command::command_writer_and_reader};
use std::io::{self, Seek, Write};
use std::time::Duration;

const RATE: u32 = 48_000;
const STRIDE: u32 = 4;

impl Mix {
    /// Ordered channels for comparing a flight before synthesis. Shaft speeds
    /// and gains precede the six reflections and nine stereo sources.
    pub fn monitor(&self) -> impl Iterator<Item = f32> {
        let paths = self.field.reflections.into_iter().flat_map(|tap| {
            let [left, right] = tap.gain;
            [tap.delay_s, left, right, tap.cutoff_hz]
        });
        let sources = Ambient::ALL.into_iter().flat_map(|source| {
            let [left, right] = self.field.level(source);
            [left, right, self.field.obstruction(source)]
        });
        self.shaft_hz
            .into_iter()
            .chain([
                self.motor_gain,
                self.tip_scale,
                self.rush_gain,
                self.wash_gain,
                self.brake_gain,
                self.airspeed,
                self.field.enclosure(),
            ])
            .chain(paths)
            .chain(sources)
    }
}

#[derive(Default, Debug)]
pub struct AudioReport {
    pub frames: u32,
    pub rms: [f32; 2],
    pub peak: f32,
}

pub fn write_audio(path: &str, updates: &[Mix], period: Duration) -> io::Result<AudioReport> {
    write_audio_stream(path, updates.iter().copied().map(Ok), period)
}

/// The trailer can send hours of motor speeds. Patch the RIFF length after
/// the last sample, then publish the complete take in one rename.
pub fn write_audio_stream(
    path: &str,
    updates: impl IntoIterator<Item = io::Result<Mix>>,
    period: Duration,
) -> io::Result<AudioReport> {
    crate::atomic_file::replace(path.as_ref(), |file| {
        let mut writer = io::BufWriter::new(file);
        let report = encode(&mut writer, updates, period)?;
        writer.flush()?;
        Ok(report)
    })
}

fn encode(
    output: &mut (impl Write + Seek),
    updates: impl IntoIterator<Item = io::Result<Mix>>,
    period: Duration,
) -> io::Result<AudioReport> {
    let frames = |n: usize| {
        u32::try_from(
            period
                .as_nanos()
                .saturating_mul(n as u128)
                .saturating_mul(u128::from(RATE))
                / 1_000_000_000,
        )
        .unwrap_or(u32::MAX)
    };
    output.write_all(&[0; 44])?;

    let (mut send, input) = command_writer_and_reader();
    let mut synth = Synth::new(input);
    let mut out = [Frame::ZERO; 512];
    let mut report = AudioReport::default();
    for (index, update) in updates.into_iter().enumerate() {
        send.write(update?);
        let end = frames(index + 1);
        if end > (u32::MAX - 36) / STRIDE {
            return Err(io::Error::other("Audio proof exceeds the RIFF size limit"));
        }
        while report.frames < end {
            let n = (end - report.frames).min(512);
            let block = out.split_at_mut(n as usize).0;
            synth.render(block, 1. / RATE as f32);
            for s in block {
                for (sum, v) in report.rms.iter_mut().zip([s.left, s.right]) {
                    if !v.is_finite() || v.abs() > 1. {
                        return Err(io::Error::other("Invalid or clipped audio sample"));
                    }
                    report.peak = report.peak.max(v.abs());
                    *sum += v * v;
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "Finite sample checked in -1..1 and rounded to signed PCM"
                    )]
                    let value = (v * f32::from(i16::MAX)).round() as i16;
                    output.write_all(&value.to_le_bytes())?;
                }
            }
            report.frames += n;
        }
    }
    output.rewind()?;
    let payload = report.frames * STRIDE;
    output.write_all(b"RIFF")?;
    output.write_all(&(36 + payload).to_le_bytes())?;
    output.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
    output.write_all(&RATE.to_le_bytes())?;
    output.write_all(&(RATE * STRIDE).to_le_bytes())?;
    output.write_all(b"\x04\0\x10\0data")?;
    output.write_all(&payload.to_le_bytes())?;

    report.rms = report
        .rms
        .map(|sum| (sum / report.frames.max(1) as f32).sqrt());
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ambient, ContactSound, Finish, Reflection, SoundField};
    use std::fs;

    #[test]
    fn interrupted_stream_keeps_the_previous_take() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("frottle-wav-{}", std::process::id()));
        fs::create_dir(&root)?;
        let path = root.join("take.wav");
        fs::write(&path, "original")?;
        let input = [Ok(Mix::default()), Err(io::Error::other("missing row"))];
        let result = write_audio_stream(&path.to_string_lossy(), input, Duration::from_millis(100));
        assert!(result.is_err_and(|e| e.to_string() == "missing row"));
        assert_eq!(fs::read(&path)?, b"original");
        assert_eq!(fs::read_dir(&root)?.count(), 1);
        fs::remove_dir_all(root)
    }

    #[test]
    fn wave_capture_retains_subsample_clock_stereo_and_silence() -> io::Result<()> {
        let mut field = SoundField::default();
        field.set(Ambient::Stream, [0.65, 0.12]);
        let mut input = [Mix::default().with_field(field); 70];
        input.split_at_mut(56).1.fill(Mix::default());
        let mut wav = io::Cursor::new(Vec::new());
        let stats = encode(
            &mut wav,
            input.into_iter().map(Ok),
            Duration::from_micros(14_286),
        )?;
        let bytes = wav.into_inner();
        assert_eq!(
            bytes.get(40..44),
            Some((stats.frames * STRIDE).to_le_bytes().as_slice())
        );
        assert_eq!(stats.frames, 48_000);
        assert!(stats.peak > 0. && stats.rms[0] > stats.rms[1] * 4.);
        assert!(bytes.starts_with(b"RIFF"));
        assert_eq!(bytes.len(), 44 + 4 * stats.frames as usize);
        assert!(bytes.iter().rev().take(4800 * 4).all(|&b| b == 0));
        Ok(())
    }

    #[test]
    fn every_voice_is_audible_and_respects_the_mute_ramp() {
        for kind in Ambient::ALL {
            let mut field = SoundField::default();
            field.set(kind, [1., 0.]);
            let (mut send, input) = command_writer_and_reader();
            let mut synth = Synth::new(input);
            let mut block = [Frame::ZERO; 480];
            let mut peak = 0_f32;
            for _ in 0..200 {
                send.write(Mix::default().with_field(field));
                synth.render(&mut block, 1. / 48_000.);
                for f in block {
                    assert_eq!(f.right, 0.);
                    peak = peak.max(f.left.abs());
                }
            }
            assert!(peak > 0.001, "{kind:?} had peak {peak}");
            send.write(Mix::default());
            for _ in 0..6 {
                synth.render(&mut block, 1. / 48_000.);
            }
            assert!(block.iter().all(|s| *s == Frame::ZERO));
        }
    }

    #[test]
    fn simultaneous_maximum_inputs_stay_below_clipping() -> io::Result<()> {
        let mut field = SoundField::default();
        field.reflections.fill(Reflection {
            delay_s: 0.01,
            gain: [1., 1.],
            cutoff_hz: 9900.,
        });
        for kind in Ambient::ALL {
            field.set(kind, [1., 1.]);
        }
        field.room(1., 38., 0.);
        let input: [Mix; 120] = std::array::from_fn(|i| {
            Mix::new([32_400.; 4], 1., 1., false, [1.; 2])
                .with_dynamics(52., [1.; 4])
                .with_field(field)
                .with_contact(ContactSound {
                    finish: Finish::Metal,
                    strike: u32::try_from(i / 5 + 1).unwrap_or_default(),
                    normal_mps: 20.,
                    friction: 1.,
                })
        });
        let report = encode(
            &mut io::Cursor::new(Vec::new()),
            input.into_iter().map(Ok),
            Duration::from_millis(16),
        )?;
        assert!(report.peak < 1.);
        Ok(())
    }
}
