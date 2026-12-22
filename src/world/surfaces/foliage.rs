//! Draw branching sprays once on the asset thread. RG encodes leaf slope,
//! B is exposure and A is projected coverage. Premultiplication lets the
//! regular mip builder integrate leaves without picking up black borders.
use super::{RES, noise};
use glam::{Vec2, vec2};

struct Mask {
    pixels: Vec<[u8; 4]>,
}

fn vary(i: u16) -> f32 {
    noise(u32::from(i), 119) * 2.
}

pub(super) fn mask(layer: u32) -> Vec<[u8; 4]> {
    let mut m = Mask {
        pixels: vec![[0; 4]; (RES * RES) as usize],
    };
    match layer {
        5 => m.broadleaf(),
        6 => m.spruce(),
        7 => m.grass(),
        9 => m.tree(false),
        10 => m.tree(true),
        _ => unreachable!("foliage layer"),
    }
    m.pixels
}

impl Mask {
    // All coordinates are in texels. The signed distance across a leaf
    // controls both the fold at its midvein and the arc towards the margins.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped texel bounds and saturated premultiplied RGBA8"
    )]
    fn stroke(&mut self, a: Vec2, b: Vec2, width: f32, light: f32, leaf: bool) {
        let span = b - a;
        let along = span / span.length_squared().max(0.001);
        let side = span.normalize_or_zero().perp();
        let lower = (a.min(b) - width - 1.).max(Vec2::splat(1.)).as_uvec2();
        let upper = (a.max(b) + width + 1.).min(Vec2::splat(255.)).as_uvec2();
        let rows = self.pixels.as_chunks_mut::<{ RES as usize }>().0;
        for y in lower.y..upper.y {
            let Some(strip) = rows.get_mut(y as usize) else {
                continue;
            };
            for x in lower.x..upper.x {
                let p = vec2(x as f32 + 0.5, y as f32 + 0.5) - a;
                let t = p.dot(along);
                if !(0.0..1.0).contains(&t) {
                    continue;
                }
                let radius = if leaf {
                    width * t * (1. - t) * (4.72 - 1.51 * t)
                } else {
                    width * (1. - t * 0.49)
                };
                let u = p.dot(side);
                let alpha = (radius + 0.5 - u.abs()).clamp(0., 1.);
                let Some(pixel) = strip.get_mut(x as usize) else {
                    continue;
                };
                if alpha == 0. {
                    continue;
                }
                let edge = (u / radius.max(0.1)).clamp(-1., 1.);
                let slope = side * (edge * 0.32 - u.signum() * 0.116);
                let vein = if leaf && u.abs() < 0.56 { 0.136 } else { 0. };
                let lum = light * (0.826 + 0.236 * t + 0.097 * edge + noise(x, y) * 0.09) + vein;
                let value = [0.5 + slope.x, 0.5 + slope.y, lum, 1.];
                for (out, v) in pixel.iter_mut().zip(value) {
                    *out = (v.clamp(0., 1.) * (255. * alpha) + f32::from(*out) * (1. - alpha))
                        .round() as u8;
                }
            }
        }
    }

    fn broadleaf(&mut self) {
        let root = vec2(128., 3.);
        let tip = vec2(124., 233.);
        self.stroke(root, tip, 2.8, 0.38, false);
        for i in 0..16u16 {
            let sign = if i % 2 == 0 { 1. } else { -1. };
            let t = 0.044 + 0.047 * f32::from(i);
            let start = root.lerp(tip, t);
            let y = start.y + 43. + vary(i) * 13.;
            let end = vec2(128. + sign * (109. - (128. - y).abs()) * 0.89, y);
            self.stroke(start, end, 1.66, 0.443, false);
            let unit = (end - start).normalize();
            for j in 0..7u16 {
                let key = i * 7 + j;
                let origin = start.lerp(end, f32::from(j) / 6.);
                let turn = match j {
                    6 => 0.,
                    0 | 2 | 4 => -0.977,
                    _ => 0.924,
                };
                let heading = unit.rotate(Vec2::from_angle(turn + vary(key + 5) * 0.409));
                let blade = origin + heading * (26. + 8. * vary(key + 14));
                self.stroke(
                    origin,
                    blade,
                    8.9 + 3.9 * vary(key),
                    0.65 + 0.22 * vary(key + 2),
                    true,
                );
            }
        }
        self.stroke(tip - Vec2::Y * 31., tip + Vec2::Y * 17., 11.6, 0.812, true);
    }

    fn spruce(&mut self) {
        for i in 0..13u16 {
            let x = f32::from(i) / 6. - 1.;
            let start = vec2(128. + x * 35., -20.);
            let end = vec2(126. + x * 125., 221. + 21. * vary(i));
            self.stroke(start, end, 4.1, 0.36, false);
            for j in 0..42u16 {
                let key = i * 42 + j;
                let sign = if j % 2 == 0 { 1. } else { -1. };
                let origin = start.lerp(end, f32::from(j) / 42.);
                let tip = origin
                    + vec2(
                        12. * sign + x * 7. + vary(key) * 5.,
                        19. + vary(key + 4) * 8.,
                    );
                self.stroke(
                    origin,
                    tip,
                    4.1 + 1.82 * vary(key),
                    0.62 + 0.214 * vary(key + 5),
                    true,
                );
            }
        }
    }

    // Two world-space cuts through a whole tree are enough to break up
    // a distant skyline. Branch tips merge into the filtered mip chain.
    fn tree(&mut self, birch: bool) {
        let root = vec2(128., 1.);
        let top = vec2(126., if birch { 226. } else { 249. });
        self.stroke(root, top, 4.1, 0.32, false);
        for i in 0..72u16 {
            let sign = if i % 2 == 0 { 1. } else { -1. };
            let t = 0.112 + f32::from(i) * 0.01235;
            let stem = root.lerp(top, t);
            let arm = if birch {
                let width = (1. - ((t - 0.488) * 1.84).powi(2)).max(0.).sqrt();
                vec2(
                    (88. + vary(i) * 18.) * width,
                    54. - t * 43. + vary(i + 6) * 22.,
                )
            } else {
                vec2(
                    (1. - t).powf(0.66) * (99. + 18. * vary(i)),
                    33. * t - 17. + vary(i + 93) * 10.,
                )
            };
            let end = stem + arm * vec2(sign, 1.);
            self.stroke(stem, end, 1.9, 0.42, false);
            for j in 0..21u16 {
                let key = i * 21 + j;
                let origin = stem.lerp(end, (f32::from(j) + 0.4) / 21.);
                let offset = vec2(12. * vary(key), 14. * vary(key + 6));
                let tip = origin
                    + offset
                    + if birch {
                        vec2(4. * sign, 8.)
                    } else {
                        vec2((1. - t) * 11. * sign, t * 9.)
                    };
                let light = 0.47 + 0.20 * t + 0.20 * vary(key + 13);
                self.stroke(origin, tip, if birch { 6.1 } else { 4.7 }, light, true);
            }
        }
    }

    fn grass(&mut self) {
        // The stems behind the fan only show their seed heads above the
        // leaves. Stagger the pairs so a close pass resolves each spikelet.
        for i in 0..6u16 {
            let x = 128. + vary(i + 56) * 102.;
            let root = vec2(x, -7.);
            let tip = vec2(x + vary(i + 33) * 36., 214. + vary(i + 12) * 33.);
            let stem = (tip - root).normalize();
            self.stroke(root, tip, 2.37, 0.694, false);
            for j in 0..12u16 {
                let base = tip - stem * (f32::from(j) * 2.519 + 5.61);
                let wing = if j % 2 == 0 { -1. } else { 1. };
                let grain = base + stem * 8.86 + stem.perp() * wing * 3.987;
                self.stroke(base, grain, 1.857, 0.889 + 0.103 * vary(j), true);
            }
        }
        for i in 0..45u16 {
            let x = vary(i);
            let start = vec2(128. + x * 93., -23.);
            let bend = vec2(24. * vary(i + 11) + 22. * x, 0.);
            let delta = vec2(22. * vary(i + 83), 180. + 73. * vary(i + 31));
            let w = 3.11 + 1.47 * vary(i + 4);
            let shade = 0.723 + 0.19 * vary(i + 2);
            let point = |t: f32| start + delta * t + bend * t * t;
            for k in 0..5u16 {
                let f = f32::from(k) * 0.2;
                self.stroke(
                    point(f),
                    point(f + 0.202),
                    w * (1. - f * 0.94),
                    shade * (0.73 + f * 0.42),
                    false,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn silhouettes_retain_gaps_and_premultiplied_edges() {
        for layer in [5, 6, 7, 9, 10] {
            let mask = super::mask(layer);
            let mut covered = 0.;
            for [r, g, b, a] in mask {
                assert!(r.max(g).max(b) <= a);
                covered += f32::from(a) / (255. * 256. * 256.);
            }
            assert!(
                (0.08..0.88).contains(&covered),
                "layer {layer}, coverage {covered}"
            );
        }
    }
}
