//! A release verifies the bytes compiled into the game, including data for
//! hardware fallbacks. The bundle tool independently hashes the source files.
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{self, Write};

pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[derive(Default)]
pub struct Manifest {
    files: BTreeMap<&'static str, &'static [u8]>,
}

impl Manifest {
    pub fn add(&mut self, path: &'static str, data: &'static [u8]) -> Result<(), String> {
        if data.is_empty() || data.iter().all(|&b| b == 0) {
            return Err(format!("Empty resource {path}"));
        }
        if self.files.contains_key(path) {
            return Err(format!("Duplicate resource {path}"));
        }
        self.files.insert(path, data);
        Ok(())
    }

    pub fn audio(&mut self) -> Result<(), String> {
        for &(name, samples) in crate::devices::SAMPLES {
            if !samples.len().is_multiple_of(2) {
                return Err(format!("Truncated PCM16 sample {name}"));
            }
            self.add(name, samples)?;
        }
        Ok(())
    }

    pub fn write(&self, mut target: impl Write) -> io::Result<()> {
        for (path, data) in &self.files {
            writeln!(target, "{}  {path}", sha256(data))?;
        }
        Ok(())
    }

    pub fn print(&self) -> io::Result<()> {
        self.write(io::stdout().lock())?;
        let bytes: usize = self.files.values().map(|file| file.len()).sum();
        eprintln!("{} embedded resources · {bytes} bytes", self.files.len());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_or_duplicate_inputs_never_hide_a_resource() -> Result<(), Box<dyn std::error::Error>> {
        let mut files = Manifest::default();
        assert!(files.add("empty", b"").is_err());
        assert!(files.add("zero", &[0; 24]).is_err());
        files.add("sample", b"abc")?;
        assert!(files.add("sample", b"123").is_err());
        let mut report = Vec::new();
        files.write(&mut report)?;
        assert_eq!(
            report,
            b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  sample\n"
        );
        Ok(())
    }
}
