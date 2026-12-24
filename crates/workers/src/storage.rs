//! SQLite and JSON never run on the flight path. Only fixed-size snapshots cross the channel.
use rusqlite::{Connection, OptionalExtension};
use serde::{Serialize, de::DeserializeOwned};
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

type Error = Box<dyn std::error::Error>;

pub struct Store<T> {
    sender: SyncSender<T>,
    pending: Option<T>,
    worker: JoinHandle<()>,
    opened: Instant,
    previous_playtime: Duration,
}

impl<T: Default + DeserializeOwned + Serialize + Send + 'static> Store<T> {
    pub fn open() -> Result<(Self, T), Error> {
        let home = std::env::home_dir().ok_or("Missing home directory")?;
        let dir = home.join("Library/Application Support/Tiny Throttle");
        std::fs::create_dir_all(&dir)?;
        Self::open_at(dir.join("pilot.sqlite"))
    }

    /// Also used to exercise save upgrades in an isolated database.
    pub fn open_at(path: PathBuf) -> Result<(Self, T), Error> {
        let opened = Instant::now();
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

        db.execute(
            "CREATE TABLE IF NOT EXISTS playtime (id INTEGER PRIMARY KEY, millis INTEGER NOT NULL)",
            [],
        )?;
        let millis = db
            .query_row("SELECT millis FROM playtime WHERE id=1", [], |row| {
                row.get::<_, i64>(0)
            })
            .optional()?
            .unwrap_or_default();
        let previous_playtime = Duration::from_millis(millis.try_into()?);

        let (sender, receiver) = sync_channel::<T>(1);
        let worker = thread::Builder::new()
            .name("preferences".into())
            .spawn(move || {
                for snapshot in receiver {
                    if let Err(error) = save(&db, &snapshot) {
                        eprintln!("Could not save preferences: {error}");
                    }
                }
                // Add this session once, even if no preferences changed.
                if let Err(error) = add_playtime(&db, opened.elapsed()) {
                    eprintln!("Could not save playtime: {error}");
                }
            })?;
        Ok((
            Self {
                sender,
                pending: None,
                worker,
                opened,
                previous_playtime,
            },
            initial,
        ))
    }

    pub fn playtime(&self) -> Duration {
        self.previous_playtime + self.opened.elapsed()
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

fn add_playtime(db: &Connection, elapsed: Duration) -> Result<(), Error> {
    db.execute(
        "INSERT INTO playtime (id, millis) VALUES (1, ?1)
         ON CONFLICT(id) DO UPDATE SET millis = millis + excluded.millis",
        [i64::try_from(elapsed.as_millis())?],
    )?;
    Ok(())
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
        let (mut store, _) = Store::<u32>::open_at(path.clone())?;
        for i in 1..=100 {
            store.update(i);
        }
        store.finish();
        let (store, value) = Store::<u32>::open_at(path.clone())?;
        store.finish();
        std::fs::remove_file(path)?;
        assert_eq!(value, 100);
        Ok(())
    }

    #[test]
    fn playtime_accumulates_across_sessions_and_preference_resets() -> Result<(), Error> {
        let path = std::env::temp_dir().join(format!("tt-time-{}.sqlite", std::process::id()));
        let (mut store, _) = Store::<u32>::open_at(path.clone())?;
        assert_eq!(store.previous_playtime, Duration::ZERO);

        let db = Connection::open(&path)?;
        add_playtime(&db, Duration::from_millis(3_599_500))?;
        add_playtime(&db, Duration::from_millis(500))?;
        drop(db);

        store.update(42);
        store.update(0);
        let before_exit = store.playtime();
        store.finish();

        let (store, _) = Store::<u32>::open_at(path.clone())?;
        assert!(store.previous_playtime.as_millis() >= 3_600_000 + before_exit.as_millis());
        store.finish();
        std::fs::remove_file(path)?;
        Ok(())
    }
}
