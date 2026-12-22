//! Offline runner. Stdout is JSON Lines, including failures.
mod budget;
mod replay;

use serde_json::json;
use std::{env, fs, path::PathBuf, process::ExitCode};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            println!("{}", json!({"ok":false, "error":error.to_string()}));
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let mut paths: Vec<_> = args.map(PathBuf::from).collect();

    match (command.as_str(), paths.as_slice()) {
        ("budget", [file]) => return budget::check(&fs::read(file)?),
        ("trace", [_]) => {}
        ("check", []) => {
            let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenarios");
            for entry in fs::read_dir(folder)? {
                let path = entry?.path();
                if path.extension().is_some_and(|ext| ext == "json") {
                    paths.push(path);
                }
            }
            paths.sort();
            if paths.is_empty() {
                return Err("no scenarios found".into());
            }
        }
        ("check", _) => {}
        ("--help" | "-h" | "", []) => {
            println!(
                "cargo lab check [scenario.json ...]\ncargo lab trace scenario.json\ncargo lab budget frame-times.json"
            );
            return Ok(());
        }
        _ => return Err("invalid arguments, see cargo lab --help".into()),
    }

    for file in paths {
        let data = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        replay::run(&data, command == "trace").map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(())
}
