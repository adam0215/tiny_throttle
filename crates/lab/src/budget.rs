//! Measure end-to-end frame intervals, never synthetic headless throughput.
use crate::Result;
use serde_json::json;

const INTERNAL_FPS: u64 = 70;
const PUBLIC_FPS: u64 = 60;
const SECOND_NS: u64 = 1_000_000_000;

pub(super) fn check(bytes: &[u8]) -> Result<()> {
    let mut frames: Vec<u64> = serde_json::from_slice(bytes)?;
    if frames.len() < 600 || frames.contains(&0) {
        return Err("supply at least 600 positive frame intervals in nanoseconds".into());
    }
    frames.sort_unstable();
    let rank = frames.len() - frames.len() / 20;
    let p95 = *frames.get(rank - 1).ok_or("no frame times")?;
    let count = u128::try_from(frames.len())?;
    let total: u128 = frames.iter().copied().map(u128::from).sum();
    let meets =
        |fps| p95 <= SECOND_NS / fps && total * u128::from(fps) <= count * u128::from(SECOND_NS);
    let ok = meets(INTERNAL_FPS);
    println!(
        "{}",
        json!({"ok":ok, "samples":frames.len(), "p95_ns":p95, "mean_ns":total/count,
        "internal_fps": INTERNAL_FPS, "public_fps": PUBLIC_FPS, "public_pass":meets(PUBLIC_FPS)})
    );
    if !ok {
        return Err("internal frame budget exceeded".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_margin_from_public_goal() -> Result<()> {
        assert!(check(&serde_json::to_vec(&vec![14_285_714; 600])?).is_ok());
        assert!(check(&serde_json::to_vec(&vec![15_000_000; 600])?).is_err());
        assert!(check(b"[]").is_err());
        Ok(())
    }
}
