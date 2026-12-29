//! Studio's local control socket and model compiler. Neither runs on the render thread.
mod files;
mod trial;
pub use files::{Notice, SceneFiles, SceneJob};
pub use trial::{Client, rehearse};

use std::{
    fs,
    io::{self, Read, Write},
    net::Shutdown,
    os::unix::{
        fs::{FileTypeExt, OpenOptionsExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::Path,
    process::Command,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, SystemTime},
};

const SOCKET: &str = "target/frottle-studio.sock";
const SCENE: &str = "target/studio.scene";
const EDIT: &str = "target/studio.edit";
const TIMEOUT: Duration = Duration::from_secs(90);

const MAX_EDIT_BYTES: usize = 65_536;

fn read_edit(input: impl Read) -> io::Result<String> {
    let mut text = String::new();
    input
        .take(MAX_EDIT_BYTES as u64 + 1)
        .read_to_string(&mut text)?;
    if text.len() > MAX_EDIT_BYTES {
        return Err(io::Error::other("Studio edit exceeds 64 KiB"));
    }
    Ok(text)
}

fn read_script(path: &Path) -> io::Result<String> {
    let file = fs::File::options()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)?;
    let before = file.metadata()?;
    if !before.is_file() || before.len() > MAX_EDIT_BYTES as u64 {
        return Err(io::Error::other(
            "Expected a regular Studio script of at most 64 KiB",
        ));
    }
    let text = read_edit(&file)?;
    let after = file.metadata()?;
    if before.len() != text.len() as u64
        || before.len() != after.len()
        || before.modified()? != after.modified()?
    {
        return Err(io::Error::other("Studio script changed while reading"));
    }
    // Files are data edits, never socket instructions like capture or quit.
    Ok(format!("apply {text}"))
}

pub fn saved_scene() -> io::Result<String> {
    read_script(Path::new(SCENE))
}

pub fn export(bytes: &[u8]) -> io::Result<()> {
    io::stdout().write_all(bytes)
}

pub fn send(command: &str) -> io::Result<String> {
    let socket = UnixStream::connect(SOCKET).map_err(|e| {
        io::Error::other(format!("Start cargo studio in this checkout first ({e})"))
    })?;
    exchange(socket, command)
}

fn exchange(mut socket: UnixStream, command: &str) -> io::Result<String> {
    socket.set_read_timeout(Some(TIMEOUT))?;
    socket.write_all(command.as_bytes())?;
    socket.shutdown(Shutdown::Write)?;
    let mut response = String::new();
    socket.read_to_string(&mut response)?;
    match response.strip_prefix("OK ") {
        Some(text) => Ok(text.to_owned()),
        None => Err(io::Error::other(response)),
    }
}

pub enum Action {
    Command(String),
    Model(Vec<u8>),
    Scenery(Vec<u8>),
    Shader(String),
    EndTrial(Result<(), String>),
}

pub struct Request {
    pub action: Action,
    pub reply: Sender<Result<String, String>>,
}

fn dispatch(tx: &Sender<Request>, action: Action) -> Result<String, String> {
    let (reply, result) = mpsc::channel();
    tx.send(Request { action, reply })
        .map_err(|e| e.to_string())?;
    result.recv_timeout(TIMEOUT).map_err(|e| e.to_string())?
}

#[derive(Clone, Copy)]
enum Source {
    Model,
    Scenery,
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Scenery => "scenery",
        }
    }

    fn modified(self) -> Option<SystemTime> {
        let files = match self {
            Self::Model => [
                "src/world/mesh",
                "src/world/mesh.rs",
                "crates/studio/examples/model.rs",
            ],
            Self::Scenery => [
                "src/world/blueprint",
                "src/world/blueprint.rs",
                "crates/studio/examples/scenery.rs",
            ],
        };
        files.into_iter().map(Path::new).filter_map(modified).max()
    }

    fn compile(self, tx: &Sender<Request>) -> Result<String, String> {
        let build = Command::new(env!("CARGO"))
            .args([
                "run",
                "--offline",
                "--locked",
                "--quiet",
                "-j1",
                "-p",
                "frottle-studio",
                "--example",
                self.name(),
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if !build.status.success() {
            return Err(String::from_utf8_lossy(&build.stderr).into_owned());
        }
        dispatch(
            tx,
            match self {
                Self::Model => Action::Model(build.stdout),
                Self::Scenery => Action::Scenery(build.stdout),
            },
        )
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.is_dir() {
        // The parent directory's timestamp also changes on deletion.
        fs::read_dir(path)
            .ok()?
            .flatten()
            .filter_map(|entry| modified(&entry.path()))
            .chain(meta.modified().ok())
            .max()
    } else if meta.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
        meta.modified().ok()
    } else {
        None
    }
}

fn shader_revision(names: &[&str]) -> Vec<Option<SystemTime>> {
    names
        .iter()
        .map(|name| {
            fs::metadata(Path::new("src/world").join(name))
                .ok()?
                .modified()
                .ok()
        })
        .collect()
}

pub fn shader_source(base: &Path, names: &[&str]) -> io::Result<String> {
    let mut source = String::new();
    for name in names {
        source.push_str(&fs::read_to_string(base.join(name))?);
        source.push('\n');
    }
    Ok(source)
}

fn reload_shader(tx: &Sender<Request>, names: &[&str]) -> Result<String, String> {
    let source = shader_source(Path::new("src/world"), names).map_err(|e| e.to_string())?;
    dispatch(tx, Action::Shader(source))
}

fn serve(mut stream: UnixStream, tx: &Sender<Request>, shaders: &[&str]) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let command = match read_edit(&mut stream) {
        Ok(command) => command,
        Err(error) => return write!(stream, "{error}"),
    };
    if command.is_empty() {
        return Ok(());
    }
    let result = match command.as_str() {
        "reload" => Source::Model.compile(tx),
        "scenery" => Source::Scenery.compile(tx),
        "shaders" => reload_shader(tx, shaders),
        _ => dispatch(tx, Action::Command(command)),
    };
    match result {
        Ok(s) => write!(stream, "OK {s}"),
        Err(e) => write!(stream, "{e}"),
    }
}

pub struct Studio {
    // Drop the receiver first to release any load awaiting a preview reply
    // before the file worker drains pending writes and joins.
    pub requests: Receiver<Request>,
    pub files: SceneFiles,
}

pub fn start(
    shaders: &'static [&'static str],
    validate: fn(&str) -> Result<(), String>,
) -> io::Result<Studio> {
    fs::create_dir_all("target")?;
    let socket = Path::new(SOCKET);
    if fs::symlink_metadata(socket).is_ok_and(|m| m.file_type().is_socket())
        && UnixStream::connect(socket).is_err_and(|e| e.kind() == io::ErrorKind::ConnectionRefused)
    {
        fs::remove_file(socket)?;
    }
    let listener = UnixListener::bind(socket)?;
    fs::set_permissions(socket, fs::Permissions::from_mode(0o600))?;
    let (tx, rx) = mpsc::channel();
    let files = SceneFiles::start(tx.clone(), validate)?;
    let watch = tx.clone();
    thread::spawn(move || {
        let mut sources = [Source::Model, Source::Scenery].map(|s| (s, s.modified()));
        let mut shader_times = shader_revision(shaders);
        let edit_time = || fs::metadata(EDIT).ok()?.modified().ok();
        let mut edited = edit_time();
        loop {
            thread::sleep(Duration::from_millis(400));
            let edit = edit_time();
            if edit != edited {
                edited = edit;
                if edit.is_some() {
                    thread::sleep(Duration::from_millis(120));
                    if edit_time() == edit
                        && let Err(error) = read_script(Path::new(EDIT))
                            .map_err(|e| e.to_string())
                            .and_then(|text| dispatch(&watch, Action::Command(text)))
                    {
                        eprintln!("Keeping previous preview. {error}");
                    }
                }
            }
            let times = shader_revision(shaders);
            if times != shader_times {
                shader_times = times;
                thread::sleep(Duration::from_millis(120));
                if shader_revision(shaders) == shader_times {
                    match reload_shader(&watch, shaders) {
                        Ok(state) => eprintln!("Updated shaders {state}"),
                        Err(e) => eprintln!("Keeping previous shaders. {e}"),
                    }
                }
            }
            for (source, last) in &mut sources {
                let next = source.modified();
                if next == *last || next.is_none() {
                    continue;
                }
                *last = next;
                thread::sleep(Duration::from_millis(180));
                if source.modified() == *last {
                    match source.compile(&watch) {
                        Ok(state) => eprintln!("Reloaded {state}"),
                        Err(e) => eprintln!("Keeping previous {}. {e}", source.name()),
                    }
                }
            }
        }
    });
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            if let Err(e) = serve(stream, &tx, shaders) {
                eprintln!("Studio client: {e}");
            }
        }
    });
    Ok(Studio {
        requests: rx,
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_must_be_a_regular_file_in_the_checkout() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("frottle-script-{}", std::process::id()));
        fs::create_dir(&root)?;
        let file = root.join("edit");
        let link = root.join("redirect");
        fs::write(&file, "reset")?;
        std::os::unix::fs::symlink(&file, &link)?;
        let linked = read_script(&link);
        let ordinary = read_script(&file);
        let directory = read_script(&root);
        fs::remove_dir_all(&root)?;
        assert!(linked.is_err());
        assert!(directory.is_err());
        assert_eq!(ordinary?, "apply reset");
        Ok(())
    }

    #[test]
    fn long_edits_are_read_in_full_or_rejected() -> io::Result<()> {
        let text = "get\n".repeat(MAX_EDIT_BYTES / 4);
        assert_eq!(read_edit(text.as_bytes())?, text);
        assert!(read_edit(format!("{text}reset").as_bytes()).is_err());
        Ok(())
    }
}
