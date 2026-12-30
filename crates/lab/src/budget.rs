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
    let rank = frames.len() - frames.len() / 20;
    let p95 = *frames.select_nth_unstable(rank - 1).1;
    let count = u128::try_from(frames.len())?;
    let total: u128 = frames.iter().copied().map(u128::from).sum();
    // Divide the allowed total only after scaling it by the sample count.
    // The integer mean alone can hide a fractional nanosecond over budget.
    let meets =
        |fps| p95 <= SECOND_NS / fps && total <= count * u128::from(SECOND_NS) / u128::from(fps);
    let ok = meets(INTERNAL_FPS);
    crate::report(
        json!({"ok":ok, "samples":frames.len(), "p95_ns":p95, "mean_ns":total/count,
        "internal_fps": INTERNAL_FPS, "public_fps": PUBLIC_FPS, "public_pass":meets(PUBLIC_FPS)}),
    )?;
    if !ok {
        return Err("internal frame budget exceeded".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_boundary_and_largest_intervals_are_exact() -> Result<()> {
        let mut frames = vec![14_285_714u64; 600];
        *frames.last_mut().ok_or("last frame")? += 171;
        check(&serde_json::to_vec(&frames)?)?;
        *frames.last_mut().ok_or("last frame")? += 1;
        assert!(check(&serde_json::to_vec(&frames)?).is_err());
        frames.fill(u64::MAX);
        assert!(check(&serde_json::to_vec(&frames)?).is_err());
        Ok(())
    }

    #[test]
    fn distinguishes_margin_from_public_goal() -> Result<()> {
        assert!(check(&serde_json::to_vec(&vec![14_285_714; 600])?).is_ok());
        assert!(check(&serde_json::to_vec(&vec![15_000_000; 600])?).is_err());
        assert!(check(b"[]").is_err());
        Ok(())
    }
}
