//! Three spare channels alongside the weather lattice. Generate in surface
//! space so gravity stays vertical through a bank. The ordinary material
//! mip chain integrates the coverage of narrow runs and fissures.
use super::{RES, noise, unorm};
use glam::{Vec2, vec2};

fn field(p: Vec2, width: u32, height: u32, seed: u32) -> f32 {
    let q = p.rem_euclid(Vec2::ONE) * vec2(width as f32, height as f32);
    let cell = q.as_uvec2();
    let sample = |x, y| {
        noise(
            (cell.x + x) % width + seed,
            (cell.y + y) % height + seed * 7,
        )
    };
    let t = q - q.floor();
    let t = t * t * (3. - 2. * t);
    let row = |y| sample(0, y) + t.x * (sample(1, y) - sample(0, y));
    row(0) + t.y * (row(1) - row(0))
}

pub(super) fn weather(x: u32, y: u32) -> [u8; 3] {
    let p = vec2(x as f32, y as f32) / RES as f32;
    let fleck = field(p, 128, 128, 19);
    let crust = field(p, 49, 53, 75) + 0.63 * fleck;
    let warp = field(p, 13, 16, 26) + 0.39 * crust;
    let mottling = field(p, 5, 6, 39) + 0.66 * warp + 0.31 * crust;
    // Water gathers into narrow rivulets and spreads as it runs down a panel.
    let path = p + vec2(0.007 * warp, 0.026 * crust);
    let runs =
        field(path, 26, 3, 92) + 0.71 * field(path, 71, 6, 77) + 0.57 * field(path, 161, 11, 51);
    // Break the contour in patches rather than carrying a continuous web
    // across each casting. The branch takes off at a different scale.
    let fork = field(p, 9, 8, 118);
    let vein = field(p, 4, 5, 34) + 0.16 * warp;
    let d = vein
        .abs()
        .min(0.55 * (fork + 0.18 * warp).abs() + 0.19 * vein.abs());
    let crack = (1. - 31. * d).max(0.) * (0.41 + 1.48 * mottling + 0.52 * fleck);
    [0.5 + 0.56 * mottling, 0.5 + 0.52 * runs, crack].map(unorm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_repeats_and_runs_follow_gravity() {
        let mut across = 0;
        let mut down = 0;
        let mut cracked = 0;
        for i in 0..RES {
            assert_eq!(weather(i, 0), weather(i, RES));
            assert_eq!(weather(0, i), weather(RES, i));
            for j in (0..RES).step_by(7) {
                let [_, s, c] = weather(i, j);
                across += u32::from(s.abs_diff(weather(i + 1, j)[1]));
                down += u32::from(s.abs_diff(weather(i, j + 1)[1]));
                cracked += u32::from(c > 32);
            }
        }
        assert!(across > 3 * down);
        assert!((50..1800).contains(&cracked));
    }
}
