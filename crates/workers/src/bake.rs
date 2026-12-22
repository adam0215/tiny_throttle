//! Versioned, replaceable lighting artifacts. Never call from the drawing path.
//! A slot holds the most recent revision of a stage, bounding disk use while
//! preserving the independent quick and quality outputs across launches.
use std::{
    fs::{self, File},
    hash::{DefaultHasher, Hasher},
    io::{self, Read, Write},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

const MAGIC: [u8; 8] = *b"FRTLITE1";
static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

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

fn checksum(bytes: &[u8]) -> u64 {
    let mut hash = DefaultHasher::new();
    hash.write(bytes);
    hash.finish()
}

impl Cache {
    pub fn local() -> Option<Self> {
        Some(Self::at(
            std::env::home_dir()?.join("Library/Caches/Tiny Throttle/Lighting"),
        ))
    }

    pub fn at(root: PathBuf) -> Self {
        Self { root }
    }

    fn path(&self, slot: u32) -> PathBuf {
        self.root.join(format!("stage-{slot}.bin"))
    }

    /// The caller sets both the expected identity and the exact allocation
    /// size. Corrupt or obsolete files are misses and get rebuilt locally.
    pub fn read(&self, slot: u32, key: u64, size: usize) -> Option<Vec<u8>> {
        let mut file = File::open(self.path(slot)).ok()?;
        if file.metadata().ok()?.len() != u64::try_from(size).ok()?.checked_add(24)? {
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
        let mut data = vec![0; size];
        file.read_exact(&mut data).ok()?;
        (checksum(&data).to_le_bytes() == digest).then_some(data)
    }

    /// A concurrent Studio and game read sees the prior or the new file.
    pub fn write(&self, slot: u32, key: u64, data: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        let serial = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        let temp = self
            .root
            .join(format!(".{}-{serial}.tmp", std::process::id()));
        let mut file = File::create_new(&temp)?;
        let result = (|| {
            file.write_all(&MAGIC)?;
            file.write_all(&key.to_le_bytes())?;
            file.write_all(&checksum(data).to_le_bytes())?;
            file.write_all(data)?;
            fs::rename(&temp, self.path(slot))
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
