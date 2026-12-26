//! Shared fruit trees. The caller supplies the finished ground under roots
//! and fallen fruit, including raised garden beds and sloping orchard rows.
use super::{Paint, Quat, Scene, Vec3};
use crate::world::foliage::Habit;
pub(super) use crate::world::foliage::Seed;
use glam::vec3;
use std::f32::consts::TAU;

pub(super) const BARK: Paint = [0.275, 0.225, 0.17, 17.];
const APPLE: Paint = [0.361, 0.459, 0.146, 22.];

pub(super) fn rod(s: &mut Scene, a: Vec3, b: Vec3, diameter: f32, paint: Paint) {
    let dir = b - a;
    s.batch.cylinder(
        (a + b) * 0.5,
        vec3(diameter, diameter, dir.length()),
        Quat::from_rotation_arc(Vec3::Z, dir.normalize()),
        paint,
    );
}

/// Flexible wood tapers like the collidable parent limb. Leave these
/// narrow shoots permeable so a pilot can still pass through the crown.
pub(super) fn offshoot(s: &mut Scene, a: Vec3, b: Vec3, diameter: f32, paint: Paint) {
    let dir = b - a;
    s.batch.bough(
        (a + b) * 0.5,
        vec3(diameter, diameter, dir.length()),
        Quat::from_rotation_arc(Vec3::Z, dir.normalize()),
        paint,
    );
}

pub(super) fn tint([r, g, b, material]: Paint, k: f32) -> Paint {
    [(r * k).min(1.), (g * k).min(1.), (b * k).min(1.), material]
}

pub(super) fn smooth(t: f32) -> f32 {
    let v = t.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

pub(super) fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub(super) fn apple(
    s: &mut Scene,
    base: Vec3,
    scale: f32,
    fruit: bool,
    earth: impl Fn(f32, f32) -> Vec3,
) {
    let mut seed = Seed(base.x.to_bits().rotate_left(9) ^ base.y.to_bits());
    let fork = base
        + vec3(
            seed.range(-0.327, 0.253),
            seed.range(-0.239, 0.242),
            seed.range(0.98, 1.54),
        ) * scale;
    let flare = vec3(seed.range(-0.08, 0.106), seed.range(-0.083, 0.081), 0.);
    s.limb(
        base - Vec3::Z * 0.176,
        fork + Vec3::Z * 0.052,
        0.266 * scale,
        BARK,
    );
    let rotation = seed.range(0., TAU);
    // A healed pruning cut follows the lean of the trunk. Use the existing
    // azimuth so the fruit and all structural branches keep their positions.
    if fruit {
        let start = base.lerp(fork, 0.592 + 0.154 * rotation.cos());
        let axis = vec3(rotation.cos(), rotation.sin(), 0.493).normalize();
        let rim = start + axis * (0.157 * scale);
        let q = Quat::from_rotation_arc(Vec3::Z, axis);
        rod(s, start, rim, 0.098 * scale, tint(BARK, 1.15));
        for (z, width, colour) in [
            (0., 0.086, [0.431, 0.313, 0.216, 17.]),
            (0.002, 0.059, [0.602, 0.447, 0.308, 17.]),
        ] {
            s.batch.cylinder(
                rim + axis * (z * scale),
                vec3(width, width, 0.003) * scale,
                q,
                colour,
            );
        }
    }
    // A row shares pruning age, but the end trees get more sun and spread.
    // Propagate the same habit to limbs and their attached clusters.
    let age = (base.y * 0.531 + base.x * 0.035).sin();
    let spread = 1. + 0.274 * age;
    let rise = 1. - 0.208 * age;
    let rust = smooth((base.x * 0.166 - base.y * 0.212).cos() * 1.33 - 0.55);
    let tint_tree = tint(
        [
            APPLE[0] + 0.258 * rust,
            APPLE[1] - 0.037 * rust,
            APPLE[2],
            22.,
        ],
        seed.range(0.876, 1.153),
    );
    let limbs = match seed.0 % 4 {
        0 => 4,
        1 => 6,
        _ => 5u16,
    };
    for i in 0..limbs {
        let r = f32::from(i) * (TAU / f32::from(limbs)) + rotation + seed.range(-0.19, 0.27);
        let axis = vec3(r.cos(), r.sin(), 0.) * spread;
        let across = axis.cross(Vec3::Z);
        let junction = base.lerp(fork, 0.867 + 0.131 * (r * 2.713).sin());
        let bent = junction
            + scale * (axis * seed.range(0.462, 0.938) + Vec3::Z * seed.range(0.231, 0.82));
        let top = bent
            + scale
                * (axis * seed.range(0.378, 0.832)
                    + across * seed.range(-0.48, 0.44)
                    + Vec3::Z * (rise * seed.range(0.528, 1.546)));
        s.limb(junction, bent, 0.14 * scale, BARK);
        s.limb(bent, top, 0.088 * scale, tint(BARK, 0.92));
        let size = scale
            * vec3(
                seed.range(1.71, 2.49) * spread,
                seed.range(1.732, 2.455) * spread,
                seed.range(1.42, 2.21) * rise,
            );
        s.batch.foliage(
            Habit::Apple,
            top,
            size,
            tint(tint_tree, seed.range(0.91, 1.112)),
        );
        let spur = top
            + scale
                * (axis * seed.range(0.481, 0.744)
                    + across * seed.range(-0.471, 0.53)
                    + Vec3::Z * seed.range(-0.443, 0.68));
        offshoot(
            s,
            bent.lerp(top, 0.464),
            spur,
            0.049 * scale,
            tint(BARK, 1.15),
        );
        s.batch.foliage(
            Habit::Apple,
            spur,
            size * seed.range(0.466, 0.713),
            tint(tint_tree, seed.range(0.91, 1.22)),
        );
        if fruit {
            let shade = tint(BARK, seed.range(0.89, 1.27));
            let outward = base + flare + axis * scale * seed.range(0.299, 0.617);
            let root = earth(outward.x, outward.y) - Vec3::Z * 0.089;
            s.limb(base.lerp(fork, 0.113), root, 0.149 * scale, shade);
            if seed.range(0., 1.) > 0.24 {
                let limb = spur - Vec3::Z * 0.394 * scale;
                offshoot(s, spur, limb, 0.024, BARK);
                for j in -1..=1i16 {
                    let twig = limb
                        + scale
                            * (across * f32::from(j) * 0.168 + axis * seed.range(-0.077, 0.068)
                                - Vec3::Z * seed.range(0.047, 0.203));
                    offshoot(s, limb, twig, 0.011, BARK);
                    apple_at(s, twig, false, &mut seed);
                }
            }
            if seed.range(0., 1.) > 0.45 {
                let p = base + axis * seed.range(0.61, 1.991);
                apple_at(s, earth(p.x, p.y), true, &mut seed);
            }
        }
    }
    let center = fork + Vec3::Z * 2.137 * scale;
    // The central leader carries the top tuft. Contact follows the wood
    // so the gaps between shoots stay flyable below and inside the crown.
    let bend = fork.lerp(center, 0.487) + flare * (1.36 * scale);
    s.limb(fork, bend, 0.129 * scale, BARK);
    s.limb(bend, center, 0.081 * scale, tint(BARK, 1.09));
    s.batch.foliage(
        Habit::Apple,
        center,
        vec3(2.61, 2.72, 1.92) * scale,
        tint(tint_tree, 1.096),
    );
}

fn apple_at(s: &mut Scene, p: Vec3, fallen: bool, seed: &mut Seed) {
    let paint = if seed.range(0., 1.) < 0.281 {
        [0.882, 0.653, 0.164, 4.]
    } else {
        [0.738, 0.163, 0.068, 4.]
    };
    let size = seed.range(0.071, 0.105);
    let turn = p.x * 2.691 + p.y * 1.143;
    let height = size * (0.903 + 0.061 * turn.cos());
    let offset = if fallen { 0.437 } else { -0.57 };
    let center = p + Vec3::Z * height * offset;
    let lean =
        Quat::from_rotation_z(turn) * Quat::from_rotation_y(if fallen { 0.84 } else { 0.17 });
    s.batch.ellipsoid(
        center,
        vec3(size, size * 0.937, height),
        lean,
        tint(paint, seed.range(0.858, 1.173)),
    );
    let shoulder = center + lean * Vec3::Z * (height * 0.383);
    let bud = if fallen {
        center + lean * Vec3::Z * (height * 0.674)
    } else {
        p
    };
    rod(s, shoulder, bud, 0.0057, BARK);
    if turn.sin() > 0.18 {
        let q = lean * Quat::from_rotation_y(-0.49) * Quat::from_rotation_x(0.35);
        s.batch.ellipsoid(
            bud + q * Vec3::X * (size * 0.324),
            vec3(0.77, 0.356, 0.051) * size,
            q,
            [0.309, 0.468, 0.105, 22.],
        );
    }
}
