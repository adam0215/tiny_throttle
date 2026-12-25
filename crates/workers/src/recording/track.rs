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
/// to the caller's row in stable order. Only the disk worker calls this.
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
        self.file.write_all(&block)?;
        let bytes = block.len() as u64;
        let line = Index {
            us: self.start,
            offset: self.offset,
            bytes,
            frames,
            columns: self.columns,
            state,
        };
        serde_json::to_writer(&mut *log, &line)?;
        writeln!(log)?;
        log.flush()?;
        self.offset += bytes;
        self.rows.clear();
        Ok(())
    }
}

/// A paused menu keeps its last view until the next sample, even across a
/// very long gap. Validate block dimensions and CRC before decoding.
pub fn read_at<S: DeserializeOwned>(path: &Path, time: Duration) -> io::Result<(S, Vec<i32>)> {
    let us = micros(time);
    let mut selected = None;
    let mut log = BufReader::new(File::open(path.join("timeline.jsonl"))?);
    let mut line = String::new();
    log.read_line(&mut line)?;
    let header: serde_json::Value = serde_json::from_str(&line)?;
    if header.get("format").and_then(serde_json::Value::as_str) != Some("tiny-throttle-1")
        || header.get("clock").and_then(serde_json::Value::as_str) != Some("monotonic_us")
    {
        return Err(io::Error::other("Unknown recording format"));
    }
    loop {
        line.clear();
        // An interrupted session may end partway through the next index line.
        // All previous entries refer to complete, independently readable blocks.
        if log.read_line(&mut line)? == 0 || !line.ends_with('\n') {
            break;
        }
        let meta: serde_json::Value = serde_json::from_str(&line)?;
        if let Some(end) = meta.get("end_us").and_then(serde_json::Value::as_u64) {
            if us > end {
                return Err(io::Error::other("Past the end of the recording"));
            }
            break;
        }
        if let Some(start) = meta.get("us").and_then(serde_json::Value::as_u64) {
            if start > us && selected.is_some() {
                break;
            }
            selected = Some(meta);
        }
    }
    let missing = || io::Error::other("Missing or invalid motion block");
    let index: Index<S> = serde_json::from_value(selected.ok_or_else(missing)?)?;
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
