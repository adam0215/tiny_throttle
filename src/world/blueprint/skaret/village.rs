use super::super::planting::{self, Seed};
use super::*;
use crate::world::foliage::Habit;

mod street;

const SETTS: Paint = [0.629, 0.622, 0.601, 28.];
const GARDEN: Paint = [0.409, 0.491, 0.211, 27.];

/// Bridge a clear 5 m archway with an inhabited upper floor. Set the windows
/// back from its cheeks so the public lane reads clearly from the water.
fn gatehouse(s: &mut Scene) {
    let gate = Site::new(vec3(5., 17.65, 2.22), FRAC_PI_2);
    arch(s, gate);
    for side in [-1., 1.] {
        let flank = gate.shifted(Vec3::Y * side * 4.64, 0.);
        // The north face of the western pier was cut back for the shop.
        // Keep the original quay face and the same clear gap through the gate.
        let recess = if side > 0. { 1.1 } else { 0. };
        flank.box_at(
            s,
            vec3(-0.5 * recess, 0., 1.467),
            vec3(7.46 - recess, 4.223, 3.376),
            GRANITE,
        );
        for end in [-1., 1.] {
            if end > 0. {
                let face = flank.shifted(Vec3::X * 3.73, -FRAC_PI_2);
                face.box_at(s, vec3(0., 0.56, -0.162), vec3(4.369, 1.49, 0.324), SETTS);
                if side > 0. {
                    use crate::world::mesh::asset::HANDEL_ID;
                    face.model(s, HANDEL_ID, vec3(-0.0355, 0.142, 0.));
                    street::floats(s, face.shifted(vec3(1.37, 0.959, 0.), -0.084));
                    continue;
                }
                face.shifted(vec3(0.327, 0.589, 0.), PI + 0.053).bench(s);
            }
            buildings::sash(
                s,
                flank.shifted(vec3(end * 3.731, 0., 1.476), if end < 0. { 0. } else { PI }),
                1.519,
                1.68,
            );
        }
        for y in [-3.23, 0., 3.23] {
            gate.trim(
                s,
                vec3(y, side * 2.514, 1.508),
                vec3(0.183, 0.138, 3.119),
                TAR,
            );
        }
    }
    let top = gate.shifted(vec3(0., 0., 3.167), -FRAC_PI_2);
    top.box_at(s, Vec3::Z * 1.635, vec3(13.697, 7.605, 3.284), LIME);
    buildings::roof(
        s,
        top.shifted(Vec3::Z * 3.27, 0.),
        vec3(13.697, 7.605, 2.69),
        LIME,
        ROOF,
    );
    for side in [-1., 1.] {
        top.trim(
            s,
            vec3(0., side * 3.821, 0.059),
            vec3(13.762, 0.147, 0.182),
            SNOW,
        );
        for x in [-6.774, 6.774] {
            top.trim(
                s,
                vec3(x, side * 3.804, 1.634),
                vec3(0.161, 0.084, 3.261),
                SNOW,
            );
        }
        for x in [-5.19, -2.61, 0., 2.61, 5.19] {
            buildings::sash(
                s,
                top.shifted(vec3(x, side * 3.805, 1.676), -side * FRAC_PI_2),
                1.335,
                1.747,
            );
        }
        let end = top.shifted(
            vec3(side * 6.849, 0., 3.937),
            if side < 0. { 0. } else { PI },
        );
        buildings::sash(s, end, 1.031, 1.293);
        top.trim(
            s,
            vec3(side * 6.138, 0., -0.123),
            vec3(0.225, 7.67, 0.26),
            TAR,
        );
    }
    for y in [-2.7, 0., 2.7] {
        top.trim(s, vec3(0., y, -0.113), vec3(5.11, 0.167, 0.232), WOOD);
        top.trim(s, vec3(0., y, -0.255), vec3(0.518, 0.151, 0.079), LAMP);
    }
}

fn lane(s: &mut Scene) {
    quay(s);
    // Landing with a stone curb at the inshore end of the wooden planks.
    s.solid([0., 10.624, 1.57], [172., 3.625, 1.299], SETTS);
    s.solid([0., 8.874, 0.145], [172., 0.298, 3.81], GRANITE);
    for x in [-78., -56., -33., 5., 39., 68.] {
        s.solid([x, 8.666, 1.872], [3.32, 0.352, 0.149], GRANITE);
        s.solid([x, 8.951, 2.029], [3.302, 0.336, 0.154], GRANITE);
    }
    street::paving(s);
    for side in [-1., 1.] {
        s.solid(
            [5. + side * 2.26, 17.598, 2.151],
            [0.155, 10.476, 0.22],
            GRANITE,
        );
    }
    for (x, w) in [(5., 4.52), (-31., 3.2), (40., 2.91)] {
        s.solid([x, 17.556, 2.153], [w, 10.42, 0.152], SETTS);
    }
    // A continuous paved incline with the same profile as the granite beneath.
    for i in 0..21i16 {
        let one = 27.36 + 2. * f32::from(i);
        let x = 5. + 3.6 * ((one - 27.36) * 0.094).sin();
        let other = one + 2.;
        let end = 5. + 3.6 * ((other - 27.36) * 0.094).sin();
        let a = vec3(x, one, ground(x, one));
        let b = vec3(end, other, ground(end, other));
        let q = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize());
        let d = (b - a).length();
        let at = (a + b) * 0.5 - Vec3::Z * 0.075;
        s.obb(at, vec3(3.218, d + 0.568, 0.36), q, SETTS);
        for sign in [-1., 1.] {
            s.batch.oriented(
                at + q * vec3(sign * 1.62, 0., 0.075),
                vec3(0.213, d + 0.61, 0.359),
                q,
                GRANITE,
            );
        }
    }
    for x in [-67., -13., 36., 67.] {
        for step in 0..63i16 {
            let y = 30.12 + 0.526 * f32::from(step);
            let z = ground(x, y + 0.28);
            s.solid([x, y, z - 0.128], [2.12, 0.535, 0.454], GRANITE);
        }
        for sign in [-1., 1.] {
            let rx = x + sign * 1.05;
            for k in 0..7i16 {
                let y = 30.12 + 4.734 * f32::from(k);
                let a = vec3(rx, y, ground(rx, y) + 1.074);
                let b = vec3(rx, y + 4.734, ground(rx, y + 4.734) + 1.074);
                let rail = Site::new(Vec3::ZERO, 0.);
                rail.pile(s, a - 1.144 * Vec3::Z, a, 0.061, ZINC);
                rail.pile(s, a, b, 0.069, ZINC);
                if k == 6 {
                    rail.pile(s, b - 1.144 * Vec3::Z, b, 0.061, ZINC);
                }
            }
        }
    }
}

fn fence(s: &mut Scene, at: Site, length: f32, count: u16) {
    for h in [0.219, 0.647] {
        at.box_at(s, Vec3::Z * h, vec3(length, 0.069, 0.105), SNOW);
    }
    for n in 0..=count {
        let x = (f32::from(n) / f32::from(count) - 0.5) * length;
        if n % 8 == 0 || n == count {
            at.box_at(s, vec3(x, 0., 0.498), vec3(0.109, 0.114, 0.999), LIME);
            at.trim(s, vec3(x, 0., 1.013), vec3(0.148, 0.139, 0.037), SNOW);
        } else {
            at.trim(s, vec3(x, 0.071, 0.453), vec3(0.114, 0.065, 0.845), SNOW);
        }
    }
}

fn garden(s: &mut Scene, x: f32, paint: Paint) {
    let curb = street::at(x);
    let base = curb.shifted(vec3(0., 4.938, 0.05), 0.041 * (x * 0.4).sin());
    let lawn = vec3(10.941, 4.419, 0.24);
    let top = -0.005;
    base.box_at(s, Vec3::Z * (top - lawn.z * 0.5), lawn, GARDEN);
    for sign in [-1., 1.] {
        fence(
            s,
            base.shifted(vec3(3.428 * sign, -2.121, 0.), 0.),
            4.19,
            16,
        );
    }
    let bed = base.shifted(vec3(-3.416, -1.747, 0.), 0.);
    for n in 0..15u16 {
        let p = bed.at(vec3(
            0.26 * f32::from(n) - 1.847,
            0.11 * (f32::from(n) * 3.23).cos(),
            0.373 + 0.117 * (f32::from(n) * 1.48).sin(),
        ));
        s.batch.foliage(
            Habit::Shrub,
            p,
            vec3(0.444, 0.749, 0.827),
            [0.251, 0.394, 0.089, 22.],
        );
        for offset in [-0.102, 0.095] {
            let top = p + vec3(offset, -0.197, 0.313 + offset);
            s.batch
                .foliage(Habit::Blossom, top, Vec3::splat(0.175), paint);
        }
    }
    // The worn path narrows beyond the gate. Taller grass survives against
    // fence posts and around the tree, out of reach of a mower.
    let mut seed = Seed(x.to_bits().rotate_left(8));
    let bend = seed.range(-0.41, 0.46);
    for i in 0..8u16 {
        let t = f32::from(i) / 7.;
        let p = vec3(t * bend + seed.range(-0.047, 0.06), t * 3.764 - 1.907, top);
        base.shifted(p, seed.range(-0.093, 0.067)).trim(
            s,
            Vec3::Z * seed.range(-0.046, -0.038),
            vec3(1.13 - 0.32 * t, seed.range(0.448, 0.505), 0.126),
            tint(GRANITE, seed.range(0.85, 1.26)),
        );
    }
    let trunk = vec3(seed.range(2.824, 3.379), seed.range(-0.267, 0.446), top);
    for i in 0..65u16 {
        let angle = f32::from(i) * 2.4;
        let patch = if i < 29 {
            trunk + vec3(angle.sin(), angle.cos(), 0.) * seed.range(0.14, 0.698)
        } else {
            vec3(seed.range(1.45, 5.26), seed.range(-2.146, -1.737), top)
        };
        s.batch.tuft(
            base.at(patch),
            vec3(0.336, 0.272, seed.range(0.105, 0.274)),
            Quat::from_rotation_z(angle),
            tint(GARDEN, seed.range(0.76, 1.16)),
        );
    }
    let foot = base.at(trunk);
    let height = 0.858 + 0.094 * (x * 0.39).sin();
    planting::apple(s, foot, height, true, |a, b| {
        let p = vec3(a, b, foot.z);
        let delta = base.yaw.conjugate() * (p - base.origin);
        if (delta.truncate().abs() - lawn.truncate() * 0.5).max_element() > 0. {
            p.with_z(super::super::Place::Skaret.footing(a, b))
        } else {
            p
        }
    });
}

// Surveyed floor elevations double as the limits for the hillside cuts.
const RIDGE: [(f32, f32, f32, f32, Paint); 9] = [
    (-78., 56., 11.82, 1.389, BLUE),
    (-59., 69., 12.87, 1.4, SNOW),
    (-45., 72., 13.50, 0.348, RED),
    (-23., 68., 12.53, 1.673, LIME),
    (-4., 75., 14.78, 0.06, LIME),
    (13., 68., 12.78, 1.685, OCHRE),
    (50., 64., 12.66, 1.34, SNOW),
    (78., 67., 12.58, 2.16, RED),
    (73., 43., 6.37, 1.69, BLUE),
];
const CHURCH: Vec3 = vec3(36., 76., 15.498);
const GARDEN_FLOOR: f32 = 4.928;

pub(super) fn cut(x: f32, y: f32, mut z: f32) -> f32 {
    if !(30.0..91.).contains(&y) || x.abs() >= 90. {
        return z;
    }
    let mut lower = |floor: f32, outside: f32| {
        if outside < 3.8 {
            let weight = 1. - smooth(outside / 3.8);
            z -= (z - floor + 0.37).max(0.) * weight;
        }
    };
    lower(GARDEN_FLOOR, (x.abs() - 66.).max(y - 43.59));
    for (cx, cy, floor, _, _) in RIDGE {
        lower(floor, (x - cx).abs().max((y - cy).abs()) - 6.81);
    }
    let dx = x - CHURCH.x;
    let dy = y - CHURCH.y;
    // Keep a narrow path around the apse. The rock rises again behind it.
    let cross = (dy * 0.96639 - dx * 0.25708).abs();
    lower(CHURCH.z, (cross - 7.30).max(dx.abs() - 15.3));
    z
}

pub(super) fn build(s: &mut Scene) {
    lane(s);
    gatehouse(s);
    // Lots follow the property boundaries on the cut terrace, with a
    // pair of shallow cottages making room for the bend and the wash line.
    for (id, (x, y, yaw, depth, width, eaves, paint)) in (0u16..).zip([
        (-69.18, 17.65, 0.151, 7.98, 8.67, 5.621, LIME),
        (-51.63, 16.91, -0.164, 7.37, 6.78, 3.74, RED),
        (-39.21, 17.19, 0.087, 8.42, 7.38, 4.06, SNOW),
        (-23.86, 17.84, -0.203, 7.63, 8.26, 3.26, BLUE),
        (-7.81, 17.42, 0.065, 8.43, 7.17, 5.843, LIME),
        (19.69, 17.16, -0.178, 7.74, 6.23, 3.761, SAGE),
        (31.08, 17.64, 0.132, 8.16, 8.31, 3.611, SNOW),
        (48.71, 18.12, -0.061, 9.02, 7.72, 4.593, OCHRE),
        (59.18, 17.12, -0.151, 7.23, 6.81, 5.42, LIME),
        (73.14, 17.66, 0.237, 7.98, 7.25, 3.433, RED),
    ]) {
        let p = Site::new(vec3(x, y, 2.598), FRAC_PI_2 + yaw);
        buildings::cottage(s, p, vec3(depth, width, eaves), paint, id + 1);
    }
    // Gardens alternate with the landings of stone stairs up to the ridge.
    for (id, (x, paint)) in (0u16..).zip([
        (-55.72, LIME),
        (-40.1, OCHRE),
        (-24., RED),
        (-4., SNOW),
        (21., LIME),
        (49., SAGE),
        (60.66, OXIDE),
    ]) {
        garden(
            s,
            x,
            if id % 2 == 0 {
                [0.812, 0.293, 0.366, 22.]
            } else {
                [0.712, 0.534, 0.791, 22.]
            },
        );
        let site = Site::new(
            vec3(x, 36.874 + 0.72 * (x * 0.42).cos(), GARDEN_FLOOR),
            FRAC_PI_2 + 0.209 * (x * 0.217).sin(),
        );
        let width = 7.26 + 0.713 * (x * 0.536).cos();
        let height = 3.85 + 0.52 * (x * 0.341).sin();
        buildings::cottage(s, site, vec3(9.49, width, height), paint, id + 12);
    }
    for (id, (x, y, z, heading, paint)) in (0u16..).zip(RIDGE) {
        let site = Site::new(vec3(x, y, z), heading);
        buildings::cottage(s, site, vec3(9.782, 7.283, 3.626), paint, id + 21);
    }
    buildings::chapel(s, CHURCH);
    street::props(s);
}

// Curved timber knees carry the upper floor. Keep the centre of the passage
// full height, with the old iron anchors and the moulded edges on both faces.
fn arch(s: &mut Scene, gate: Site) {
    for x in [-3.649, 3.682] {
        for sign in [-1., 1.] {
            let at = gate.shifted(vec3(x, sign * 2.406, 0.), 0.);
            let point = |angle: f32| {
                vec3(
                    0.,
                    sign * (angle.cos() - 1.) * 1.275,
                    1.739 + 1.276 * angle.sin(),
                )
            };
            at.box_at(s, vec3(0., 0., 0.981), vec3(0.311, 0.276, 1.99), TAR);
            for (z, w, h) in [
                (0.235, 0.431, 0.488),
                (0.483, 0.492, 0.092),
                (1.835, 0.387, 0.118),
            ] {
                at.trim(s, vec3(0., 0., z), vec3(w, w, h), GRANITE);
            }
            for i in 0..8u16 {
                let t = FRAC_PI_2 * f32::from(i) / 8.;
                let a = point(t);
                let b = point(t + FRAC_PI_2 / 8.);
                let delta = b - a;
                let q = at.yaw * Quat::from_rotation_x((-delta.y).atan2(delta.z));
                s.obb(
                    at.at((a + b) * 0.5),
                    vec3(0.319, 0.223, delta.length() + 0.044),
                    q,
                    TAR,
                );
                let lip = Vec3::X * x.signum() * 0.162;
                at.rod(s, a + lip, b + lip, 0.064, LIME);
                let height = 3.204 - b.z;
                at.trim(
                    s,
                    vec3(0., b.y, b.z + height * 0.5),
                    vec3(0.247, 0.216, height + 0.057),
                    tint(TAR, 1.186),
                );
            }
            for z in [1.223, 1.999] {
                let p = Vec3::Z * z;
                at.rod(s, p, p + Vec3::X * x.signum() * 0.197, 0.084, ZINC);
            }
        }
    }
}

// Dressed granite coping, interrupted by stair heads. The long joints
// drain out through the darker strip at the edge of the wooden promenade.
fn quay(s: &mut Scene) {
    let mut seed = Seed(0xc03a_2271);
    let mut a = -85.95;
    while a < 85.94 {
        let next = a + seed.range(0.984, 1.819);
        let b = if next > 85.481 { 85.95 } else { next };
        let x = 0.5 * (a + b);
        let length = b - a;
        let tinting = seed.range(0.868, 1.148);
        let edge = Site::new(vec3(x, 8.86, 2.22), 0.);
        edge.trim(
            s,
            Vec3::Z * (-0.171),
            vec3(length - 0.015, 0.253, 0.329),
            tint(GRANITE, tinting),
        );
        let steps = [-78., -56., -33., 5., 39., 68.]
            .into_iter()
            .any(|mid| (x - mid).abs() < 2.262);
        let top = if steps {
            0.011
        } else {
            seed.range(0.043, 0.069)
        };
        edge.box_at(
            s,
            vec3(0., 0.074, top - 0.084),
            vec3(length - 0.012, 0.326, 0.168),
            tint(GRANITE, tinting * 1.22),
        );
        edge.trim(
            s,
            vec3(0., 0.347, 0.),
            vec3(length - 0.006, 0.214, 0.017),
            tint(SETTS, 0.661),
        );
        if !steps && seed.range(0., 1.) > 0.67 {
            for _ in 0..4 {
                let p = edge.at(vec3(seed.range(-0.291, 0.351), 0.258, 0.007));
                s.batch.tuft(
                    p,
                    vec3(0.104, 0.157, seed.range(0.057, 0.132)),
                    Quat::from_rotation_z(seed.range(0., TAU)),
                    GARDEN,
                );
            }
        }
        a = b;
    }
}
