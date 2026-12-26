//! Publish only complete files. Keep the temporary file on the same volume.
use std::{
    fs::{self, File},
    io,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

pub(super) fn replace<T>(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<T>,
) -> io::Result<T> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_file_name(format!(".frottle-{}-{serial}.tmp", std::process::id()));
    let mut file = File::create_new(&temp)?;
    let result = write(&mut file).and_then(|value| {
        fs::rename(&temp, path)?;
        Ok(value)
    });
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn interrupted_export_keeps_the_previous_scene_and_no_partial_file() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("frottle-export-{}", std::process::id()));
        fs::create_dir(&root)?;
        let scene = root.join("studio.scene");
        fs::write(&scene, "old")?;
        let failed: io::Result<()> = replace(&scene, |file| {
            file.write_all(b"partial")?;
            Err(io::Error::other("write interrupted"))
        });
        assert!(failed.is_err());
        assert_eq!(fs::read_to_string(&scene)?, "old");
        assert_eq!(fs::read_dir(&root)?.count(), 1);
        replace(&scene, |file| file.write_all(b"new"))?;
        assert_eq!(fs::read_to_string(&scene)?, "new");
        fs::remove_dir_all(root)
    }
}
