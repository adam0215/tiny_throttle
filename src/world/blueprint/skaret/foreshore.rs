use super::super::{Place, shore};
use super::*;
use crate::world::foliage::Habit;

mod headlands;
mod paths;

pub(super) fn elevation(x: f32, y: f32) -> f32 {
    contour(x, y).0
}

/// Local outcrops rise through a submerged shelf. A glacial cleft between
/// two ridges on the east side stays deep enough to thread at sea level.
fn contour(x: f32, y: f32) -> (f32, f32) {
    let fault = 1.2 * (x * 0.056 + y * 0.091).sin()
        + 0.74 * (x * 0.16 - y * 0.083).cos()
        + 0.19 * (x * 0.44 + y * 0.41).sin()
        + 0.075 * (x * 0.83 - y * 0.18).sin();
    let terrace = smooth((y - 31.) / 31.);
    let high = smooth((y - 66.) / 54.);
    let middle = smooth((x.abs() - 76.) / 18.);
    let back = 1. - smooth((y - 124.) / 55.);
    let shelf = smooth((y - 5.8 - fault * middle * 3.) / 4.2) * back;
    let shoulders = 1. - smooth((x.abs() - 92. + fault * 1.6) / 52.);
    let rise = 29. * high * (0.78 + 0.22 * (x * 0.037 + 0.91).cos());
    let hill = 2.16 + 9.5 * terrace + rise + fault * (1.9 * high + middle + 0.12 * terrace);
    // Glacial polish runs along the bedding plane. Leave the two walking
    // terraces and the lighthouse foundation flat where they were cut out.
    let bed = x * 0.743 - y * 0.331 + fault * 0.824;
    let joint = (x * 0.178 + y * 0.32 - 0.483 * fault).cos();
    let slab = 1.94 * (0.271 * bed).sin() + 0.81 * joint + 0.32 * bed.sin()
        - 0.76 * (1. - (3.4 * joint.abs()).min(1.));
    let inland = high * 0.81 + middle * 0.49;
    let land = -5. + (hill + 5. + inland * slab) * shelf * shoulders;
    let (mut height, fracture) = headlands::surface(x, y, land);
    // A jointed shelf of gneiss lies just below the old footpath. The
    // central channel remains submerged and can be crossed under the span.
    if (-101.0..-56.).contains(&x) && (-45.0..-4.).contains(&y) {
        for (u, v, rx, ry, crown) in [
            (-74.8, -12.41, 8.64, 5.73, 0.83),
            (-70.56, -18.29, 5.13, 3.78, 0.59),
            (-83.31, -34.24, 8.44, 5.13, 0.77),
            (-78.58, -36.96, 4.985, 2.665, 0.409),
            (-64.6, -16.2, 4.731, 3.58, 1.156),
            (-86.62, -18.31, 5.978, 3.194, 0.532),
        ] {
            let dx = x - u;
            let dy = y - v;
            let a = (dx * 0.925 - dy * 0.38) / rx;
            let b = (dy * 0.925 + dx * 0.38) / ry;
            let seam = (a * a + b * b + 0.031 * slab).max(0.);
            let rock = crown - 0.773 * seam - 1.865 * seam * seam + 0.176 * joint + 0.091 * slab;
            height = height.max(rock);
        }
    }
    let fissure = (x - 128. - 1.77 * (y * 0.125).sin()).abs();
    if fissure < 7. && (-64.0..32.).contains(&y) {
        let cut = 1. - smooth((fissure - 1.03) / 5.97);
        let weight = smooth((32. - y) / 8.) * smooth((y + 64.) / 21.);
        height -= (height + 5.) * weight * cut;
    }
    if (91.0..136.).contains(&x) && (-129.0..-90.).contains(&y) {
        // The keeper's yard occupies a small terrace on the western spur.
        // Keep the entire circular footing of the beacon on rock.
        let yard = ((x - 108.).abs() - 5.51).max((y + 109.).abs() - 7.531);
        height += (height.clamp(11.62, 12.64) - height) * (1. - smooth(yard / 5.137));
        let tower = (x - 121.).hypot(y + 108.);
        height += (12.945 - height) * (1. - smooth((tower - 4.89) / 3.946));
    }
    (
        village::cut(x, y, paths::cut(x, y, height.max(-5.))),
        fracture,
    )
}

// Resolve a metre of rock before planting. A low ledge can catch soil
// while the adjacent joint drops almost vertically into the water.
fn grade_squared(x: f32, y: f32, z: f32) -> f32 {
    let dx = elevation(x + 1., y) - z;
    let dy = elevation(x, y + 1.) - z;
    dx * dx + dy * dy
}

/// Lichen stains follow fractures in the granite. Turf concentrates on the
/// sheltered inland shelf and in the gaps between low slabs.
pub(super) fn biome(x: f32, y: f32) -> Paint {
    let (z, split) = contour(x, y);
    let wave = (0.112 * x + 0.247 * y).sin() + 0.54 * (0.287 * x - 0.054 * y).cos();
    let seam = (0.743 * x - 0.331 * y + wave).sin();
    let fracture = (0.73 * x + 1.17 * y + 0.113 * z).cos();
    let lee = smooth((y - 19.) / 19.) * (1. - smooth((x.abs() - 67.) / 49.));
    let tide = smooth((z - 0.08) / 1.48);
    let rain = 0.49 * wave + 0.151 * seam + 0.063 * fracture + 1.12 * lee - 0.39;
    let grass = shore::turf(Place::Skaret, vec3(x, y, z), split, rain);
    let rose = vec3(0.716, 0.574, 0.486) + vec3(0.042, 0.029, 0.022) * seam;
    let vein = vec3(0.562, 0.537, 0.518) + Vec3::splat(0.069 * fracture);
    let granite = rose.lerp(vein, smooth(0.414 * wave - 0.226 * seam + 0.32));
    let heather = vec3(0.386, 0.431, 0.181) + vec3(0.062, 0.016, 0.035) * wave;
    let rgb = granite * (0.81 + 0.19 * tide) * (1. - 0.157 * split);
    rgb.lerp(heather, grass).extend(grass).into()
}

fn pine(s: &mut Scene, p: Vec3, height: f32, seed: f32) {
    if grade_squared(p.x, p.y, p.z) > 1.736 {
        return;
    }
    let foot = p.with_z(super::super::Place::Skaret.footing(p.x, p.y));
    let site = Site::new(foot, seed * 0.281);
    let elbow = vec3(0.055, 0.043, 0.438) * height;
    let top = vec3(0.233 + 0.076 * seed.cos(), -0.085, 0.891) * height;
    s.limb(
        site.at(-Vec3::Z * 0.45),
        site.at(elbow),
        0.041 * height,
        TAR,
    );
    s.limb(site.at(elbow), site.at(top), 0.028 * height, TAR);
    for j in 0..6u16 {
        let n = f32::from(j);
        let (sn, cs) = (n * 2.39 + seed).sin_cos();
        let limb = elbow.lerp(top, n / 6.);
        let tip = limb + vec3(cs * 0.244 + 0.09, sn * 0.21, 0.156) * height;
        site.rod(s, limb, tip, height * 0.013, TAR);
        let paint = tint(
            [0.188, 0.294, 0.152, 22.],
            0.95 + 0.216 * (n * 7. + seed).sin(),
        );
        s.batch.foliage(
            Habit::Pine,
            site.at(tip),
            vec3(0.426, 0.437, 0.251) * height,
            paint,
        );
    }
}

fn lighthouse(s: &mut Scene) {
    use crate::world::mesh::asset::FYR_ID;
    let z = ground(121., -108.) + 0.478;
    let base = Site::new(vec3(121., -108., z), -0.617);
    base.pile(s, Vec3::Z * (-2.67), Vec3::ZERO, 9.245, GRANITE);
    base.model(s, FYR_ID, vec3(-0.52175, 0., -0.007));
    // A cut stone apron turns towards the keeper's steps.
    for i in 0..5u16 {
        let n = f32::from(i);
        base.box_at(
            s,
            vec3(-4.524 - n * 0.31, 0., -0.509 - n * 0.142),
            vec3(0.344, 2.218, 1.016),
            GRANITE,
        );
    }
    let house = Site::new(vec3(108., -107., 13.427), 1.378);
    buildings::cottage(s, house, vec3(9.554, 6.719, 3.578), RED, 3);
}

fn beacon(s: &mut Scene) {
    use crate::world::mesh::asset::KUMMEL_ID;
    let frame = Site::new(vec3(-119., 4., ground(-119., 4.) + 0.38), 0.548);
    frame.model(s, KUMMEL_ID, vec3(0.000877, 0., -0.73));
    // Sink the footings and each stay anchor into the actual rock below.
    for i in 0..4u16 {
        let leg = frame.shifted(Vec3::ZERO, FRAC_PI_2 * f32::from(i));
        for (x, z, r) in [(1.598, -0.27, 0.68), (4.256, -0.363, 0.291)] {
            let at = leg.at(vec3(x, 0., 0.));
            let floor = (ground(at.x, at.y) - at.z - 0.523).min(z - 0.212);
            leg.pile(s, vec3(x, 0., floor), vec3(x, 0., z), r, GRANITE);
        }
        let toe = vec3(4.256, 0., -0.365);
        leg.rod(s, toe, toe + vec3(-0.213, 0., 0.233), 0.065, IRON);
    }
}

fn shelter(s: &mut Scene) {
    let mut seq = 9627053u32;
    let mut sample = || {
        seq = seq.wrapping_mul(1664525).wrapping_add(1013904223);
        (seq >> 8) as f32 * (1. / 16777216.)
    };
    for _ in 0..610 {
        let x = sample() * 404. - 202.;
        let y = sample() * 373. - 175.;
        let z = ground(x, y);
        if z < 1.339 || (y < 92. && y > -67. && x.abs() < 156.) || (x > 76. && y < -72.) {
            continue;
        }
        pine(s, vec3(x, y, z), 3.12 + sample() * 5.277, sample() * TAU);
    }
    // Windbreaks and juniper hug the lee of exposed rock. Keep the crest,
    // sea slot, roofs and start lanes clear of generated props.
    for (cx, cy, radius, count) in [
        (-119., 20., 9., 8),
        (107., 12., 7., 6),
        (155., -24., 8., 5),
        (-92., 57., 13., 12),
        (88., 58., 9., 9),
        (-63., 95., 21., 17),
        (-29., 93., 11., 11),
        (18., 95., 9., 11),
        (76., 90., 11., 8),
        (58., 51., 6., 4),
        (-44., 52., 5., 4),
        (-19., 56., 2., 3),
        (4., -151., 9., 5),
    ] {
        for _ in 0..count {
            let x = cx + radius * (2. * sample() - 1.);
            let y = cy + radius * (2. * sample() - 1.);
            let z = ground(x, y);
            if z > 1.653 {
                pine(s, vec3(x, y, z), 4.5 + sample() * 4.1, sample() * TAU);
            }
        }
    }
    for _ in 0..1659 {
        let x = sample() * 336. - 168.;
        let y = sample() * 311. - 171.;
        let z = ground(x, y);
        if z < 0.438
            || (x.abs() < 88. && y < 86. && y > -64.)
            || ((x - 121.).abs() < 19. && (y + 108.).abs() < 11.)
        {
            continue;
        }
        let leaf = sample() < 0.67;
        let width = 0.837 + 2.417 * sample();
        let brightness = 0.78 + 0.35 * sample();
        let tuft_angle = (leaf && sample() < 0.611).then(|| sample() * TAU);
        if grade_squared(x, y, z) > 1.81 {
            continue;
        }
        let z = super::super::Place::Skaret.footing(x, y);
        let center = vec3(x, y, z - 0.104);
        let size = vec3(width, width * 0.69, width * 0.49);
        if leaf {
            s.batch.foliage(
                Habit::Shrub,
                center,
                size,
                tint([0.266, 0.363, 0.149, 22.], brightness),
            );
        } else {
            let turn = Quat::from_rotation_z(-0.524 + 0.26 * (x * 0.3 + y).sin());
            s.stone(
                crate::world::mesh::Stone::Skerry,
                center,
                size,
                turn,
                tint(GRANITE, brightness),
            );
        }
        if let Some(angle) = tuft_angle {
            let tuft = Site::new(vec3(x - 0.21, y + 0.165, z), angle);
            for j in -2i16..=2 {
                let k = f32::from(j);
                let at = tuft.at(vec3(0.155 * k, 0., 0.));
                let (h, up) = Place::Skaret.ground_triangle(at.x, at.y);
                if up[2] > 0.76 {
                    shore::fescue(
                        s,
                        at.with_z(h),
                        0.342 - 0.067 * k.abs(),
                        0.31 + 0.29 * k.abs(),
                    );
                }
            }
        }
    }
}

// Compact windward juniper alternating with drifts of flowering heather.
// Anchor every offshoot separately so a clump can span a sloping ledge.
fn heath(s: &mut Scene) {
    use crate::world::{Place, blueprint::planting::Seed};
    let mut rng = Seed(0xa32f_6d17);
    for (x, y) in [
        (-64., 51.),
        (-48., 56.),
        (-31., 52.),
        (-16., 58.),
        (-3., 52.),
        (16., 51.),
        (30., 55.),
        (41., 50.),
        (60., 56.),
        (70., 53.),
        (-39., 83.),
        (-21., 80.),
        (12., 84.),
        (30., 88.),
        (52., 85.),
        (61., 78.),
    ] {
        for _ in 0..15 {
            let a = x + rng.range(-6.3, 6.3);
            let b = y + rng.range(-3., 3.) - 0.29 * (a - x);
            let z = ground(a, b);
            if grade_squared(a, b, z) > 0.88 {
                continue;
            }
            let juniper = rng.range(0., 1.) < 0.29;
            let w = rng.range(0.57, 1.71);
            let hue = if juniper {
                [0.229, 0.323, 0.202, 22.]
            } else {
                [0.406, 0.376, 0.172, 22.]
            };
            let h = w * if juniper { 0.754 } else { 0.389 };
            for j in -1i16..=1 {
                let t = f32::from(j);
                let u = a + t * w * 0.422;
                let v = b - t * w * 0.178 + rng.range(-0.15, 0.15);
                let foot = Place::Skaret.footing(u, v);
                let size = h * rng.range(0.53, 0.89);
                let root = vec3(u, v, foot);
                s.batch.foliage(
                    if juniper { Habit::Pine } else { Habit::Shrub },
                    root + Vec3::Z * size * 0.226,
                    vec3(w * 0.787, w * 0.536, size),
                    tint(hue, rng.range(0.81, 1.22)),
                );
                if !juniper && j == 1 && rng.range(0., 1.) > 0.45 {
                    s.batch.foliage(
                        Habit::Shrub,
                        root + Vec3::Z * size * 0.561,
                        vec3(w * 0.66, w * 0.463, size * 0.41),
                        [0.624, 0.337, 0.468, 22.],
                    );
                }
            }
        }
    }
}

pub(super) fn build(s: &mut Scene) {
    lighthouse(s);
    beacon(s);
    paths::build(s);
    shelter(s);
    heath(s);
}
