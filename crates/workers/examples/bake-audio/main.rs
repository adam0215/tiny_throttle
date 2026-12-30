//! Recut the mono contact and airframe samples from the six original CC0 masters.
#[path = "../../src/atomic_file.rs"]
mod atomic_file;
mod filter;
mod recipe;

use recipe::{CUTS, Clip, Cut, RATE};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

const BANK: &str = "crates/workers/src/devices/audio/samples";
const HELP: &str = "Usage  scripts/bake-audio MASTERS\nCut local CC0 recordings into mono 24 kHz PCM for the mixer.";

fn master(entries: &[PathBuf], id: u32) -> io::Result<&Path> {
    let prefix = format!("{id}__");
    let mut files = entries.iter().filter(|file| {
        file.file_name()
            .is_some_and(|s| s.as_encoded_bytes().starts_with(prefix.as_bytes()))
            && file.is_file()
    });
    let path = files
        .next()
        .ok_or_else(|| io::Error::other(format!("Missing master {prefix}*")))?;
    if files.next().is_some() {
        return Err(io::Error::other(format!("Duplicate master {id}")));
    }
    Ok(path)
}

fn decode(path: &Path, end_ms: usize) -> io::Result<Vec<u8>> {
    // Limit field recordings to the prefix needed by the last cut on this master.
    let seconds = end_ms / 1000 + 1;
    let rate = RATE.to_string();
    let output = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(path.canonicalize()?)
        .args([
            "-ac",
            "1",
            "-ar",
            &rate,
            "-t",
            &seconds.to_string(),
            "-f",
            "f32le",
            "-",
        ])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "Cannot decode {}. {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let bytes = output.stdout;
    if !bytes.len().is_multiple_of(4)
        || bytes.len() < 4 * recipe::frames(end_ms)
        || bytes.len() > 4 * RATE * (seconds + 1)
    {
        return Err(io::Error::other(format!(
            "Incomplete or invalid recording {}",
            path.display()
        )));
    }
    Ok(bytes)
}

fn prepare(
    folder: &Path,
    mut read: impl FnMut(&Path, usize) -> io::Result<Vec<u8>>,
) -> io::Result<BTreeMap<&'static str, Clip>> {
    let entries = fs::read_dir(folder)?
        .map(|file| file.map(|entry| entry.path()))
        .collect::<io::Result<Vec<_>>>()?;
    let mut sources = BTreeMap::new();
    for cut in &CUTS {
        let path = master(&entries, cut.source)?;
        sources.entry(path).or_insert_with(Vec::new).push(cut);
    }
    let mut clips = BTreeMap::new();
    for (path, cuts) in sources {
        let end = cuts.iter().map(|cut| cut.ms.end).max().unwrap_or_default();
        let data = read(path, end)?;
        let (samples, tail) = data.as_chunks::<4>();
        if !tail.is_empty() {
            return Err(io::Error::other("Incomplete float32 sample"));
        }
        for cut in cuts {
            let input = samples
                .get(cut.range())
                .ok_or_else(|| io::Error::other(format!("Short recording for {}", cut.name)))?;
            let input: Vec<_> = input.iter().copied().map(f32::from_le_bytes).collect();
            clips.insert(cut.name, recipe::bake(cut, &input)?);
        }
    }
    Ok(clips)
}

fn recut(folder: &Path) -> io::Result<()> {
    // A missing file, failed decode or silent take must leave the entire bank alone.
    let bank = prepare(folder, decode)?;
    for Cut { name, .. } in CUTS {
        let clip = bank.get(name).ok_or_else(|| io::Error::other(name))?;
        let path = Path::new(BANK).join(format!("{name}.pcm"));
        atomic_file::replace(&path, |file| file.write_all(&clip.bytes))?;
        let seconds = (clip.bytes.len() / 2) as f64 / RATE as f64;
        println!(
            "{name:12} {seconds:.3}s  peak {:.2}  RMS {:.3}",
            clip.peak, clip.rms
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let (Some(folder), None) = (args.next(), args.next()) else {
        eprintln!("{HELP}");
        return ExitCode::from(2);
    };
    if folder == "--help" || folder == "-h" {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match recut(Path::new(&folder)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
