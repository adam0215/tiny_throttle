//! Stream one Ogg Opus take. All granules, including the encoder delay and
//! the final cropped packet, use the Ogg Opus clock of 48 kHz.
use ogg::writing::{PacketWriteEndInfo as End, PacketWriter};
use opus::{Application, Bandwidth, Bitrate, Channels, Encoder, Signal};
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

const HZ: u64 = 48_000;
const PACKET: usize = 1_920; // 40 ms
const SERIAL: u32 = 1;

pub(super) struct Voice {
    writer: PacketWriter<'static, BufWriter<File>>,
    encoder: Encoder,
    delay: u64,
    encoded: u64,
    pending: Vec<i16>,
    rate: u64,
    phase: u64,
    previous: Option<i16>,
}

impl Voice {
    pub(super) fn new(path: &Path, rate: u32) -> io::Result<Self> {
        let mut encoder =
            Encoder::new(48000, Channels::Mono, Application::Voip).map_err(io::Error::other)?;
        encoder
            .set_signal(Signal::Voice)
            .map_err(io::Error::other)?;
        encoder
            .set_max_bandwidth(Bandwidth::Wideband)
            .map_err(io::Error::other)?;
        encoder
            .set_bitrate(Bitrate::Bits(16000))
            .map_err(io::Error::other)?;
        encoder.set_complexity(5).map_err(io::Error::other)?;
        encoder.set_vbr(true).map_err(io::Error::other)?;
        encoder.set_dtx(true).map_err(io::Error::other)?;
        let delay = u16::try_from(encoder.get_lookahead().map_err(io::Error::other)?)
            .map_err(io::Error::other)?;
        let mut writer = PacketWriter::new(BufWriter::new(File::create_new(path)?));
        let mut head = b"OpusHead\x01\x01".to_vec();
        head.extend(delay.to_le_bytes());
        head.extend(rate.to_le_bytes());
        head.extend([0; 3]); // zero gain, mono channel mapping
        writer.write_packet(head, SERIAL, End::EndPage, 0)?;
        writer.write_packet(
            &b"OpusTags\x0d\0\0\0Tiny Throttle\0\0\0\0"[..],
            SERIAL,
            End::EndPage,
            0,
        )?;
        Ok(Self {
            encoder,
            writer,
            delay: u64::from(delay),
            encoded: 0,
            pending: Vec::with_capacity(PACKET),
            rate: u64::from(rate),
            phase: 0,
            previous: None,
        })
    }

    fn emit(&mut self, end: Option<u64>) -> io::Result<()> {
        let packet = self
            .encoder
            .encode_vec(&self.pending, 1275)
            .map_err(io::Error::other)?;
        self.pending.clear();
        self.encoded += PACKET as u64;
        let page = if end.is_some() {
            End::EndStream
        } else if self.encoded.is_multiple_of(HZ) {
            End::EndPage
        } else {
            End::NormalPacket
        };
        self.writer
            .write_packet(packet, SERIAL, page, end.unwrap_or(self.encoded))?;
        if self.encoded.is_multiple_of(HZ) {
            self.writer.inner_mut().flush()?;
        }
        Ok(())
    }

    pub(super) fn push(&mut self, next: i16) -> io::Result<()> {
        if self.rate == HZ {
            self.pending.push(next);
            if self.pending.len() == PACKET {
                self.emit(None)?;
            }
            return Ok(());
        }
        // Keep a rational phase across CoreAudio buffers (notably 44.1 kHz).
        let previous = self.previous.replace(next).unwrap_or(next);
        while self.phase < HZ {
            let t = self.phase as f32 / HZ as f32;
            let sample = f32::from(previous) * (1. - t) + f32::from(next) * t;
            #[expect(
                clippy::cast_possible_truncation,
                reason = "Convex combination of two signed PCM samples"
            )]
            self.pending.push(sample.round() as i16);
            if self.pending.len() == PACKET {
                self.emit(None)?;
            }
            self.phase += self.rate;
        }
        self.phase -= HZ;
        Ok(())
    }

    pub(super) fn finish(mut self) -> io::Result<()> {
        let end = self.encoded + self.pending.len() as u64 + self.delay;
        while self.encoded < end {
            self.pending.resize(PACKET, 0);
            let last = self.encoded + PACKET as u64 >= end;
            self.emit(last.then_some(end))?;
        }
        self.writer.into_inner().flush()
    }
}
