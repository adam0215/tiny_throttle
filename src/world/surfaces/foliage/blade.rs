//! Two 128 × 256 leaves per layer. Fold and curl belong to the geometry.
//! Here the vein relief, pigmentation and serrations share a growth line.
//! Premultiply all three channels so the ordinary mip chain integrates them.
use super::{RES, noise};
use std::f32::consts::TAU;

pub(super) fn bake(pixels: &mut [[u8; 4]], layer: u32) {
    let (rows, rest) = pixels.as_chunks_mut::<{ RES as usize }>();
    debug_assert!(rest.is_empty());
    for (row, y) in rows.iter_mut().zip(0_u32..) {
        for (texel, x) in row.iter_mut().zip(0_u32..) {
            let species = (layer - 24) * 2 + x / 128;
            *texel = blade(species, x % 128, y);
        }
    }
}

fn fleck(x: u32, y: u32, scale: u32) -> f32 {
    let a = x / scale;
    let b = y / scale;
    let u = (x % scale) as f32 / scale as f32;
    let v = (y % scale) as f32 / scale as f32;
    let row = |b| noise(a, b) * (1. - u) + noise(a + 1, b) * u;
    row(b) * (1. - v) + row(b + 1) * v
}

fn crease(x: f32, radius: f32) -> f32 {
    (1. - x.abs() / radius).clamp(0., 1.)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "saturated premultiplied slope, albedo and coverage"
)]
fn blade(species: u32, x: u32, y: u32) -> [u8; 4] {
    let t = (y as f32 - 4.5) / 246.;
    if !(0.0..1.0).contains(&t) {
        return [0; 4];
    }
    let stem = 0.027 * (t * TAU).sin() + 0.011 * (t * 13.47).sin();
    let across = (x as f32 - 63.5) / 49. - stem;
    let u = across.abs();
    let sign = across.signum();
    let fine = noise(x + 79, y + 93);
    let blotch = fleck(x, y, 13);
    let grain = fleck(x + 26, y + 63, 4);
    let v = ((t - 0.081) / 0.919).max(0.);
    let side = v + 0.013 * sign;
    let teeth = (side * 23. + blotch * 0.396).fract();
    let lobes = (side * 31.7 + 0.641 * (v * 8.19).sin()).cos();
    let width = match species {
        0 => (4.39 - 1.051 * v) * (0.983 + 0.044 * teeth),
        1 => (6.6 - 4.47 * v) * (0.884 + 0.077 * teeth + 0.082 * lobes),
        2 => (3.99 + 0.26 * v) * (0.839 + 0.176 * lobes),
        _ => 3.91,
    };
    let envelope = (width * v * (1. - v)).max(0.038 - t * 0.037);
    let mut edge = envelope - u + grain * 0.029;
    let mut hilum = crease(across, 0.052 - t * 0.029);
    let branch = (t - 0.197 * u + 0.031 * u * u + 0.02 * sign) * 9.18
        + blotch * 0.134
        + (t * 17.63).cos() * 0.087;
    let vein = branch - branch.round();
    let mut rib = crease(vein, 0.103) * (1. - u * 0.58);
    if species == 3 {
        // The narrow needles separate towards the end of each fascicle.
        let ray = across / (0.118 + v * 0.971);
        let aligned = (ray * 3.71 + blotch * 0.093).fract().abs();
        let needle = aligned.min(1. - aligned);
        edge = edge.min((0.273 - needle) * 0.149 + 0.036 * (1. - v));
        hilum = crease(u, 0.043);
        rib = crease(needle, 0.264);
    }
    let alpha = (edge * 51. + 0.5).clamp(0., 1.);
    let speck = (grain + 0.69 * fine - 0.499).max(0.) * 1.39;
    let minor = (branch * 4.28 + 6.18 * u + grain * 0.418).sin();
    let ridge = 0.071 * rib + 0.021 * minor + 0.182 * hilum;
    let light =
        0.533 + 0.123 * t + 0.089 * u + 0.198 * blotch + 0.109 * grain + 0.077 * fine + ridge
            - speck;
    let dx = 0.5 + sign * (0.089 * u - 0.314 * hilum) + 0.147 * grain;
    let dy = 0.5 + 0.159 * rib * vein.signum() + minor * 0.049 + fine * 0.103;
    [dx, dy, light, 1.].map(|v| (v.clamp(0., 1.) * alpha * 255.).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_tile_has_a_clear_edge_and_premultiplied_detail() {
        for variant in 0..4 {
            let mut covered = 0;
            let mut bright = 0;
            for y in 0..256 {
                for x in 0..128 {
                    let [r, g, b, a] = blade(variant, x, y);
                    assert!(r.max(g).max(b) <= a);
                    covered += usize::from(a > 127);
                    bright += usize::from(b > 180);
                    if x == 0 || x == 127 || y == 0 || y == 255 {
                        assert_eq!(a, 0, "bleed from variant {variant}");
                    }
                }
            }
            assert!(
                (3_000..19_000).contains(&covered),
                "variant {variant} covers {covered}"
            );
            assert!(bright > 100);
        }
    }
}
