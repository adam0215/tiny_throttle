//! Panel and socket transactions share one writer. Capture the script at
//! the click, verify it in an empty preview and only then replace the file.
use super::{Action, MAX_EDIT_BYTES, Request, SCENE, dispatch, read_script};
use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread::{self, JoinHandle};

type Reply = Sender<Result<String, String>>;

pub enum SceneJob {
    Save(String),
    Load,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Notice {
    Saved,
    Loaded,
    SaveError,
    LoadError,
}

struct Task {
    job: SceneJob,
    reply: Option<Reply>,
}

impl Task {
    fn answer(self, result: Result<String, String>, notices: &Sender<Notice>) {
        if let Some(reply) = self.reply {
            let _ = reply.send(result);
            return;
        }
        let saved = matches!(self.job, SceneJob::Save(_));
        if let Err(message) = &result {
            eprintln!("Studio scene: {message}");
        }
        let _ = notices.send(match (saved, result.is_ok()) {
            (true, true) => Notice::Saved,
            (false, true) => Notice::Loaded,
            (true, false) => Notice::SaveError,
            (false, false) => Notice::LoadError,
        });
    }
}

fn save(
    path: &Path,
    text: &str,
    validate: fn(&str) -> Result<(), String>,
) -> Result<String, String> {
    if text.len() > MAX_EDIT_BYTES {
        return Err("Studio edit exceeds 64 KiB".into());
    }
    validate(text)?;
    crate::atomic_file::replace(path, |file| {
        file.write_all(text.as_bytes())?;
        file.sync_all()
    })
    .map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

pub struct SceneFiles {
    tx: Option<SyncSender<Task>>,
    notices: Sender<Notice>,
    results: Receiver<Notice>,
    worker: Option<JoinHandle<()>>,
}

impl SceneFiles {
    pub(super) fn start(
        main: Sender<Request>,
        validate: fn(&str) -> Result<(), String>,
    ) -> io::Result<Self> {
        Self::open(SCENE.into(), main, validate)
    }

    pub(super) fn open(
        path: std::path::PathBuf,
        main: Sender<Request>,
        validate: fn(&str) -> Result<(), String>,
    ) -> io::Result<Self> {
        let (tx, rx) = mpsc::sync_channel::<Task>(16);
        let (notices, results) = mpsc::channel();
        let done = notices.clone();
        let worker = thread::Builder::new()
            .name("studio files".into())
            .spawn(move || {
                for task in rx {
                    let result = match &task.job {
                        SceneJob::Save(text) => save(&path, text, validate),
                        SceneJob::Load => read_script(&path)
                            .map_err(|e| e.to_string())
                            .and_then(|text| dispatch(&main, Action::Command(text))),
                    };
                    task.answer(result, &done);
                }
            })?;
        Ok(Self {
            tx: Some(tx),
            notices,
            results,
            worker: Some(worker),
        })
    }

    pub fn submit(&self, job: SceneJob, reply: Option<Reply>) {
        let task = Task { job, reply };
        if let Some(tx) = &self.tx
            && let Err(error) = tx.try_send(task)
        {
            let (task, message) = match error {
                mpsc::TrySendError::Full(task) => (task, "Studio save queue full"),
                mpsc::TrySendError::Disconnected(task) => (task, "Studio file worker stopped"),
            };
            task.answer(Err(message.into()), &self.notices);
        }
    }

    pub fn notice(&self) -> Option<Notice> {
        self.results.try_iter().last()
    }
}

impl Drop for SceneFiles {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn closing_during_a_load_releases_the_request_and_finishes_the_next_save()
    -> Result<(), Box<dyn std::error::Error>> {
        let path =
            std::env::temp_dir().join(format!("frottle-closing-{}.scene", std::process::id()));
        fs::write(&path, "world skaret")?;
        let (main, requests) = mpsc::channel();
        let files = SceneFiles::open(path.clone(), main, |_| Ok(()))?;
        let studio = super::super::Studio { requests, files };
        let (reply, result) = mpsc::channel();
        studio.files.submit(SceneJob::Load, Some(reply));
        studio
            .files
            .submit(SceneJob::Save("world koket".into()), None);
        drop(studio);
        assert!(result.recv()?.is_err());
        assert_eq!(fs::read_to_string(&path)?, "world koket");
        fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn closing_drains_ordered_saves_and_rejected_scripts_preserve_the_scene()
    -> Result<(), Box<dyn std::error::Error>> {
        let path =
            std::env::temp_dir().join(format!("frottle-ordered-{}.scene", std::process::id()));
        let (main, requests) = mpsc::channel();
        let files = SceneFiles::open(path.clone(), main, |text| {
            text.starts_with("world ")
                .then_some(())
                .ok_or_else(|| "invalid replay".into())
        })?;
        let (reply, result) = mpsc::channel();
        files.submit(SceneJob::Save("world varvet".into()), None);
        files.submit(SceneJob::Load, Some(reply.clone()));
        let load = requests.recv_timeout(std::time::Duration::from_secs(2))?;
        assert!(matches!(load.action, Action::Command(s) if s == "apply world varvet"));
        load.reply.send(Ok("loaded".into()))?;
        assert_eq!(files.notice(), Some(Notice::Saved));
        files.submit(SceneJob::Save("world koket".into()), Some(reply.clone()));
        files.submit(SceneJob::Save("quit".into()), Some(reply.clone()));
        files.submit(SceneJob::Save("world ".repeat(MAX_EDIT_BYTES)), Some(reply));
        drop(files);
        assert_eq!(result.recv()??, "loaded");
        assert_eq!(result.recv()??, path.display().to_string());
        assert_eq!(result.recv()?, Err("invalid replay".into()));
        assert!(result.recv()?.is_err());
        assert_eq!(fs::read_to_string(&path)?, "world koket");
        fs::remove_file(path)?;
        Ok(())
    }
}
