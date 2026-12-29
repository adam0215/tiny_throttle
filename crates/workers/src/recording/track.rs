//! Each index line describes one independent gzip member. Seek to its byte
//! offset to inspect a moment without reading or inflating the preceding hour.
//! The first column holds elapsed microseconds relative to the index line.
use super::{Sample, micros};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

const FRAMES: usize = 256;
const COLUMNS: usize = 96;

/// The state is readable in timeline.jsonl. Append the numeric measurements
/// to the caller's row in stable order. The entire index entry including
/// the encoded state must fit in 64 KiB. Only the disk worker calls this.
pub trait Trace: Send + 'static {
    type State: Serialize + PartialEq;
    fn pack(self, row: &mut Vec<i32>) -> Self::State;
}

#[derive(Serialize, Deserialize)]
struct Index<S> {
    us: u64,
    offset: u64,
    bytes: u64,
    frames: usize,
    columns: usize,
    state: S,
}

pub(super) struct Track<S> {
    file: File,
    state: Option<S>,
    start: u64,
    offset: u64,
    rows: Vec<i32>,
    row: Vec<i32>,
    index: Vec<u8>,
    columns: usize,
}

impl<S: Serialize + PartialEq> Track<S> {
    pub(super) fn new(folder: &Path) -> io::Result<Self> {
        Ok(Self {
            file: File::create_new(folder.join("motion.gz"))?,
            state: None,
            start: 0,
            offset: 0,
            rows: Vec::with_capacity(FRAMES * COLUMNS),
            row: Vec::with_capacity(COLUMNS),
            index: vec![0; MAX_LINE],
            columns: 0,
        })
    }

    pub(super) fn append<T: Trace<State = S>>(
        &mut self,
        log: &mut impl Write,
        sample: Sample<T>,
    ) -> io::Result<()> {
        self.row.clear();
        let state = sample.frame.pack(&mut self.row);
        let width = self.row.len() + 1;
        if width > COLUMNS {
            return Err(io::Error::other("Too many motion channels"));
        }
        if self.state.as_ref() != Some(&state)
            || self.columns != width
            || self.rows.len() == width * FRAMES
            || sample.us.saturating_sub(self.start) >= 5_000_000
        {
            self.flush(log)?;
        }
        if self.state.is_none() {
            self.start = sample.us;
            self.columns = width;
            self.state = Some(state);
        }
        let elapsed =
            i32::try_from(sample.us.saturating_sub(self.start)).map_err(io::Error::other)?;
        self.rows.push(elapsed);
        self.rows.extend_from_slice(&self.row);
        Ok(())
    }

    pub(super) fn flush(&mut self, log: &mut impl Write) -> io::Result<()> {
        let Some(state) = self.state.take() else {
            return Ok(());
        };
        let frames = self.rows.len() / self.columns;
        let mut data = GzEncoder::new(Vec::new(), Compression::new(4));
        for col in 0..self.columns {
            // Difference twice so steady movement costs the same as rest.
            // Put low bytes together, keeping long runs of high zeros intact.
            let mut last = 0i32;
            let mut velocity = 0i32;
            let mut planes = [[0u8; FRAMES]; 4];
            for (i, &value) in self.rows.iter().skip(col).step_by(self.columns).enumerate() {
                let step = value.wrapping_sub(last);
                let d = step.wrapping_sub(velocity);
                last = value;
                velocity = step;
                let zigzag = (d << 1) ^ (d >> 31);
                for (plane, byte) in planes.iter_mut().zip(zigzag.to_le_bytes()) {
                    if let Some(slot) = plane.get_mut(i) {
                        *slot = byte;
                    }
                }
            }
            for plane in &planes {
                data.write_all(
                    plane
                        .get(..frames)
                        .ok_or_else(|| io::Error::other("Frame limit"))?,
                )?;
            }
        }
        let block = data.finish()?;
        let bytes = block.len() as u64;
        let line = Index {
            us: self.start,
            offset: self.offset,
            bytes,
            frames,
            columns: self.columns,
            state,
        };
        // The reader accepts at most MAX_LINE bytes, including the newline.
        let mut free = self.index.as_mut_slice();
        serde_json::to_writer(&mut free, &line)?;
        writeln!(free)?;
        let used = MAX_LINE - free.len();
        self.file.write_all(&block)?;
        log.write_all(self.index.split_at(used).0)?;
        log.flush()?;
        self.offset += bytes;
        self.rows.clear();
        Ok(())
    }
}

// Timeline state contains names and settings, never raw samples or audio.
// Keep two reusable lines and only deserialize the selected state.
const MAX_LINE: usize = 64 * 1024;

#[derive(Deserialize)]
struct Header {
    format: String,
    clock: String,
}

#[derive(Deserialize)]
struct Time {
    us: Option<u64>,
    end_us: Option<u64>,
}

pub(super) fn read_line(log: &mut impl BufRead, line: &mut Vec<u8>) -> io::Result<bool> {
    line.clear();
    let n = log.take(MAX_LINE as u64 + 1).read_until(b'\n', line)?;
    if n > MAX_LINE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Recording index line exceeds 64 KiB",
        ));
    }
    // The writer can stop in the middle of a UTF-8 character.
    Ok(line.ends_with(b"\n"))
}

fn select<S: DeserializeOwned>(mut log: impl BufRead, us: u64) -> io::Result<Index<S>> {
    let mut line = Vec::new();
    if !read_line(&mut log, &mut line)? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Missing recording header",
        ));
    }
    let header: Header = serde_json::from_slice(&line)?;
    if header.format != "tiny-throttle-1" || header.clock != "monotonic_us" {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unknown recording format",
        ));
    }
    let mut selected = Vec::new();
    while read_line(&mut log, &mut line)? {
        let time: Time = serde_json::from_slice(&line)?;
        if let Some(end) = time.end_us {
            if us > end {
                return Err(io::Error::other("Past the end of the recording"));
            }
            break;
        }
        if let Some(start) = time.us {
            if start > us && !selected.is_empty() {
                break;
            }
            std::mem::swap(&mut selected, &mut line);
        }
    }
    Ok(serde_json::from_slice(&selected)?)
}

/// A paused menu keeps its last view until the next sample, even across a
/// very long gap. Validate block dimensions and CRC before decoding.
pub fn read_at<S: DeserializeOwned>(path: &Path, time: Duration) -> io::Result<(S, Vec<i32>)> {
    let us = micros(time);
    let log = BufReader::new(File::open(path.join("timeline.jsonl"))?);
    let index: Index<S> = select(log, us)?;
    let missing = || io::Error::other("Missing or invalid motion block");
    let n = index.frames;
    if !(1..=FRAMES).contains(&n) || !(1..=COLUMNS).contains(&index.columns) || index.bytes > 131072
    {
        return Err(missing());
    }
    let mut file = File::open(path.join("motion.gz"))?;
    file.seek(SeekFrom::Start(index.offset))?;
    let mut data = GzDecoder::new(file.take(index.bytes));
    let mut row = Vec::with_capacity(index.columns - 1);
    let mut position = 0;
    for column in 0..index.columns {
        let mut planes = [[0; FRAMES]; 4];
        for plane in &mut planes {
            data.read_exact(plane.get_mut(..n).ok_or_else(missing)?)?;
        }
        let mut value = 0i32;
        let mut velocity = 0i32;
        for (i, bytes) in (0..n)
            .map(|i| {
                planes
                    .each_ref()
                    .map(|p| p.get(i).copied().unwrap_or_default())
            })
            .enumerate()
        {
            let code = u32::from_le_bytes(bytes);
            let d = i32::try_from(code >> 1).map_err(io::Error::other)? ^ -i32::from(code & 1 != 0);
            velocity = velocity.wrapping_add(d);
            value = value.wrapping_add(velocity);
            if column == 0 {
                if u64::try_from(value).map_err(io::Error::other)? <= us.saturating_sub(index.us) {
                    position = i;
                }
            } else if i == position {
                row.push(value);
                break;
            }
        }
    }
    if data.read(&mut [0])? != 0 {
        return Err(missing());
    }
    Ok((index.state, row))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_utf8_character_does_not_hide_the_last_complete_block() -> io::Result<()> {
        let log = b"{\"format\":\"tiny-throttle-1\",\"clock\":\"monotonic_us\"}\n\
                    {\"us\":0,\"offset\":0,\"bytes\":40,\"frames\":1,\"columns\":1,\"state\":7}\n\
                    {\"us\":1,\"state\":\"\xc3";
        assert_eq!(select::<u32>(&log[..], 1)?.state, 7);
        Ok(())
    }

    #[test]
    fn writer_rejects_an_unreadable_state_before_publishing_the_block() -> io::Result<()> {
        let path = std::env::temp_dir().join(format!("frottle-index-{}", std::process::id()));
        std::fs::create_dir(&path)?;
        let mut track = Track::new(&path)?;
        track.state = Some("x".repeat(MAX_LINE));
        track.columns = 1;
        track.rows.push(0);
        let mut log = Vec::new();
        assert!(track.flush(&mut log).is_err());
        assert!(log.is_empty());
        assert_eq!(track.file.metadata()?.len(), 0);
        drop(track);
        std::fs::remove_dir_all(path)
    }

    #[test]
    fn oversized_header_or_index_line_is_rejected_even_without_a_newline() {
        let huge = "x".repeat(65_537);
        let header = "{\"format\":\"tiny-throttle-1\",\"clock\":\"monotonic_us\"}\n";
        for input in [huge.clone(), format!("{header}{huge}")] {
            assert!(select::<u32>(input.as_bytes(), 0).is_err_and(|e| e.kind()
                == io::ErrorKind::InvalidData
                && e.to_string().contains("64 KiB")));
        }
    }
}
