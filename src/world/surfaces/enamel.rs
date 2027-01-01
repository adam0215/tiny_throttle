//! Enamel plates for Varvet. Draw the lettering from a small set of
//! centreline strokes at bake time. The four strips share one mip chain.
use super::unorm;
use glam::{Vec2, vec2};

fn stroke(p: Vec2, path: &[[i8; 2]]) -> f32 {
    let point = |[x, y]: [i8; 2]| vec2(f32::from(x), f32::from(y));
    let mut distance = f32::MAX;
    for &[a, b] in path.array_windows() {
        let v = point(b) - point(a);
        let w = p - point(a);
        let projection = (v.dot(w) / v.length_squared()).clamp(0., 1.);
        distance = distance.min((w - v * projection).length_squared());
    }
    distance.sqrt()
}

// Six units across a ten-unit cap. The ring above A is drawn separately.
fn glyph(ch: u8, p: Vec2) -> f32 {
    let line = |path: &[[i8; 2]]| stroke(p, path);
    match ch {
        b'P' => line(&[[0, 10], [0, 0], [4, 0], [6, 1], [6, 4], [4, 5], [0, 5]]),
        b'L' => line(&[[0, 0], [0, 10], [6, 10]]),
        b'A' | b'@' => {
            let a = line(&[[0, 10], [3, 0], [6, 10]]).min(line(&[[1, 7], [5, 7]]));
            if ch == b'@' {
                a.min(((p - vec2(3., -2.42)).length() - 0.92).abs() * 1.76)
            } else {
                a
            }
        }
        b'T' => line(&[[0, 0], [6, 0]]).min(line(&[[3, 0], [3, 10]])),
        b'H' => line(&[[0, 0], [0, 10]])
            .min(line(&[[6, 0], [6, 10]]))
            .min(line(&[[0, 5], [6, 5]])),
        b'0' => line(&[
            [0, 2],
            [1, 0],
            [5, 0],
            [6, 2],
            [6, 8],
            [5, 10],
            [1, 10],
            [0, 8],
            [0, 2],
        ]),
        b'1' => line(&[[1, 2], [4, 0], [4, 10]]),
        b'2' => line(&[[0, 2], [1, 0], [5, 0], [6, 2], [6, 4], [0, 10], [6, 10]]),
        b'5' => line(&[
            [6, 0],
            [0, 0],
            [0, 5],
            [2, 4],
            [5, 4],
            [6, 6],
            [6, 8],
            [5, 10],
            [1, 10],
            [0, 9],
        ]),
        b'7' => line(&[[0, 0], [6, 0], [2, 10]]),
        b't' => line(&[[2, 1], [2, 9], [3, 10], [5, 10]]).min(line(&[[0, 4], [5, 4]])),
        _ => f32::MAX,
    }
}

fn label(p: Vec2, center: Vec2, scale: Vec2, text: &[u8]) -> f32 {
    let q = (p - center) / scale + vec2(5. * text.len() as f32 - 2., 5.);
    text.iter().enumerate().fold(0., |coverage, (index, &ch)| {
        let local = q - vec2(index as f32 * 10., 0.);
        if !(-2.0..8.0).contains(&local.x) {
            return coverage;
        }
        let d = glyph(ch, local);
        (0.5 + (0.76 - d) * scale.min_element()).clamp(0., 1.)
    })
}

// A 160 by 64 backlit stencil next to the electrical warning. The runner
// is knocked out of the doorway and printed in white outside the opening.
fn exit_stencil(p: Vec2) -> f32 {
    let head = (p - vec2(41., 14.5)).length() - 5.2;
    let torso = stroke(p, &[[44, 23], [52, 33]]) - 4.65;
    let arms = stroke(p, &[[27, 24], [35, 29], [44, 22], [57, 19], [64, 28]]) - 2.7;
    let legs = stroke(p, &[[37, 53], [37, 41], [52, 33], [61, 43], [76, 43]]) - 3.36;
    let runner = (0.5 - head.min(torso).min(arms).min(legs)).clamp(0., 1.);
    let opening = (9.0..46.).contains(&p.x) && (7.0..57.).contains(&p.y);
    let mark = if opening { 1. - runner } else { runner };
    let foot = (46.0..84.).contains(&p.x) && (53.0..57.).contains(&p.y);
    let stem = stroke(p, &[[120, 12], [120, 50]]);
    let barb = stroke(p - vec2(120., 0.), &[[-20, 31], [0, 51], [20, 31]]);
    mark.max(f32::from(foot)).max(4.01 - stem.min(barb))
}

pub(super) fn plate(x: u32, y: u32) -> [u8; 4] {
    let uv = vec2(x as f32 + 0.5, (y % 64) as f32 + 0.5);
    let p = (uv - vec2(128., 32.)).abs();
    // Two inks, a narrow rim and the heads of the mounting screws.
    let (main, accent, half, local) = match y / 64 {
        0 => (
            label(uv, vec2(128., 34.), vec2(1.99, 2.85), b"PL@THALL 02"),
            0.,
            vec2(128., 32.),
            p,
        ),
        1 => {
            let stripe =
                p.x > 63. && p.x < 118. && p.y < 22. && (p.x + 0.58 * uv.y).rem_euclid(19.) < 9.;
            (
                label(uv, vec2(128., 32.), vec2(3.43, 3.54), b"10t"),
                f32::from(stripe),
                vec2(128., 32.),
                p,
            )
        }
        2 => {
            let slot = (x / 84).min(2);
            let number: &[u8] = match slot {
                0 => b"02",
                1 => b"05",
                _ => b"07",
            };
            let center = vec2(42. + 84. * slot as f32, 32.);
            (
                label(uv, center, vec2(3.46, 3.68), number),
                0.,
                vec2(42., 32.),
                (uv - center).abs(),
            )
        }
        _ if x >= 64 => {
            return [unorm(exit_stencil(uv - vec2(64., 0.))), 0, 0, 0];
        }
        _ => {
            // High-voltage warning. Frame and lightning flash use black
            // vitreous enamel over a safety-yellow triangular field.
            let local = uv - vec2(32., 32.);
            let d = (0.866 * local.x.abs() - 0.5 * local.y - 9.2).max(local.y - 18.);
            let flash = stroke(local, &[[3, -12], [-4, 2], [3, 0], [-2, 11], [-3, 7]])
                .min(stroke(local, &[[-2, 11], [2, 9]]));
            let ink = (2.1 - d.abs()).max(2.1 - flash);
            (ink, (1. - d).clamp(0., 1.), Vec2::splat(32.), local.abs())
        }
    };
    let side = half - local;
    let rim = (1.45 - (side.min_element() - 4.).abs()).clamp(0., 1.);
    let screw = (2.15 - (side - 7.).length()).clamp(0., 1.);
    [main, accent, rim, screw].map(unorm)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approach_numbers_have_distinct_ink_masks() {
        let mask = |x: u32| {
            (0_u32..84)
                .flat_map(|i| (128..192).map(move |j| plate(i + x, j)[0]))
                .collect::<Vec<_>>()
        };
        let [a, b, c] = [0, 84, 168].map(mask);
        assert!(a != b && b != c && a != c);
        assert!(a.iter().filter(|&&v| v > 128).count() > 690);
    }
}
