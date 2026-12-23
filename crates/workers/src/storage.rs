//! SQLite and JSON never run on the flight path. Only fixed-size snapshots cross the channel.
use rusqlite::{Connection, OptionalExtension};
use serde::{Serialize, de::DeserializeOwned};
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::{self, JoinHandle};

type Error = Box<dyn std::error::Error>;

pub struct Store<T> {
    sender: SyncSender<T>,
    pending: Option<T>,
    worker: JoinHandle<()>,
}

impl<T: Default + DeserializeOwned + Serialize + Send + 'static> Store<T> {
    pub fn open() -> Result<(Self, T), Error> {
        let home = std::env::home_dir().ok_or("Missing home directory")?;
        let dir = home.join("Library/Application Support/Tiny Throttle");
        std::fs::create_dir_all(&dir)?;
        Self::at(dir.join("pilot.sqlite"))
    }

    fn at(path: PathBuf) -> Result<(Self, T), Error> {
        let db = Connection::open(path)?;
        db.execute(
            "CREATE TABLE IF NOT EXISTS pilot (id INTEGER PRIMARY KEY, preferences TEXT NOT NULL)",
            [],
        )?;
        let json = db
            .query_row("SELECT preferences FROM pilot WHERE id=1", [], |row| {
                row.get::<_, String>(0)
            })
            .optional()?;
        let initial = json
            .map(|s| serde_json::from_str(&s))
            .transpose()?
            .unwrap_or_default();
        let (sender, receiver) = sync_channel::<T>(1);
        let worker = thread::Builder::new()
            .name("preferences".into())
            .spawn(move || {
                for snapshot in receiver {
                    if let Err(error) = save(&db, &snapshot) {
                        eprintln!("Could not save preferences: {error}");
                    }
                }
            })?;
        Ok((
            Self {
                sender,
                pending: None,
                worker,
            },
            initial,
        ))
    }

    pub fn update(&mut self, snapshot: T) {
        self.pending = Some(snapshot);
        self.flush();
    }

    pub fn flush(&mut self) {
        if let Some(value) = self.pending.take() {
            self.pending = self.sender.try_send(value).err().map(|error| match error {
                std::sync::mpsc::TrySendError::Full(v)
                | std::sync::mpsc::TrySendError::Disconnected(v) => v,
            });
        }
    }

    /// Shutdown only, after the last frame.
    pub fn finish(self) {
        if let Some(value) = self.pending {
            let _ = self.sender.send(value);
        }
        drop(self.sender);
        let _ = self.worker.join();
    }
}

fn save(db: &Connection, snapshot: &impl Serialize) -> Result<(), Error> {
    db.execute(
        "INSERT OR REPLACE INTO pilot VALUES(1, ?1)",
        [serde_json::to_string(snapshot)?],
    )?;
    Ok(())
}

pub fn hud_font() -> io::Result<Vec<u8>> {
    std::fs::read("/System/Library/Fonts/Supplemental/DIN Alternate Bold.ttf")
        .or_else(|_| std::fs::read("/System/Library/Fonts/Supplemental/Arial Bold.ttf"))
}

/// A camera lap has 660 rows of 41 single-precision numbers.
pub fn read_flight_track(path: &std::ffi::OsStr) -> io::Result<String> {
    use std::io::Read;
    let mut text = String::new();
    const LIMIT: usize = 1024 * 1024;
    if std::fs::File::open(path)?
        .take(LIMIT as u64 + 1)
        .read_to_string(&mut text)?
        > LIMIT
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Camera track too large",
        ));
    }
    Ok(text)
}

pub fn write_flight_report(stem: &str, csv: &str, recording: Option<&str>) -> io::Result<()> {
    if let Some(track) = recording {
        std::fs::write(format!("{stem}.track"), track)?;
    }
    std::fs::write(format!("{stem}.csv"), csv)
}

pub fn write_samples(path: &str, samples: &[u64]) -> Result<(), Error> {
    std::fs::write(path, serde_json::to_vec(samples)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn last_change_wins_on_exit() -> Result<(), Error> {
        let path = std::env::temp_dir().join(format!("tt-{}.sqlite", std::process::id()));
        let (mut store, _) = Store::<u32>::at(path.clone())?;
        for i in 1..=100 {
            store.update(i);
        }
        store.finish();
        let (store, value) = Store::<u32>::at(path.clone())?;
        store.finish();
        std::fs::remove_file(path)?;
        assert_eq!(value, 100);
        Ok(())
    }
}
