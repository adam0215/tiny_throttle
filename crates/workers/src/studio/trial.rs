//! Exercise the live command protocol over private Unix socket pairs. No
//! listener, file watcher or connection to a running Studio is involved.
use super::{Action, Request, SceneFiles, Studio, dispatch, exchange, serve};
use std::{
    io,
    os::unix::net::UnixStream,
    sync::mpsc::{self, Sender},
    thread,
};

pub struct Client {
    connections: Sender<UnixStream>,
    main: Sender<Request>,
}

impl Client {
    pub fn send(&self, command: &str) -> Result<String, String> {
        let (client, server) = UnixStream::pair().map_err(|e| e.to_string())?;
        self.connections.send(server).map_err(|e| e.to_string())?;
        exchange(client, command).map_err(|e| e.to_string())
    }

    pub fn malformed_shader(&self) -> Result<String, String> {
        dispatch(
            &self.main,
            Action::Shader("@fragment fn incomplete(".into()),
        )
    }
}

pub fn rehearse(
    shaders: &'static [&'static str],
    validate: fn(&str) -> Result<(), String>,
    run: impl FnOnce(&Client) -> Result<(), String> + Send + 'static,
) -> io::Result<Studio> {
    let (main, requests) = mpsc::channel();
    let (connections, streams) = mpsc::channel();
    let files = SceneFiles::open(
        std::env::temp_dir().join(format!("frottle-trial-{}.scene", std::process::id())),
        main.clone(),
        validate,
    )?;
    let server = main.clone();
    thread::Builder::new()
        .name("studio socket".into())
        .spawn(move || {
            for stream in streams {
                if let Err(e) = serve(stream, &server, shaders) {
                    eprintln!("Studio test socket: {e}");
                }
            }
        })?;
    thread::Builder::new()
        .name("studio client".into())
        .spawn(move || {
            let client = Client { connections, main };
            let result = run(&client);
            let _ = dispatch(&client.main, Action::EndTrial(result));
        })?;
    Ok(Studio { requests, files })
}
