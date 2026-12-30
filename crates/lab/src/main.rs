//! Offline runner. Stdout is JSON Lines, including failures.
mod budget;
mod parity;
mod record;
mod replay;
mod smoke;

use serde_json::json;
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = report(json!({"ok":false, "error":error.to_string()}));
            ExitCode::FAILURE
        }
    }
}

fn report(line: impl std::fmt::Display) -> Result<()> {
    writeln!(io::stdout().lock(), "{line}")?;
    Ok(())
}

fn run() -> Result<()> {
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let mut paths: Vec<_> = args.map(PathBuf::from).collect();

    match (command.as_str(), paths.as_slice()) {
        ("budget", [file]) => return budget::check(&fs::read(file)?),
        ("parity", []) => return parity::check(),
        ("smoke", []) => return smoke::check(),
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
            return report(
                "cargo lab check [scenario.json ...]\ncargo lab trace scenario.json\ncargo lab smoke\ncargo lab parity\ncargo lab budget frame-times.json",
            );
        }
        _ => return Err("invalid arguments, see cargo lab --help".into()),
    }

    let output = if command == "trace" {
        replay::Output::Trace
    } else {
        replay::Output::Check
    };
    for file in paths {
        let data = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        replay::run(&data, output).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(())
}
