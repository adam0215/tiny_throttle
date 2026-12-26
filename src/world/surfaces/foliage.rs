//! Draw branching sprays once on the asset thread. RG encodes leaf slope,
//! B is exposure and A is projected coverage. Premultiplication lets the
//! regular mip builder integrate leaves without picking up black borders.
use super::{RES, noise, unorm};
use glam::{Vec2, vec2};

mod blade;

struct Mask {
    gutter: f32,
    pixels: Vec<[u8; 4]>,
}

fn vary(i: u16) -> f32 {
    noise(u32::from(i), 119) * 2.
}

pub(super) fn mask(layer: u32) -> Vec<[u8; 4]> {
    let mut m = Mask {
        gutter: if layer == 0 { 0. } else { 1. },
        pixels: vec![[0; 4]; (RES * RES) as usize],
    };
    match layer {
        0 => m.litter(),
        5 => m.broadleaf(),
        6 => m.spruce(),
        7 => m.grass(0),
        9 => m.tree(false),
        10 => m.tree(true),
        12 => m.grass(7),
        13 => m.herbs(),
        20 => m.oats(),
        21 => m.bracken(),
        22 => m.yarrow(),
        23 => {
            m.shoot(Vec2::ZERO, 14, 22.);
            m.shoot(vec2(128., 0.), 18, 12.5);
            m.shoot(vec2(0., 128.), 42, 6.7);
            m.shoot(vec2(128., 128.), 11, 25.5);
        }
        24 | 25 => blade::bake(&mut m.pixels, layer),
        _ => unreachable!("foliage layer"),
    }
    if matches!(layer, 7 | 12 | 13) {
        // The stems in a tuft do not emerge from the soil on a single
        // straight line. Feather their bases in the premultiplied mask
        // so the last blade still has its own colour at low coverage.
        let rows = m.pixels.as_chunks_mut::<{ RES as usize }>().0;
        for (i, row) in rows.iter_mut().take(93).enumerate() {
            for (j, texel) in row.iter_mut().enumerate() {
                let v = i as f32 * (1. / 72.);
                let u = (j as f32 * 0.091).sin() + 0.48 * (j as f32 * 0.279).cos();
                let t = (v + 0.125 * u).clamp(0., 1.);
                let density = 0.42 + 0.58 * t * t * (3. - 2. * t);
                *texel = texel.map(|v| unorm(f32::from(v) * (density / 255.)));
            }
        }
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
        let broad = leaf && width > 3.7;
        let curl = if broad { 0.37 * side.x * width } else { 0. };
        let margin = width + curl.abs() + 1.;
        let lower = (a.min(b) - margin).max(Vec2::splat(self.gutter)).as_uvec2();
        let upper = (a.max(b) + margin)
            .min(Vec2::splat(256. - self.gutter))
            .as_uvec2();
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
                // A slightly curved midrib and serrated margin. Do this
                // in the bake so even a distant spray is one filtered tap.
                let u = p.dot(side) - curl * (4. * t * (1. - t));
                let radius = if broad {
                    let tooth = (t * 9. - u.abs() * 0.072).fract();
                    radius * (1.02 - 0.147 * (tooth - 0.5).abs())
                } else {
                    radius
                };
                let alpha = (radius + 0.5 - u.abs()).clamp(0., 1.);
                let Some(pixel) = strip.get_mut(x as usize) else {
                    continue;
                };
                if alpha == 0. {
                    continue;
                }
                let edge = (u / radius.max(0.1)).clamp(-1., 1.);
                let rib = if leaf { (1. - u.abs()).max(0.) } else { 0. };
                let mut slope = side * (edge * 0.32 - u.signum() * (0.116 - rib * 0.14));
                let mut lum = light * (0.826 + 0.236 * t + 0.097 * edge + noise(x, y) * 0.09);
                if broad {
                    let lateral = t * 5.5 - u.abs() * 0.174;
                    let vein = (1. - 6.7 * (lateral - lateral.round()).abs()).max(0.);
                    lum *= 1.06 - 0.24 * edge.abs() + 0.144 * vein;
                    slope += side.perp() * ((0.44 - t) * 0.415 + 0.067 * vein);
                }
                lum += 0.175 * rib;
                let value = [0.5 + slope.x, 0.5 + slope.y, lum, 1.];
                for (out, v) in pixel.iter_mut().zip(value) {
                    *out = (v.clamp(0., 1.) * (255. * alpha) + f32::from(*out) * (1. - alpha))
                        .round() as u8;
                }
            }
        }
    }

    // A metre of dry leaves and stems. Wrap the entire stroke, including
    // its contact shadow, before filtering the premultiplied borders.
    fn litter(&mut self) {
        for i in 0..178_u16 {
            let at = vec2(vary(i + 23), vary(i + 91)) * 128. + 128.;
            let wind = Vec2::from_angle(vary(i + 5) * std::f32::consts::PI + 0.38);
            let blade = wind * (19.5 + 8.1 * vary(i + 39));
            let w = 4.2 + 1.86 * vary(i + 32);
            let light = 0.56 + 0.32 * vary(i + 8);
            for u in [-256., 0., 256.] {
                for v in [-256., 0., 256.] {
                    let p = at + vec2(u, v);
                    if (p - 128.).abs().max_element() > 168. {
                        continue;
                    }
                    let tip = p + blade;
                    let shift = vec2(0.7, -1.34);
                    self.stroke(p + shift, tip + shift, w + 0.52, 0.038, true);
                    self.stroke(p - wind * 4., p + blade * 0.19, 0.67, 0.33, false);
                    self.stroke(p, tip, w, light, true);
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
                    7.84 + 3.5 * vary(key),
                    0.613 + 0.255 * vary(key + 2),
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

    // At arm's length each twig has separate, folded blades. Once they
    // shrink to a few pixels, two cuts on that same twig carry the integral
    // of its leaves. Keep the two open ends on the axis so the twig stays
    // visible through the gaps between sprays.
    fn shoot(&mut self, tile: Vec2, count: u16, width: f32) {
        let a = tile + vec2(64., 3.);
        let b = tile + vec2(65.5, 98.);
        self.stroke(a, b, 1.6, 0.396, false);
        for i in 0..count {
            let t = (f32::from(i) + 0.38) / f32::from(count);
            let side = if i % 2 == 0 { 1. } else { -1. };
            let j = count * 7 + i;
            let stem = a.lerp(b, t);
            let dx = (92. + vary(j) * 22.) * (1. - 0.19 * t);
            let dy = 36. + vary(j + 17) * 21. + 13. * t;
            let end = stem + vec2(dx * side, dy) * 0.49;
            let heel = stem.lerp(end, 0.099);
            self.stroke(stem, heel, 0.85, 0.403, false);
            self.stroke(
                heel,
                end,
                width * 0.5 * (0.984 + vary(j + 31) * 0.184),
                0.692 + vary(j + 37) * 0.152,
                true,
            );
        }
        self.stroke(
            b - vec2(0., 9.),
            tile + vec2(59., 124.),
            width * 0.606,
            0.801,
            true,
        );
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

    fn grass(&mut self, heads: u16) {
        for i in 0..heads {
            let x = 128. + vary(i + 56) * 92.;
            let root = vec2(x, -7.);
            let tip = vec2(x + vary(i + 33) * 31., 215. + vary(i + 12) * 27.);
            let stem = (tip - root).normalize();
            self.stroke(root, tip, 1.65, 0.634, false);
            for j in 0..11u16 {
                let t = f32::from(j) / 11.;
                let base = tip - stem * (t * 35. + 2.64);
                let wing = if j % 2 == 0 { -1. } else { 1. };
                let grain =
                    base + stem * (8.57 + 3.173 * t) + stem.perp() * wing * (1.29 + t * 5.37);
                self.stroke(base, grain, 1.23, 0.715 + 0.138 * vary(j + i), true);
            }
        }
        let count = if heads == 0 { 77 } else { 51 };
        for i in 0..count {
            let x = vary(i + heads * 13);
            let start = vec2(128. + x * 94., -19.);
            let arch = 0.5 + 0.5 * vary(i + 81);
            let bend = vec2(
                44. * vary(i + 11) + 41. * x,
                -43. * x.abs() - 69. * arch * arch,
            );
            let delta = vec2(35. * vary(i + 24), 203. + 61. * vary(i + 31));
            let w = 1.74 + 1.05 * vary(i + 4);
            let shade = 0.682 + 0.259 * vary(i + 2);
            let point = |t: f32| start + delta * t + bend * t * t;
            for k in 0..5u16 {
                let f = f32::from(k) * 0.2;
                self.stroke(
                    point(f),
                    point(f + 0.209),
                    w * (1. - f * 0.973),
                    shade * (0.73 + f * 0.42),
                    false,
                );
            }
        }
    }

    // Thin nodding panicles above the broader, curling flag leaves.
    fn oats(&mut self) {
        for i in 0..21_u16 {
            let x = 22. + 10.5 * f32::from(i) + vary(i) * 4.8;
            let root = vec2(x, -4.);
            let neck = root + vec2(20. * vary(i + 72), 172. + 30. * vary(i + 108));
            let lean = vary(i + 53);
            let tip = neck + vec2(14. * lean, 47. + 7. * vary(i + 179));
            let shade = 0.62 + 0.146 * vary(i + 22);
            let bend = root.lerp(neck, 0.562) - vec2(6.7 * lean, 0.);
            self.stroke(root, bend, 1.31, shade * 0.74, false);
            self.stroke(bend, neck, 1.12, shade, false);
            self.stroke(neck, tip, 0.95, shade + 0.147, false);
            for k in 0..3_u16 {
                let at = if k < 2 {
                    root.lerp(bend, 0.287 + f32::from(k) * 0.458)
                } else {
                    bend.lerp(neck, 0.31)
                };
                let extent = if (k + i) % 2 == 0 { -1. } else { 1. };
                let high = 25. + 12. * vary(i * 3 + k + 384);
                let crest = at + vec2(extent * 9.3, high);
                let end = at + vec2(extent * (31. + 13. * lean), high + 6.7 * vary(i + k));
                self.stroke(at, crest, 2.34, shade * 0.762, false);
                self.stroke(crest, end, 2.13, shade, true);
            }
            // Stagger the pairs so the panicle narrows and droops. Keep
            // several openings where a view from below can see through.
            for j in 0..8_u16 {
                let seed = i * 8 + j;
                let t = (f32::from(j) + 0.38 + 0.35 * vary(seed + 274)) / 8.;
                let a = neck.lerp(tip, t);
                let side = if j % 2 == 0 { 1. } else { -1. };
                let arm = (12. - t * 8.) * (1. + 0.38 * vary(seed + 37));
                let b = a + vec2(side * arm + 1.8 * lean, 6.9 + 3.6 * vary(seed + 164));
                let husk = b + vec2(side * (4.2 + 2.3 * lean), -9.8 + vary(seed) * 3.9);
                self.stroke(a, b, 0.82, 0.79, false);
                self.stroke(b, husk, 1.65, 0.834 + 0.13 * vary(seed + 31), true);
            }
        }
    }

    fn bracken(&mut self) {
        for i in 0..7_u16 {
            let spread = f32::from(i) / 3. - 1.;
            let root = vec2(128. + 34. * spread, -13.);
            let slope = vec2(12. * vary(i + 73), 247. + 14. * vary(i + 33));
            let bend = vec2(74. * spread, -103. * spread.abs());
            let point = |t: f32| root + t * (slope + t * bend);
            for j in 0..18_u16 {
                let t = f32::from(j) / 18.;
                let a = point(t);
                let b = point(t + 0.058);
                let u = (b - a).normalize();
                self.stroke(a, b, 2.37 - 1.61 * t, 0.68, false);
                if j < 3 {
                    continue;
                }
                for side in [-1., 1.] {
                    let start = a.lerp(b, 0.3 + side * 0.17);
                    let length = 37. * (1. - t * t) + 2.5 * vary(i + j);
                    let end = start + length * (side * u.perp() + u * (0.353 + t * 0.46));
                    self.stroke(
                        start,
                        end,
                        3.97 - 1.72 * t,
                        0.48 + 0.26 * t + side * 0.063,
                        true,
                    );
                }
            }
        }
    }

    // Compound umbels sit on the shoulders of the grass. Reserve the top
    // quarter of B for petals so their colour survives mip filtering
    // without a second texture or another draw over the meadow.
    fn yarrow(&mut self) {
        for i in 0..7_u16 {
            let x = 33. + 31. * f32::from(i);
            let root = vec2(x + vary(i + 53) * 11., -7.);
            let stem = vec2(x + vary(i + 17) * 13., 169. + vary(i + 47) * 33.);
            let elbow = root.lerp(stem, 0.56) + vec2(5. * vary(i + 72), 0.);
            self.stroke(root, elbow, 1.91, 0.323, false);
            self.stroke(elbow, stem, 1.28, 0.438, false);
            for j in 0..9_u16 {
                let t = f32::from(j) / 9.;
                let base = root.lerp(elbow, 0.173 + 0.84 * t);
                let side = if (i + j) % 2 == 0 { -1. } else { 1. };
                let leaf = vec2(side * (23. + 11. * vary(i * 9 + j)), 21. + t * 9.);
                self.stroke(base, base + leaf, 3.43, 0.387 + 0.064 * vary(j + 72), true);
            }
            for j in 0..5_u16 {
                let reach = f32::from(j) - 2.;
                let top = stem + vec2(reach * 8., 33. - 2. * reach * reach + vary(i * 5 + j) * 4.);
                let bend = stem.lerp(top, 0.61) + vec2(1.71 * reach, -6.);
                self.stroke(stem, bend, 0.96, 0.43, false);
                self.stroke(bend, top, 0.71, 0.51, false);
                for k in 0..7_u16 {
                    let seed = i * 35 + j * 7 + k;
                    let petal = Vec2::from_angle(f32::from(k) * 2.399 + 0.137 * vary(seed));
                    let centre = top + petal * (1.76 + 2.28 * vary(seed + 13));
                    self.stroke(
                        centre,
                        centre + petal * 4.93,
                        1.86,
                        0.89 + 0.094 * vary(seed + 3),
                        true,
                    );
                }
            }
        }
    }

    fn herbs(&mut self) {
        for i in 0..16u16 {
            let x = vary(i + 83);
            let root = vec2(128. + x * 51., -7.);
            let tip = vec2(128. + x * 106., 156. + 54. * vary(i + 13));
            self.stroke(root, tip, 2.43, 0.523, false);
            let up = (tip - root).normalize();
            for j in 0..7u16 {
                let t = f32::from(j) / 7.;
                let sign = if j % 2 == 0 { -1. } else { 1. };
                let node = root.lerp(tip, t);
                let reach = up * (23. + 14. * vary(i * 7 + j)) + up.perp() * sign * (34. - t * 14.);
                self.stroke(
                    node,
                    node + reach,
                    5.91 + 2.35 * vary(i + j + 22),
                    0.51 + t * 0.36,
                    true,
                );
            }
            self.stroke(tip - up * 15., tip + up * 23., 6.79, 0.841, true);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn silhouettes_retain_gaps_and_premultiplied_edges() {
        for layer in [0, 5, 6, 7, 9, 10, 12, 13, 20, 21, 22] {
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

    #[test]
    fn flower_heads_stay_above_the_green_stems() {
        let plant = super::mask(22);
        let heads = |row: &[[u8; 4]]| {
            row.iter()
                .filter(|[_, _, b, a]| *a > 180 && u16::from(*b) * 4 > u16::from(*a) * 3)
                .count()
        };
        let (leaves, flowers) = plant.split_at(256 * 123);
        assert_eq!(heads(leaves), 0);
        assert!(heads(flowers) > 400);
    }
}
