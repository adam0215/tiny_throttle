//! SQLite and JSON never run on the flight path. Only fixed-size snapshots cross the channel.
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use serde::{Serialize, de::DeserializeOwned};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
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
    failed: Arc<AtomicBool>,
    worker: JoinHandle<io::Result<()>>,
}

impl<T: Default + DeserializeOwned + Serialize + Send + 'static> Store<T> {
    pub fn open() -> Result<(Self, T), Error> {
        let home = std::env::home_dir().ok_or("Missing home directory")?;
        let dir = home.join("Library/Application Support/Tiny Throttle");
        std::fs::create_dir_all(&dir)?;
        let previous = home.join("Library/Application Support/Tiny Throttle Blood/pilot.sqlite");
        Self::open_with_previous(dir.join("pilot.sqlite"), Some(&previous))
    }

    /// Also used to exercise save upgrades in an isolated database.
    pub fn open_at(path: PathBuf) -> Result<(Self, T), Error> {
        Self::open_with_previous(path, None)
    }

    fn open_with_previous(path: PathBuf, previous: Option<&Path>) -> Result<(Self, T), Error> {
        let opened = Instant::now();
        // Only a new installation may borrow the other edition's pilot.
        // Validate it before creating our own file so a read failure is retryable.
        let seed = if !path.try_exists()?
            && let Some(old) = previous
            && old.try_exists()?
        {
            let mut reader = Connection::open_with_flags(old, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let tx = reader.transaction()?;
            let profile = read_profile(&tx)?;
            if let Some(json) = &profile.0 {
                serde_json::from_str::<T>(json)?;
            }
            Some(profile)
        } else {
            None
        };
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(5))?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS pilot (id INTEGER PRIMARY KEY, preferences TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS playtime (id INTEGER PRIMARY KEY, millis INTEGER NOT NULL);",
        )?;
        if let Some((preferences, millis)) = seed {
            if let Some(json) = preferences {
                tx.execute(
                    "INSERT OR IGNORE INTO pilot(id, preferences) VALUES(1, ?1)",
                    [json],
                )?;
            }
            tx.execute(
                "INSERT OR IGNORE INTO playtime(id, millis) VALUES(1, ?1)",
                [millis],
            )?;
        }
        let (preferences, millis) = read_profile(&tx)?;
        let initial: T = preferences
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?
            .unwrap_or_default();
        let previous_playtime = Duration::from_millis(millis.try_into()?);
        let mut progress = Progress {
            saved: encode(&initial)?,
            credited_ms: 0,
        };
        tx.commit()?;

        let (sender, receiver) = sync_channel::<T>(1);
        let failed = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&failed);
        let worker = thread::Builder::new()
            .name("preferences".into())
            .spawn(move || {
                let mut latest = Ok(progress.saved.clone());
                while let Ok(snapshot) = receiver.recv() {
                    let snapshot = receiver.try_recv().unwrap_or(snapshot);
                    latest = encode(&snapshot);
                    let ok = latest
                        .as_ref()
                        .is_ok_and(|json| progress.save(&mut db, json, opened.elapsed()).is_ok());
                    flag.store(!ok, Ordering::Release);
                }
                // Retry a failed checkpoint and add only the uncredited time.
                let json = latest.map_err(|e| io::Error::other(e.to_string()))?;
                progress
                    .save(&mut db, &json, opened.elapsed())
                    .map_err(|e| io::Error::other(format!("Could not save pilot: {e}")))
            })?;
        Ok((
            Self {
                writer: Some(Writer {
                    sender,
                    worker,
                    failed,
                }),
                pending: None,
                opened,
                previous_playtime,
            },
            initial,
        ))
    }

    pub fn save_failed(&self) -> bool {
        self.writer
            .as_ref()
            .is_some_and(|writer| writer.failed.load(Ordering::Acquire))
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
        let Some(Writer { sender, worker, .. }) = self.writer.take() else {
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

const MAX_PREFERENCES: usize = 1 << 20;

fn encode(snapshot: &impl Serialize) -> Result<String, Error> {
    let json = serde_json::to_string(snapshot)?;
    if json.len() > MAX_PREFERENCES {
        return Err("Pilot preferences exceed 1 MiB".into());
    }
    Ok(json)
}

fn read_profile(db: &Connection) -> Result<(Option<String>, i64), Error> {
    let json = if db.table_exists(None, "pilot")? {
        db.query_row("SELECT preferences FROM pilot WHERE id=1", [], |row| {
            if row.get_ref(0)?.as_str()?.len() > MAX_PREFERENCES {
                return Err(rusqlite::Error::InvalidQuery);
            }
            row.get::<_, String>(0)
        })
        .optional()?
    } else {
        None
    };
    let millis = if db.table_exists(None, "playtime")? {
        db.query_row("SELECT millis FROM playtime WHERE id=1", [], |row| {
            row.get::<_, i64>(0)
        })
        .optional()?
        .unwrap_or_default()
    } else {
        0
    };
    if millis < 0 {
        return Err("Negative pilot playtime".into());
    }
    Ok((json, millis))
}

struct Progress {
    saved: String,
    credited_ms: i64,
}

impl Progress {
    fn save(&mut self, db: &mut Connection, json: &str, elapsed: Duration) -> Result<(), Error> {
        let ms = i64::try_from(elapsed.as_millis())?.max(self.credited_ms);
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // An idle window may have an older snapshot than another window.
        if self.saved != json {
            tx.execute(
                "INSERT OR REPLACE INTO pilot(id, preferences) VALUES(1, ?1)",
                [json],
            )?;
        } else {
            tx.execute(
                "INSERT OR IGNORE INTO pilot(id, preferences) VALUES(1, ?1)",
                [json],
            )?;
        }
        add_playtime(&tx, ms - self.credited_ms)?;
        tx.commit()?;
        self.credited_ms = ms;
        json.clone_into(&mut self.saved);
        Ok(())
    }
}

fn add_playtime(db: &Connection, millis: i64) -> Result<(), Error> {
    // SQLite promotes overflowing integer sums to REAL. Reject the entire
    // checkpoint instead so a later retry can credit exactly the same interval.
    let rows = db.execute(
        "INSERT INTO playtime (id, millis) VALUES (1, ?1)
         ON CONFLICT(id) DO UPDATE SET millis = millis + excluded.millis
         WHERE typeof(millis) = 'integer' AND millis BETWEEN 0 AND 9223372036854775807 - excluded.millis",
        [millis],
    )?;
    if rows == 0 {
        return Err("Invalid or overflowing pilot playtime".into());
    }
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

fn report(path: &str, data: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let path = Path::new(path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    crate::atomic_file::replace(path, |file| file.write_all(data))
}

pub fn write_flight_report(stem: &str, csv: &str, recording: Option<&str>) -> io::Result<()> {
    if let Some(track) = recording {
        report(&format!("{stem}.track"), track.as_bytes())?;
    }
    report(&format!("{stem}.csv"), csv.as_bytes())
}

pub fn write_samples(path: &str, samples: &[u64]) -> Result<(), Error> {
    report(path, &serde_json::to_vec(samples)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_checkpoint_rolls_back_both_time_and_preferences() -> Result<(), Error> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE TABLE pilot (id INTEGER PRIMARY KEY, preferences TEXT NOT NULL);
             CREATE TABLE playtime (id INTEGER PRIMARY KEY, millis INTEGER NOT NULL);",
        )?;
        let mut a = Progress {
            saved: String::new(),
            credited_ms: 0,
        };
        let mut b = Progress {
            saved: String::new(),
            credited_ms: 0,
        };
        a.save(&mut db, "1", Duration::from_secs(3))?;
        b.save(&mut db, "2", Duration::from_secs(11))?;
        a.save(&mut db, "1", Duration::from_secs(5))?;
        assert_eq!(read_profile(&db)?, (Some("2".into()), 16_000));

        db.execute("UPDATE playtime SET millis=?1", [i64::MAX])?;
        assert!(a.save(&mut db, "3", Duration::from_secs(6)).is_err());
        assert_eq!(read_profile(&db)?, (Some("2".into()), i64::MAX));
        db.execute("UPDATE playtime SET millis=16000", [])?;
        a.save(&mut db, "3", Duration::from_secs(9))?;
        a.save(&mut db, "3", Duration::from_secs(9))?;
        assert_eq!(read_profile(&db)?, (Some("3".into()), 20_000));
        Ok(())
    }

    #[test]
    fn the_other_editions_time_only_profile_is_read_once_and_never_written() -> Result<(), Error> {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("tt-new-{}.sqlite", std::process::id()));
        let old = dir.join(format!("tt-old-{}.sqlite", std::process::id()));
        Connection::open(&old)?.execute_batch(
            "CREATE TABLE playtime (id INTEGER PRIMARY KEY, millis INTEGER NOT NULL);
             INSERT INTO playtime VALUES(1, 12345);",
        )?;
        let original = std::fs::read(&old)?;
        let (mut store, value) = Store::<u32>::open_with_previous(path.clone(), Some(&old))?;
        assert_eq!(value, 0);
        assert_eq!(store.previous_playtime.as_millis(), 12_345);
        store.update(42);
        store.finish()?;
        assert_eq!(std::fs::read(&old)?, original);
        std::fs::write(&old, b"unreadable pilot")?;
        let (store, value) = Store::<u32>::open_with_previous(path.clone(), Some(&old))?;
        assert_eq!(value, 42);
        store.finish()?;
        std::fs::remove_file(old)?;
        std::fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn unchanged_checkpoint_cannot_revert_another_windows_settings() -> Result<(), Error> {
        let path = std::env::temp_dir().join(format!("tt-windows-{}.sqlite", std::process::id()));
        let (mut first, old) = Store::<u32>::open_at(path.clone())?;
        let (mut second, _) = Store::<u32>::open_at(path.clone())?;
        second.update(42);
        second.finish()?;
        first.update(old);
        first.finish()?;
        let (last, value) = Store::<u32>::open_at(path.clone())?;
        last.finish()?;
        std::fs::remove_file(path)?;
        assert_eq!(value, 42);
        Ok(())
    }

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
        add_playtime(&db, 3_599_500)?;
        add_playtime(&db, 500)?;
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
