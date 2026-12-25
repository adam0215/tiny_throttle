//! Periodic microrelief for regional.wgsl and terrain.wgsl, layers 15..19.
//! Z is the second moment (roughness² + slope energy). Filtering it along
//! with the signed gradients preserves unresolved relief as extra roughness.
use super::{RES, noise, unorm};
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

const ASPHALT: u32 = 0;
const CONCRETE: u32 = 1;
const SAND: u32 = 2;
const LITTER: u32 = 3;
const STRAW: u32 = 4;
pub(super) const COUNT: u32 = 5;
const SIDE: i32 = RES as i32;

// Height in texels, perceptual roughness and relative brightness.
fn bed(kind: u32, x: u32, y: u32) -> Vec3 {
    let n = noise(x + kind * 19, y);
    let fleck = noise(x, y + 71);
    match kind {
        ASPHALT => vec3(0.43 * n, 0.77 + 0.12 * fleck, 0.41 + 0.21 * n),
        CONCRETE => {
            let brush = noise(x / 32, y);
            vec3(
                0.19 * n + 0.09 * brush,
                0.78 + 0.13 * n,
                0.515 + 0.13 * fleck + 0.057 * brush,
            )
        }
        SAND => {
            // Asymmetric ripple faces. Integer harmonics meet across the
            // repeat, including the lateral drift of the crest.
            let u = x as f32 * TAU / RES as f32;
            let v = y as f32 * TAU / RES as f32;
            let phase = v * 7. + (u * 2. + v).sin() * 1.14 + (u * 5. - v * 2.).sin() * 0.32;
            let ridge = phase.sin() + 0.28 * (2. * phase + 0.73).sin();
            let shell = (fleck - 0.47).max(0.) * 9.;
            vec3(
                0.98 * ridge + 0.31 * n + shell,
                0.85 - 0.27 * shell + 0.11 * n,
                0.49 + 0.046 * ridge + 0.25 * n + shell,
            )
        }
        LITTER => vec3(0.31 * n, 0.88 + 0.09 * fleck, 0.455 + 0.19 * n),
        STRAW => vec3(0.13 * n, 0.86 + fleck * 0.09, 0.21 + 0.21 * n),
        _ => unreachable!(),
    }
}

fn index(x: i32, y: i32) -> usize {
    let k = y.rem_euclid(SIDE) * SIDE + x.rem_euclid(SIDE);
    usize::try_from(k).unwrap_or_else(|_| unreachable!())
}

// Scatter clipped stone facets, air voids and bowed conifer needles.
// Wrap every stamp, including its tips, before taking central differences.
fn scatter(kind: u32, bed: &mut [Vec3]) {
    let (count, radius) = match kind {
        ASPHALT => (2800, 5),
        CONCRETE => (690, 4),
        LITTER => (580, 12),
        STRAW => (2350, 25),
        _ => return,
    };
    let mut state = 0xa82e_6471_u32 ^ kind;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        state
    };
    for _ in 0..count {
        let [cx, cy, ..] = next().to_be_bytes();
        let mut random = || (next() >> 8) as f32 / 16_777_216.;
        // The stems point along the feed direction. Bowed tips follow
        // the adjacent winding rather than extending into the next one.
        let axis = if kind == STRAW {
            Vec2::from_angle((random() - 0.5) * 0.45)
        } else {
            Vec2::from_angle(TAU * random())
        };
        let size = random();
        let shade = random();
        let center = vec2(random() - 0.5, random() - 0.5);
        let rows = if kind == STRAW { 9 } else { radius };
        for y in -rows..=rows {
            for x in -radius..=radius {
                let p = vec2(x as f32, y as f32) - center;
                let u = p.dot(axis);
                let v = p.perp_dot(axis);
                let (weight, target) = match kind {
                    ASPHALT => {
                        let d = u
                            .abs()
                            .max(1.37 * v.abs())
                            .max(0.77 * (u + v).abs())
                            .max(0.93 * (u - v).abs());
                        let h = 0.32 + 0.54 * size + 0.052 * u;
                        (
                            1.2 + 2.9 * size - d,
                            vec3(h, 0.64 + 0.18 * shade, 0.37 + 0.42 * shade),
                        )
                    }
                    CONCRETE => {
                        let d = (u * u + 1.67 * v * v).sqrt();
                        let pit = 0.28 + size * size * 0.83;
                        (
                            0.83 + 2.1 * size * size - d,
                            vec3(-pit, 0.92, 0.36 - 0.21 * size),
                        )
                    }
                    LITTER => {
                        let t = u / (4.8 + 5.4 * size);
                        // Older needles bow more. Feather the tip over the
                        // last third rather than ending in a blunt capsule.
                        let d = (v + (1.8 * shade - 0.45) * t * t).abs();
                        let taper = (1. - t).min(0.68);
                        let w = (0.63 + 0.59 * taper - d).min(3.2 * (1. - t.abs()));
                        (w, vec3(0.54 + 0.23 * shade, 0.69, 0.53 + 0.41 * shade))
                    }
                    STRAW => {
                        let t = u / (7.5 + 16. * size);
                        let d = (v + (4.7 * shade - 2.4) * t * t).abs();
                        let radius = 0.78 + size * 0.62 - 0.21 * t;
                        let ridge = (1. - d / radius).clamp(0., 1.);
                        let w = (radius + 0.45 - d).min(5. * (1. - t.abs()));
                        let light = 0.308 + 0.397 * shade + 0.157 * ridge;
                        (
                            w,
                            vec3(0.19 * shade + 0.82 * ridge, 0.87 - 0.14 * ridge, light),
                        )
                    }
                    _ => unreachable!(),
                };
                if weight > 0. {
                    let k = index(i32::from(cx) + x, i32::from(cy) + y);
                    if let Some(pixel) = bed.get_mut(k) {
                        *pixel = pixel.lerp(target, weight.min(1.));
                    }
                }
            }
        }
    }
}

pub(super) fn tile(kind: u32) -> impl Iterator<Item = [u8; 4]> {
    let mut data: Vec<_> = (0..RES * RES)
        .map(|i| bed(kind, i % RES, i / RES))
        .collect();
    scatter(kind, &mut data);
    (0..SIDE * SIDE).map(move |i| {
        let x = i % SIDE;
        let y = i / SIDE;
        let at = |u, v| *data.get(index(u, v)).unwrap_or_else(|| unreachable!());
        let p = at(x, y);
        let slope = vec2(
            at(x - 1, y).x - at(x + 1, y).x,
            at(x, y + 1).x - at(x, y - 1).x,
        ) * 0.5;
        let moment = p.y * p.y + 0.42 * slope.length_squared();
        [0.5 + 0.5 * slope.x, 0.5 + 0.5 * slope.y, moment, p.z].map(unorm)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_stems_have_direction_across_the_tile_seam() {
        let tile = tile(STRAW).collect::<Vec<_>>();
        let tone = |x, y| tile.get(index(x, y)).map_or(0, |p| i32::from(p[3]));
        let mut across = 0;
        let mut along = 0;
        let mut seam = 0;
        for y in 0..SIDE {
            for x in 0..SIDE {
                let center = tone(x, y);
                across += (center - tone(x, y + 1)).abs();
                along += (center - tone(x + 1, y)).abs();
            }
            seam += (tone(-1, y) - tone(0, y)).abs();
        }
        assert!(across > along * 2, "{across} across, {along} along");
        assert!(along > 4 * SIDE * SIDE);
        assert!(seam * SIDE < 2 * along);
    }

    #[test]
    fn repeatable_relief_has_no_net_tilt_or_flat_channels() {
        for kind in 0..COUNT {
            let pixels = tile(kind).collect::<Vec<_>>();
            assert_eq!(pixels.len(), (RES * RES) as usize);
            assert!(tile(kind).eq(pixels.iter().copied()));
            let mut sum = [0_u32; 4];
            let mut low = [255; 4];
            let mut high = [0; 4];
            for pixel in pixels {
                for (((s, min), max), c) in sum.iter_mut().zip(&mut low).zip(&mut high).zip(pixel) {
                    *s += u32::from(c);
                    *min = c.min(*min);
                    *max = c.max(*max);
                }
            }
            let [u, v, moment, tone] = sum.map(|s| s as f32 / (RES * RES) as f32);
            assert!((u - 127.5).abs() < 0.6 && (v - 127.5).abs() < 0.6);
            assert!((110.0..225.).contains(&moment));
            assert!((109.0..146.).contains(&tone));
            assert!(high.into_iter().zip(low).all(|(a, b)| a - b > 32));
        }
    }
}
