//! From the air, mowing direction and the outer turn tell the size of a
//! holding. From the ground, regrowth, exposed earth and the height of the
//! uncut margin come from the same sample as the field colour.
use super::*;
use glam::{Vec4, vec4};

#[derive(Clone, Copy)]
enum Crop {
    Hay,
    Clover,
    Oats,
    Fallow,
}

const WINDROW: f32 = 9.76;

struct Parcel {
    crop: Crop,
    // Signed metres inward from the nearest boundary.
    margin: f32,
    // Cross-track coordinate of the straight passes.
    across: f32,
}

fn span(x: f32, a: f32, b: f32) -> f32 {
    (x - a).min(b - x)
}

// The small home fields follow the stonework and fences. Beyond them the
// irregular boundaries follow the shoulders of the ridge and mill valley.
fn holding(p: Vec2, river: f32) -> Option<Parcel> {
    use Crop::{Clover, Fallow, Hay, Oats};
    let Vec2 { x, y } = p;
    let parcel = |crop, side: f32, end, across| {
        Some(Parcel {
            crop,
            margin: side.min(end),
            across,
        })
    };
    if x > -148. && x < 42. && y > -82. && y < -4. {
        if y < -39. {
            let wall = -43.15 + 0.065 * x + 0.61 * (x * 0.217).sin();
            let along = span(x + 0.19 * (y + 60.), -60., 35.);
            let low = -72. + (x * 0.091).sin() * 2.45;
            let v = y - wall;
            return parcel(
                Hay,
                span(y, low, wall - 1.07),
                along,
                v + 0.41 * (x * 0.126).sin(),
            );
        }
        let edge = -32. + 0.069 * (x + 115.) + 0.72 * (x * 0.167).sin();
        return parcel(
            Hay,
            span(y, edge + 0.32, -4.6),
            span(x - 0.13 * y, -137., -48.),
            y - edge,
        );
    }
    if x > -146. && x < -55. && (3.4..34.).contains(&y) {
        let v = y + 0.08 * x + 0.9 * (0.109 * x).sin();
        return parcel(
            Clover,
            span(y, 4.1, 23. + 0.046 * x),
            span(x, -129., -59.),
            v,
        );
    }
    if (-148.0..17.0).contains(&x) && y > -316. && y < 104. {
        return None;
    }
    // A compact hay field above the mill. Leave the old oak and packing gate
    // on a narrow lip of coarse grass between this cut and the next.
    if (17.0..76.).contains(&x) && (32.0..144.).contains(&y) {
        let u = x - 0.091 * y + 2.9 * (0.054 * y).sin();
        let top = 121. + x * 0.14 + 2.2 * (0.143 * x).cos();
        return parcel(Hay, span(u, 14., 54.), span(y, 37.6, top), u);
    }
    let east = x - river;
    if east.abs() < 12. {
        return None;
    }
    // Narrow floodplain strips. The lower headland bows out around inlets.
    if x > 40. && east < 0. && y > -113. && y < 43. {
        let u = x + (y * 0.074).sin() * 1.62;
        let edge = 50.8 - 0.058 * y + (y * 0.166).sin();
        let low = if y < 0. { -91. } else { 6. };
        let high = if y < 0. { -5. } else { 32. + 0.11 * x };
        return parcel(
            if y < 0. { Clover } else { Oats },
            span(x, edge + 1.5, river - 14.8),
            span(y, low, high),
            u,
        );
    }

    let u = x + (y * 0.029).sin() * 8.86 + 3.12 * (y * 0.067 + 1.95).sin();
    let v = y + 6.7 * (x * 0.037).cos() + 2.9 * (x * 0.083 + 0.014 * y).cos();
    // Three of the outer holdings run all the way up to the wind farm.
    // Ploughing crosses the contour on the dry side and skirts the wet hollow.
    let south = v - 0.127 * x;
    if south < -270. && y < -263. {
        let w = u + 0.162 * y;
        if w < -198. {
            return parcel(
                Clover,
                span(w, -451., -204.),
                span(south, -424., -287.),
                x + 0.367 * y,
            );
        }
        if w < 62. {
            return parcel(
                Oats,
                span(w, -195., 59.),
                span(south, -409., -306.),
                y - 0.134 * x + 398.,
            );
        }
        return parcel(
            Fallow,
            span(w, 67., 365.),
            span(south, -462., -294.),
            0.721 * x - 0.674 * y,
        );
    }
    if v > 261. {
        let shoulder = u + 0.284 * y;
        return if shoulder > 82. {
            parcel(
                Hay,
                span(shoulder, 85., 398.),
                span(v, 269., 412.),
                x + 0.248 * y,
            )
        } else {
            parcel(
                Oats,
                span(shoulder, -280., 78.),
                span(v, 264., 382.),
                y - 0.293 * x - 271.,
            )
        };
    }
    if east > 0. {
        let edge = (river + 14.).max(127.9 - 0.077 * y);
        let ridge = u - 0.123 * y;
        let split = v - 0.087 * (x - 130.);
        if ridge < 258. {
            let side = (x - edge).min(253. - ridge);
            if split < -7. {
                return parcel(
                    Hay,
                    side,
                    span(split, -212., -9.),
                    x - 0.135 * y + 0.29 * (u - x),
                );
            }
            if split < 119. {
                return parcel(
                    Oats,
                    side,
                    span(split, -3., 116.),
                    y + 0.197 * x + 0.4 * (v - y),
                );
            }
            return parcel(Clover, side, span(split, 120., 244.), 0.82 * x - 0.573 * y);
        }
        let cut = v + 0.29 * x;
        let side = span(ridge, 260., 377.);
        return if cut < 58. {
            parcel(Fallow, side, span(cut, -169., 55.), y + 0.29 * x)
        } else {
            parcel(Hay, side, span(cut, 61., 311.), x - 0.11 * y)
        };
    }

    if x < -153. {
        let west = u + 0.148 * y;
        let divide = v - 0.17 * x;
        if divide < -70. {
            return parcel(
                Oats,
                span(west, -399., -242.),
                span(divide, -295., -76.),
                x + 0.154 * y + 362.,
            );
        }
        if divide < 117. {
            let lane = span(west, -349., -202.);
            if lane > -5. {
                return parcel(
                    Hay,
                    lane,
                    span(divide, -68., 113.),
                    y - 0.17 * x + 0.31 * (v - y),
                );
            }
            let side = span(u, -198., -158.).min(-155. - x);
            return parcel(Clover, side, span(v, -68., 111.), x + 0.12 * y);
        }
        return parcel(
            Fallow,
            span(west, -308., -145.),
            span(divide, 121., 252.),
            0.557 * x + 0.831 * y,
        );
    }
    if y > 101. {
        let split = u - 0.17 * (y - 100.);
        if split < 9. {
            return parcel(
                Oats,
                span(split, -145., 6.),
                span(v, 111., 221.),
                y + 0.046 * x - 104.,
            );
        }
        return parcel(
            Clover,
            span(split, 12., 47.),
            span(v, 142., 267.),
            x - 0.15 * y,
        );
    }
    None
}

const RUT: f32 = 0.683;

impl Crop {
    const fn pitch(self) -> f32 {
        match self {
            Self::Hay => WINDROW,
            Self::Clover => 12.23,
            Self::Oats => 15.86,
            Self::Fallow => 11.46,
        }
    }
}

// One phase for the broad colour of the windrow and its narrow wheel
// impressions. Two passes turn across the swath at the edge of a field.
fn tramline(crop: Crop, margin: f32, across: f32, variation: f32) -> (f32, f32) {
    let distance = (across + 0.347 * variation) / crop.pitch();
    let pass = ((distance - distance.round()) * 2.).abs();
    let turn = smooth((6.83 - margin) / 2.71);
    let edge = (margin - 3.61).abs() * 0.334;
    (mix(pass, edge.min(1.), turn), turn)
}

pub(super) fn tyres(p: Vec2, river: f32) -> Option<(f32, f32)> {
    let Parcel {
        crop,
        margin,
        across,
    } = holding(p, river)?;
    if margin <= 1. {
        return None;
    }
    let (line, turn) = tramline(crop, margin, across, swath(p).1);
    let metres = mix(crop.pitch() * 0.5, 1. / 0.334, turn);
    Some((
        (line - RUT).abs() * metres,
        0.63 * smooth((margin - 1.) / 4.),
    ))
}

pub(super) fn surface(p: Vec2, river: f32, grass: Vec4, variation: f32, tuft: f32) -> Vec4 {
    let Some(Parcel {
        crop,
        margin,
        across,
    }) = holding(p, river)
    else {
        return grass;
    };
    if margin <= -3.4 {
        return grass;
    }
    // The undisturbed strip alongside a wall is darker than the grazed turf.
    let rough = grass.lerp(
        vec4(0.309, 0.378, 0.142, 1.),
        smooth((margin + 3.4) * 0.39) * 0.79,
    );
    let penetration = smooth((margin + 0.67 + 0.472 * tuft) * 0.64);
    if penetration == 0. {
        return rough;
    }
    let colour = match crop {
        Crop::Hay => vec4(0.716, 0.589, 0.324, 0.44),
        Crop::Clover => vec4(0.327, 0.461, 0.164, 0.728),
        Crop::Oats => vec4(0.795, 0.628, 0.252, 0.96),
        Crop::Fallow => vec4(0.473, 0.339, 0.225, 0.173),
    };
    let (line, turn) = tramline(crop, margin, across, variation);
    let windrow = 1. - smooth(line * 2.64);
    let rut = 1. - smooth((line - RUT).abs() * 3.27);
    let light = 0.078 * windrow - 0.065 * rut + 0.068 * variation + 0.011 * tuft;
    let finish = colour
        + vec4(
            light,
            light * 0.88,
            light * 0.327,
            0.13 * windrow - 0.227 * rut,
        );
    let cut = match crop {
        Crop::Oats => {
            // The combine stopped part way across. Crop stands in the last
            // rows and runs out several metres before the headland.
            let stubble = vec4(0.641, 0.5, 0.297, 0.382);
            let standing = smooth((across - 29. + 0.764 * tuft) * 0.19) * (1. - turn);
            finish.lerp(stubble + Vec4::splat(light), 1. - standing)
        }
        Crop::Clover => {
            // Stagger the second cut. The broad lighter swath is regrowth.
            let clipped = smooth((0.51 + 0.221 * variation - line) * 2.5);
            finish + vec4(0.103, 0.04, 0.016, -0.317) * clipped
        }
        Crop::Hay | Crop::Fallow => finish,
    };
    rough.lerp(cut, penetration)
}

// Snap the baler's discharge point to a cut swath. A bale rests across
// the direction of travel. Both ends of the cylinder follow the slope.
pub(super) fn discharge(p: Vec2, seed: &mut Seed) -> Option<(Vec3, Quat)> {
    let windrow = |at: Vec2| match holding(at, stream(at.y))? {
        Parcel {
            crop: Crop::Hay,
            margin,
            across,
        } if margin > 2.2 => Some(across),
        _ => None,
    };
    let v = windrow(p)?;
    let normal = vec2(windrow(p + Vec2::X)? - v, windrow(p + Vec2::Y)? - v).try_normalize()?;
    let drift = seed.range(-0.49, 0.48);
    let at = p + normal * ((v / WINDROW).round() * WINDROW - v + drift);
    windrow(at)?;
    if dirt(at) >= 0.22 || woodland::edge(at) > -5. {
        return None;
    }
    let foot = earth(at.x, at.y);
    let axis = Vec2::from_angle(seed.range(-0.23, 0.31)).rotate(normal) * 0.641;
    let end = |at: Vec2| earth(at.x, at.y);
    let shaft = (end(at + axis) - end(at - axis)).normalize();
    Some((foot, Quat::from_rotation_arc(Vec3::Z, shaft)))
}

// The tall, uncut strip follows the broken line of each stone wall.
// Hawthorn colonies spread from the old corners, with bare gaps where
// grazing animals reach through. Each plant samples its own ground.
pub(super) fn thicket(s: &mut Scene, a: Vec2, b: Vec2) {
    let mut seed = Seed(a.x.to_bits() ^ b.y.to_bits().rotate_left(11));
    let tangent = (b - a).normalize();
    let side = tangent.perp();
    let mut d = 0.59;
    let phase = seed.range(0., TAU);
    let bank = if phase < 2.7 { -1. } else { 1. };
    while d < a.distance(b) - 0.7 {
        let age = (phase + d * 0.371).sin() + 0.57 * (phase + d * 0.693).cos();
        let verge = meadow::boundary(a, b, d).truncate();
        let p = verge + side * bank * seed.range(0.39, 0.83);
        d += seed.range(0.397, 1.107);
        if dirt(p) > 0.29 {
            continue;
        }
        let foot = earth(p.x, p.y);
        let width = seed.range(0.42, 0.872);
        let h = seed.range(0.37, 0.632) + 0.104 * age;
        let straw = tint([0.603, 0.539, 0.223, 27.], seed.range(0.817, 1.112));
        let lean = Quat::from_rotation_arc(Vec3::Z, (side * bank * 0.236).extend(1.).normalize());
        // Sink the edges of the crossed cards into the bank too.
        let z = [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y]
            .into_iter()
            .map(|dir| p + dir * (width * 0.38))
            .fold(foot.z, |lo, q| lo.min(earth(q.x, q.y).z));
        s.batch.tuft(
            foot.with_z(z) + lean * Vec3::Z * h * 0.5,
            vec3(width, width, h),
            lean,
            straw,
        );
        if age < 0.536 {
            continue;
        }
        let hue = if age > 0.957 {
            [0.483, 0.422, 0.127, 22.]
        } else {
            [0.298, 0.386, 0.138, 22.]
        };
        let height = (0.257 + 0.81 * age) * seed.range(0.831, 1.045);
        let salt = seed.range(0.748, 1.183);
        s.batch.crown(
            foot + Vec3::Z * (height * 0.211),
            vec3(1.38, 1.67, 1.) * height,
            tint(hue, salt),
        );
        if age > 0.97 {
            let at = p + side * seed.range(-0.257, 0.428) + tangent * seed.range(-0.42, 0.238);
            let root = earth(at.x, at.y);
            let limb = root + (side * bank * 0.284).extend(height * seed.range(0.517, 0.807));
            rod(s, root - Vec3::Z * 0.047, limb, 0.039, BARK);
            s.batch.crown(
                limb,
                vec3(0.987, 0.811, 0.757) * height,
                tint(hue, salt * 1.093),
            );
        }
    }
}

// The combine leaves a fringe of tall oats at the near end of the field.
// Work across narrow strips so nearby blades share a culling bound.
pub(super) fn standing(s: &mut Scene) {
    let mut seed = Seed(0x513a1);
    for (x, y, nx, ny) in [
        (51., 6., 38_i16, 34_i16),
        (128., 2., 47, 46),
        (-61., 136., 58, 31),
        (-118., 132., 47, 38),
    ] {
        for row in 0..ny {
            for col in 0..nx {
                let p = vec2(
                    x + f32::from(col) * 0.886 + seed.range(-0.233, 0.217),
                    y + f32::from(row) * 0.731 + seed.range(-0.279, 0.314),
                );
                let Some(Parcel {
                    crop: Crop::Oats,
                    margin,
                    across,
                }) = holding(p, stream(p.y))
                else {
                    continue;
                };
                if margin < 5.3 || across < 29. || woodland::edge(p) > -4. || dirt(p) > 0.228 {
                    continue;
                }
                let pass = across / Crop::Oats.pitch();
                let tyre = (pass - pass.round()).abs();
                if (tyre - 0.34).abs() < 0.038 {
                    continue;
                }
                let edge = smooth((margin - 5.2) * 0.587);
                let patch = (p.x * 0.282 + p.y * 0.156).cos();
                let h = seed.range(0.82, 1.0) * edge + 0.147 * patch + 0.204;
                if h < 0.284 {
                    continue;
                }
                let root = earth(p.x, p.y);
                // Sink the whole base of the wind-blown card on a slope.
                let low = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
                    .into_iter()
                    .map(|dir| p + dir * 0.45)
                    .fold(root.z, |z, q| z.min(earth(q.x, q.y).z));
                let root = root.with_z(low - 0.042);
                let lean = Quat::from_rotation_y(0.194 + 0.151 * patch);
                let warm = tint([0.793, 0.645, 0.21, 27.], seed.range(0.814, 1.053));
                s.batch.tuft(
                    root + lean * Vec3::Z * (h * 0.5),
                    vec3(1.122, 1.064, h),
                    lean,
                    warm,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baler_runs_along_the_slope_and_stays_out_of_the_drive() {
        let mut scene = Scene::default();
        meadow::build(&mut scene);
        let mut count = 0;
        for part in scene
            .batch
            .surfaces()
            .filter(|s| s.paint == STRAW && s.size.x == 1.45)
        {
            let p = part.center.truncate();
            let axis = part.rotation * Vec3::Z * part.size.z * 0.5;
            assert!(dirt(p) < 0.22, "bale in lane at {p:?}");
            for end in [part.center - axis, part.center + axis] {
                let gap = end.z - earth(end.x, end.y).z - part.size.x * 0.5;
                assert!(gap < 0.031, "bale off turf by {gap} at {end:?}");
            }
            count += 1;
        }
        assert!(count > 37);
    }

    #[test]
    fn headland_turns_across_the_swaths_and_the_cart_track_remains_clear() {
        let sample = |x, y| surface(vec2(x, y), stream(y), vec4(0.43, 0.51, 0.24, 0.928), 0., 0.);
        let head = sample(-3., -48.);
        let stubble = sample(-3., -58.);
        let edge = sample(-3., -44.);
        assert!(head.x > 0.6 && stubble.x > 0.6);
        assert!(edge.x < 0.47 && edge.w > 0.72);
        assert!((head.w - stubble.w).abs() > 0.065);
        assert!(biome(-31. + 4.9_f32 * (-58.0_f32 * 0.069).sin() + 0.934, -58.)[3] < 0.1);
    }

    #[test]
    fn margin_plants_are_rooted_and_do_not_add_hidden_colliders() {
        let mut scene = Scene::default();
        thicket(&mut scene, vec2(-53., -46.6), vec2(12., -42.37));
        assert!(scene.obstacles.is_empty() && scene.fixtures.is_empty());
        let mut grass = 0;
        let mut shrubs = 0;
        for plant in scene.batch.surfaces() {
            if plant.is_tuft() {
                let root = plant.center - plant.rotation * Vec3::Z * plant.size.z * 0.5;
                let depth = earth(root.x, root.y).z - root.z;
                assert!((-0.0001..0.28).contains(&depth), "{root:?} buried {depth}");
                grass += 1;
            } else if plant.paint[3] == 22. {
                let p = plant.center;
                let soil = earth(p.x, p.y).z;
                let supported = scene.batch.surfaces().filter(|s| s.paint == BARK).any(|s| {
                    let shaft = s.rotation * Vec3::Z * s.size.z * 0.5;
                    let base = s.center - shaft;
                    (s.center + shaft).distance_squared(p) < 0.00001
                        && base.z <= earth(base.x, base.y).z
                });
                assert!(
                    p.z - plant.size.z * 0.371 < soil || supported,
                    "floating at {p:?}"
                );
                shrubs += 1;
            }
        }
        assert!(grass > 38 && shrubs > 5);
    }
}
