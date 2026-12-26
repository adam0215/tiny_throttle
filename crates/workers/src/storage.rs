//! SQLite and JSON never run on the flight path. Only fixed-size snapshots cross the channel.
use rusqlite::{Connection, OptionalExtension};
use serde::{Serialize, de::DeserializeOwned};
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

type Error = Box<dyn std::error::Error>;

pub struct Store<T> {
    writer: Option<Writer<T>>,
    pending: Option<T>,

    opened: Instant,
    previous_playtime: Duration,
}

struct Writer<T> {
    sender: SyncSender<T>,
    worker: JoinHandle<io::Result<()>>,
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
                // Snapshots replace one another. A successful retry supersedes
                // an earlier error, but a failed final save must reach the host.
                let mut saved = Ok(());
                for snapshot in receiver {
                    saved = save(&db, &snapshot)
                        .map_err(|e| io::Error::other(format!("Could not save preferences: {e}")));
                }
                let time = add_playtime(&db, opened.elapsed())
                    .map_err(|e| io::Error::other(format!("Could not save playtime: {e}")));
                saved.and(time)
            })?;
        Ok((
            Self {
                writer: Some(Writer { sender, worker }),
                pending: None,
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
        if let Some(value) = self.pending.take()
            && let Some(writer) = &self.writer
            && let Err(TrySendError::Full(value) | TrySendError::Disconnected(value)) =
                writer.sender.try_send(value)
        {
            self.pending = Some(value);
        }
    }
}

impl<T> Store<T> {
    /// Shutdown only, after the last frame.
    pub fn finish(mut self) -> io::Result<()> {
        self.close()
    }

    fn close(&mut self) -> io::Result<()> {
        let Some(Writer { sender, worker }) = self.writer.take() else {
            return Ok(());
        };
        let sent = self.pending.take().map(|value| sender.send(value));
        drop(sender);
        worker
            .join()
            .map_err(|_| io::Error::other("Preferences worker failed"))??;
        if let Some(Err(_)) = sent {
            return Err(io::Error::other(
                "Preferences worker stopped before final save",
            ));
        }
        Ok(())
    }
}

impl<T> Drop for Store<T> {
    fn drop(&mut self) {
        if let Err(error) = self.close() {
            eprintln!("{error}");
        }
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
    fn early_return_still_saves_the_last_pending_change() -> Result<(), Error> {
        let path = std::env::temp_dir().join(format!("tt-drop-{}.sqlite", std::process::id()));
        let (mut store, _) = Store::<u32>::open_at(path.clone())?;
        store.pending = Some(42);
        drop(store);
        let db = Connection::open(&path)?;
        let value: String =
            db.query_row("SELECT preferences FROM pilot WHERE id=1", [], |row| {
                row.get(0)
            })?;
        assert_eq!(value, "42");
        drop(db);
        std::fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn failed_final_write_reaches_the_caller() -> Result<(), Error> {
        let path = std::env::temp_dir().join(format!("tt-error-{}.sqlite", std::process::id()));
        let (mut store, _) = Store::<u32>::open_at(path.clone())?;
        Connection::open(&path)?.execute_batch(
            "CREATE TRIGGER reject BEFORE INSERT ON pilot BEGIN SELECT RAISE(FAIL, 'save rejected'); END;"
        )?;
        store.update(42);
        let result = store.finish();
        std::fs::remove_file(path)?;
        assert!(result.is_err_and(|e| e.to_string().contains("save rejected")));
        Ok(())
    }

    #[test]
    fn last_change_wins_on_exit() -> Result<(), Error> {
        let path = std::env::temp_dir().join(format!("tt-{}.sqlite", std::process::id()));
        let (mut store, _) = Store::<u32>::open_at(path.clone())?;
        for i in 1..=100 {
            store.update(i);
        }
        store.finish()?;
        let (store, value) = Store::<u32>::open_at(path.clone())?;
        store.finish()?;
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
        store.finish()?;

        let (store, _) = Store::<u32>::open_at(path.clone())?;
        assert!(store.previous_playtime.as_millis() >= 3_600_000 + before_exit.as_millis());
        store.finish()?;
        std::fs::remove_file(path)?;
        Ok(())
    }
}
