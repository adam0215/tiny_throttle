//! Versioned, replaceable lighting artifacts. Never call from the drawing path.
//! A slot holds the most recent revision of a stage, bounding disk use while
//! preserving the independent quick and quality outputs across launches.
use rayon::prelude::*;
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::PathBuf,
};

use xxhash_rust::xxh64::xxh64;
use zstd::{bulk, zstd_safe};

const MAGIC: [u8; 8] = *b"FRTLITE3";
const HEADER_BYTES: usize = 24;
const TILE: usize = 1 << 20;
const PARALLEL_MIN: usize = 2 * TILE;
static DISK_CACHE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// One startup job. Consume it before entering the frame loop.
pub struct Preparation<T>(std::thread::JoinHandle<T>);

pub fn prepare<T: Send + 'static>(build: impl FnOnce() -> T + Send + 'static) -> Preparation<T> {
    Preparation(std::thread::spawn(build))
}

impl<T> Preparation<T> {
    pub fn ready(&self) -> bool {
        self.0.is_finished()
    }

    pub fn finish(self) -> T {
        match self.0.join() {
            Ok(value) => value,
            Err(error) => std::panic::resume_unwind(error),
        }
    }
}

pub struct Cache {
    root: PathBuf,
}

// The header describes uncompressed data. Only store a shorter payload if
// compression saves at least one eighth, including all Zstandard headers.
fn pack(bytes: &[u8]) -> io::Result<Option<Vec<Vec<u8>>>> {
    if bytes.len() < 16 * 1024 {
        return Ok(None);
    }
    let frames = if bytes.len() < PARALLEL_MIN {
        vec![bulk::compress(bytes, 1)?]
    } else {
        bytes
            .par_chunks(TILE)
            .map(|part| bulk::compress(part, 1))
            .collect::<io::Result<Vec<_>>>()?
    };
    let length: usize = frames.iter().map(Vec::len).sum();
    Ok((length <= bytes.len() - bytes.len().div_ceil(8)).then_some(frames))
}

// Validate every frame, including the short tail, before allocating the
// output. Older serial writers can produce one frame for the whole field.
fn unpack(mut payload: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut frames = Vec::new();
    let mut remaining = size;
    while remaining > 0 {
        let length = zstd_safe::find_frame_compressed_size(payload).ok()?;
        let (frame, rest) = payload.split_at_checked(length)?;
        let count = usize::try_from(zstd_safe::get_frame_content_size(frame).ok()??).ok()?;
        if frames.is_empty() && rest.is_empty() && count == size {
            return bulk::decompress(frame, size)
                .ok()
                .filter(|v| v.len() == size);
        }
        if size < PARALLEL_MIN || count != remaining.min(TILE) {
            return None;
        }
        frames.push(frame);
        remaining -= count;
        payload = rest;
    }
    if !payload.is_empty() {
        return None;
    }
    let mut out = vec![0; size];
    out.par_chunks_mut(TILE)
        .zip(frames)
        .try_for_each(|(dest, frame)| {
            (bulk::decompress_to_buffer(frame, dest).ok()? == dest.len()).then_some(())
        })?;
    Some(out)
}

impl Cache {
    /// Call before preparing any worlds in an isolated rehearsal process.
    pub fn disable_disk() {
        let _ = DISK_CACHE.set(false);
    }

    pub fn local() -> Option<Self> {
        if !DISK_CACHE.get_or_init(|| std::env::var_os("TT_CACHE").as_deref() != Some("0".as_ref()))
        {
            return None;
        }
        Some(Self::at(
            std::env::home_dir()?.join("Library/Caches/Tiny Throttle/Lighting"),
        ))
    }

    pub fn at(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn directory(&self) -> &std::path::Path {
        &self.root
    }

    fn path(&self, slot: u32) -> PathBuf {
        self.root.join(format!("stage-{slot}.bin"))
    }

    /// The caller sets both the expected identity and the exact allocation
    /// size. Corrupt or obsolete files are misses and get rebuilt locally.
    pub fn read(&self, slot: u32, key: u64, size: usize) -> Option<Vec<u8>> {
        let mut open = File::options();
        open.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            open.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
        }
        let mut file = open.open(self.path(slot)).ok()?;
        let info = file.metadata().ok()?;
        let stored_bytes = usize::try_from(info.len())
            .ok()?
            .checked_sub(HEADER_BYTES)?;
        if !info.is_file() || stored_bytes > size || size > isize::MAX as usize - HEADER_BYTES {
            return None;
        }
        let mut header = [[0_u8; 8]; 3];
        for field in &mut header {
            file.read_exact(field).ok()?;
        }
        let [magic, stored, digest] = header;
        if magic != MAGIC || stored != key.to_le_bytes() {
            return None;
        }
        let mut payload = vec![0; stored_bytes];
        file.read_exact(&mut payload).ok()?;
        let data = if stored_bytes == size {
            payload
        } else {
            unpack(&payload, size)?
        };
        (xxh64(&data, key).to_le_bytes() == digest).then_some(data)
    }

    /// A concurrent Studio and game read sees the prior or the new file.
    pub fn write(&self, slot: u32, key: u64, data: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        let packed = pack(data)?;
        let digest = xxh64(data, key);
        crate::atomic_file::replace(&self.path(slot), |file| {
            file.write_all(&MAGIC)?;
            file.write_all(&key.to_le_bytes())?;
            file.write_all(&digest.to_le_bytes())?;
            if let Some(frames) = packed {
                for frame in frames {
                    file.write_all(&frame)?;
                }
                Ok(())
            } else {
                file.write_all(data)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_tiles_and_noisy_textures_stay_raw() -> io::Result<()> {
        assert!(pack(&[0; 16_383])?.is_none());
        assert!(pack(&[0; 16_384])?.is_some());
        let noise: Vec<_> = (0..4096)
            .flat_map(|i| xxh64(b"texture", i).to_le_bytes())
            .collect();
        assert!(pack(&noise)?.is_none());
        Ok(())
    }

    #[test]
    fn serial_frames_require_exact_bounds_even_for_a_large_field() -> io::Result<()> {
        for size in [115_200, PARALLEL_MIN] {
            let field = vec![77; size];
            let mut frame = bulk::compress(&field, 1)?;
            assert_eq!(unpack(&frame, size), Some(field));
            assert!(unpack(&frame, size - 1).is_none());
            assert!(unpack(&frame, size + 1).is_none());
            frame.pop();
            assert!(unpack(&frame, size).is_none());
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn cache_does_not_follow_links() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("frottle-links-{}", std::process::id()));
        let cache = Cache::at(root.clone());
        cache.write(1, 42, b"probe")?;
        std::os::unix::fs::symlink(cache.path(1), cache.path(2))?;
        assert!(cache.read(2, 42, 5).is_none());
        fs::remove_dir_all(root)
    }

    #[test]
    fn a_light_field_is_tiled_and_rejects_reordering_truncation_and_trailing_frames()
    -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("frottle-tiles-{}", std::process::id()));
        let cache = Cache::at(root.clone());
        let mut bytes = vec![11; 2 * 1_048_576 + 89];
        *bytes.get_mut(1_048_583).ok_or(io::ErrorKind::InvalidData)? = 23;
        *bytes.last_mut().ok_or(io::ErrorKind::InvalidData)? = 41;
        cache.write(3, 91, &bytes)?;
        let stored = fs::read(cache.path(3))?;
        assert!(stored.len() < bytes.len() / 4);
        assert_eq!(cache.read(3, 91, bytes.len()).as_ref(), Some(&bytes));
        assert!(cache.read(3, 91, bytes.len() + 1).is_none());
        assert!(cache.read(3, 91, bytes.len() - 1).is_none());
        let (header, payload) = stored.split_at(24);
        assert!(header.starts_with(b"FRTLITE3"));
        let frame = |data: &[u8]| {
            zstd::zstd_safe::find_frame_compressed_size(data)
                .map_err(|_| io::ErrorKind::InvalidData)
        };
        let (a, rest) = payload.split_at(frame(payload)?);
        let (b, tail) = rest.split_at(frame(rest)?);
        assert_eq!(frame(tail)?, tail.len());
        for damaged in [
            [header, b, a, tail].concat(),
            [header, a, b].concat(),
            [header, a, b, tail, tail].concat(),
        ] {
            fs::write(cache.path(3), damaged)?;
            assert!(cache.read(3, 91, bytes.len()).is_none());
        }
        fs::remove_dir_all(root)
    }

    #[test]
    fn rejects_stale_and_corrupt_entries_without_affecting_other_stages() -> io::Result<()> {
        let root =
            std::env::temp_dir().join(format!("frottle-lighting-test-{}", std::process::id()));
        let cache = Cache::at(root.clone());
        cache.write(1, 42, b"probe")?;
        cache.write(2, 42, b"floor")?;
        assert!(cache.read(1, 43, 5).is_none());
        assert!(cache.read(1, 42, usize::MAX).is_none());
        let mut bad = fs::read(cache.path(1))?;
        if let Some(last) = bad.last_mut() {
            *last ^= 1;
        }
        fs::write(cache.path(1), bad)?;
        assert!(cache.read(1, 42, 5).is_none());
        assert_eq!(cache.read(2, 42, 5), Some(b"floor".to_vec()));
        cache.write(1, 43, b"new")?;
        assert_eq!(cache.read(1, 43, 3), Some(b"new".to_vec()));
        fs::remove_dir_all(root)
    }
}
