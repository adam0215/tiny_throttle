//! An orchard's pollarded crowns sit on a six metre grid. The old oaks on
//! the boundaries have open forks and stepped boughs for dives and reversals.
use super::*;

const OAK: Paint = [0.415, 0.437, 0.167, 22.];
const GOLD: Paint = [0.773, 0.488, 0.101, 22.];
const APPLE: Paint = [0.361, 0.459, 0.146, 22.];
const BIRCH: Paint = [0.86, 0.724, 0.264, 22.];
const FIR: Paint = [0.225, 0.317, 0.212, 22.];

pub(super) fn build(s: &mut Scene) {
    for (x, y, scale, hue) in [
        (-30., 10., 0.82, GOLD),
        (-13., 14., 0.79, OAK),
        (32., -12., 1.17, GOLD),
        (29., 17., 1.06, OAK),
        (-38., -25., 0.95, OAK),
        (-61., 10., 1.04, GOLD),
        (-115., -15., 1.13, OAK),
        (-148., 69., 1.25, GOLD),
        (17., -65., 1.23, OAK),
        (72., 19., 1.05, OAK),
        (-113., -134., 1.14, GOLD),
        (137., 13., 1.21, GOLD),
    ] {
        oak(s, earth(x, y), scale, hue);
    }
    let mut seed = Seed(206);
    for row in 0_i16..7 {
        let y = 41.4 + f32::from(row) * 8.4;
        for i in 0_i16..19 {
            if (i == 9 || i == 10) || (row + i * 3) % 17 == 0 {
                continue;
            }
            let x = -119. + f32::from(i) * 6.5 + seed.range(-0.49, 0.49);
            let base = earth(x, y + seed.range(-0.55, 0.55));
            apple(
                s,
                base,
                seed.range(0.84, 1.15),
                &mut seed,
                i > 14 || (row < 3 && i < 4),
            );
        }
    }
    for (x, y) in [
        (-23., -22.),
        (-2., -33.),
        (-57., 26.),
        (2., 38.),
        (-82., -9.),
    ] {
        apple(s, earth(x, y), 1.15, &mut seed, true);
    }
    for (x, y) in [(-54., 44.), (-53., 43.27), (-17., 46.), (-49., 61.)] {
        garden::basket(s, earth(x, y));
    }
    windbreaks(s);
}

fn oak(s: &mut Scene, base: Vec3, scale: f32, hue: Paint) {
    let mut seed = Seed(base.x.to_bits().rotate_left(13) ^ base.y.to_bits());
    let point = |p| base + scale * p;
    let fork = vec3(seed.range(-0.51, 0.51), seed.range(-0.76, 0.76), 3.8);
    let trunk = point(fork);
    limb(s, point(Vec3::NEG_Z * 0.44), trunk, 1.1 * scale, BARK);
    for i in 0_i16..9 {
        let azimuth = f32::from(i) * TAU / 9. + seed.range(-0.08, 0.08);
        let outward = vec3(azimuth.cos(), azimuth.sin(), 0.);
        let across = outward.cross(Vec3::Z);
        let root = base + outward * scale * seed.range(1.33, 2.45);
        let exposed = earth(root.x, root.y) - Vec3::Z * 0.21;
        let buttress = point(0.21 * outward + Vec3::Z * seed.range(0.68, 1.72));
        limb(s, exposed, buttress, scale * seed.range(0.25, 0.38), BARK);
        let ridge = point(fork + outward * 0.446 - Vec3::Z * 0.09);
        beam(
            s,
            base + scale * outward * 0.482,
            ridge,
            0.127 * scale,
            tint(BARK, seed.range(0.83, 1.16)),
        );
        let radius = seed.range(4.5, 6.9);
        let rise = if i % 2 == 0 {
            seed.range(0.4, 1.71)
        } else {
            seed.range(2.36, 4.)
        };
        let elbow = point(fork + outward * radius * 0.51 + Vec3::Z * rise);
        let tip = elbow
            + scale
                * (outward * radius * 0.52
                    + Vec3::Z * seed.range(1.27, 3.03)
                    + across * seed.range(-1.04, 1.04));
        limb(s, trunk, elbow, 0.59 * scale, BARK);
        limb(s, elbow, tip, 0.311 * scale, BARK);
        for side in [-1., 1.] {
            let shoot = tip + scale * (side * 1.38 * across + Vec3::Z * seed.range(0.53, 2.13));
            limb(
                s,
                elbow.lerp(tip, 0.35),
                shoot,
                0.142 * scale,
                tint(BARK, 0.84),
            );
            let paint = if i % 3 == 0 { tint(hue, 1.11) } else { hue };
            cluster(s, shoot, 3.16 * scale, paint, &mut seed);
        }
        let top = point(fork + outward * 2.69 + Vec3::Z * seed.range(7., 9.52));
        limb(s, elbow, top, 0.227 * scale, BARK);
        cluster(s, top, 4.93 * scale, tint(hue, 1.13), &mut seed);
    }
    cluster(
        s,
        point(Vec3::Z * 13.41),
        5.34 * scale,
        tint(hue, 1.19),
        &mut seed,
    );
}

fn cluster(s: &mut Scene, p: Vec3, width: f32, hue: Paint, seed: &mut Seed) {
    let outer = width * vec3(1., 0.87, 0.764);
    s.batch.crown(p, outer, tint(hue, 0.82));
    // Keep an inner obstruction for the woody crown but allow light brush
    // through the fringe, where individual leaf positions are approximate.
    s.collider(p, outer * 0.395);
    for i in 0_i16..5 {
        let a = TAU * f32::from(i) * 0.2 + seed.range(-0.43, 0.43);
        let offset = vec3(a.cos() * 0.33, a.sin() * 0.32, seed.range(-0.18, 0.274));
        let color = tint(hue, seed.range(0.81, 1.14) + offset.z * 0.35);
        s.batch
            .crown(p + offset * width, outer * seed.range(0.45, 0.82), color);
    }
}

fn apple(s: &mut Scene, base: Vec3, scale: f32, seed: &mut Seed, fruit: bool) {
    let fork = base + vec3(seed.range(-0.19, 0.15), seed.range(-0.17, 0.14), 1.37) * scale;
    limb(s, base - Vec3::Z * 0.16, fork, 0.214 * scale, BARK);
    let rotation = seed.range(0., TAU);
    let tint_tree = tint(APPLE, seed.range(0.915, 1.28));
    for i in 0_i16..5 {
        let r = f32::from(i) * (TAU / 5.) + rotation;
        let axis = vec3(r.cos(), r.sin(), 0.);
        let bent =
            fork + scale * (axis * seed.range(0.47, 0.86) + Vec3::Z * seed.range(0.259, 0.76));
        let top = bent + scale * (axis * 0.638 + Vec3::Z * seed.range(0.593, 1.44));
        limb(s, fork, bent, 0.125 * scale, BARK);
        limb(s, bent, top, 0.084 * scale, tint(BARK, 0.92));
        let size = scale
            * vec3(
                seed.range(1.75, 2.49),
                seed.range(1.73, 2.41),
                seed.range(1.42, 2.21),
            );
        s.batch
            .crown(top, size, tint(tint_tree, seed.range(0.92, 1.13)));
        s.batch.crown(
            top + axis * 0.57 * scale + Vec3::Z * scale * seed.range(-0.45, 0.56),
            size * 0.57,
            tint(tint_tree, seed.range(0.91, 1.23)),
        );
        if fruit {
            for j in -2_i16..=2 {
                let t = f32::from(j) * 0.17;
                let branch = axis * 0.754 + axis.cross(Vec3::Z) * t - Vec3::Z * (0.49 + 0.19 * t);
                let paint = if (i + j) % 3 == 0 {
                    [0.86, 0.64, 0.23, 4.]
                } else {
                    [0.728, 0.159, 0.044, 4.]
                };
                s.batch
                    .sphere(top + branch * scale, vec3(0.093, 0.092, 0.094), paint);
            }
        }
    }
    let center = fork + Vec3::Z * 2.137 * scale;
    s.batch.crown(
        center,
        vec3(2.61, 2.72, 1.92) * scale,
        tint(tint_tree, 1.096),
    );
    s.collider(
        center - Vec3::Z * 0.5 * scale,
        vec3(2.58, 2.46, 1.92) * scale,
    );
}

fn windbreaks(s: &mut Scene) {
    let mut seed = Seed(0x720c);
    // Stagger the skyline and leave a wide passage between successive copses.
    for (x, y, length, angle, count) in [
        (-235., 104., 228., 1.64, 51),
        (-285., -152., 185., 1.27, 45),
        (44., 168., 129., 1.87, 36),
        (-189., 236., 162., -0.29, 42),
        (249., 130., 141., 0.62, 42),
        (318., -279., 216., 0.13, 51),
        (-49., -302., 129., 0.24, 34),
        (-41., 285., 162., 0.8, 41),
        (152., -33., 75., 1.43, 24),
        (-80., -63., 73., -0.29, 17),
        (11., -212., 57., 0.24, 11),
        (56., -44., 54., 1.42, 11),
        (-123., 130., 71., 0.09, 14),
        (74., 103., 111., 1.46, 21),
        (330., 60., 390., 1.63, 85),
        (-361., 36., 369., 1.69, 76),
        (0., 405., 639., 0.1, 142),
        (-117., -427., 565., 0.11, 116),
    ] {
        let along = Vec2::from_angle(angle);
        let across = along.perp();
        for i in 0_i16..count {
            let t = (f32::from(i) + seed.range(-0.39, 0.39)) / f32::from(count) - 0.5;
            let p = vec2(x, y) + along * (length * t) + across * seed.range(-8., 8.);
            if (p.x - stream(p.y)).abs() < 7. {
                continue;
            }
            let size = seed.range(8., 19.);
            let foot = earth(p.x, p.y);
            let tip = foot + vec3(seed.range(-0.9, 0.9), seed.range(-0.79, 0.79), size * 0.86);
            let color = if i % 5 == 0 {
                BIRCH
            } else if i % 7 == 0 {
                GOLD
            } else {
                FIR
            };
            let trunk = if color == BIRCH { SILVER } else { BARK };
            limb(s, foot - Vec3::Z * 0.33, tip, size * 0.033, trunk);
            for (height, diameter) in [(0.51, 0.56), (0.695, 0.491), (0.854, 0.35)] {
                let center = foot.lerp(tip, height);
                let width = diameter * size * seed.range(0.85, 1.085);
                let taper = if color == FIR { 0.631 } else { 1. };
                let crown = vec3(width * taper, width * taper * 0.942, size * 0.535);
                s.batch
                    .crown(center, crown, tint(color, 0.54 + height * 0.69));
            }
        }
    }
}
