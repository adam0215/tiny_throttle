//! The old roadside press is open for the harvest. A pilot can enter over
//! the counter, turn behind the bottles and leave beneath either side brace.
use super::*;

pub(super) const STALL: Plot = Plot {
    pivot: Vec2::ZERO,
    origin: vec2(-10.31, 6.84),
    yaw: -0.563,
};

const HONEY: Paint = [0.818, 0.568, 0.21, 26.];
const CREAM: Paint = [0.944, 0.852, 0.681, 26.];
const BLUEBERRY: Paint = [0.124, 0.258, 0.283, 26.];

pub(super) fn build(s: &mut Scene) {
    STALL.build(s, stall);
    let p = vec3(-15.27, 8.82, YARD);
    s.group(p, Vec3::ZERO, -0.239, |s| garden::basket(s, p));
}

fn stall(s: &mut Scene) {
    let p = Vec3::Z * YARD;
    for side in [-1., 1.] {
        for end in [-1., 1.] {
            let at = p + vec3(1.958 * end, 1.074 * side, 0.);
            let height = 2.757 - 0.147 * side;
            let oak = tint(TIMBER, 1.04 + end * 0.073 + side * 0.022);
            s.solid(
                (at + Vec3::Z * height * 0.5).into(),
                [0.119, 0.119, height],
                oak,
            );
            s.batch
                .block(at + Vec3::Z * 0.136, vec3(0.139, 0.139, 0.272), ZINC);
            for shift in [Vec3::X * -end, Vec3::Y * -side] {
                beam(
                    s,
                    at + Vec3::Z * (height - 0.671),
                    at + Vec3::Z * (height - 0.153) + shift * 0.49,
                    0.083,
                    oak,
                );
            }
        }
        let at = p + vec3(0., 1.074 * side, 2.682 - side * 0.147);
        s.solid(at.into(), [4.318, 0.132, 0.159], TIMBER);
        for x in [-1.461, 1.461] {
            s.batch.cylinder(
                at + vec3(x, side * 0.075, 0.),
                vec3(0.058, 0.058, 0.036),
                Quat::from_rotation_x(FRAC_PI_2),
                TAR,
            );
        }
    }
    let tilt = Quat::from_rotation_x(-0.139);
    let roof = p + vec3(0., -0.111, 2.822);
    s.obb(roof, vec3(4.51, 2.941, 0.104), tilt, tint(ZINC, 0.641));
    for i in -5..=5i16 {
        let x = f32::from(i) * 0.404;
        let stripe = if i % 2 == 0 { OXBLOOD } else { CREAM };
        let cap = roof + tilt * vec3(x, -0.924, 0.066);
        s.batch
            .oriented(cap, vec3(0.407, 1.117, 0.032), tilt, stripe);
        s.batch.block(
            cap + vec3(0., -0.559, -0.021),
            vec3(0.406, 0.041, 0.204),
            stripe,
        );
    }
    for k in -7..=7i16 {
        let x = f32::from(k) * 0.306;
        s.batch.oriented(
            roof + tilt * vec3(x, 0.564, 0.06),
            vec3(0.019, 1.815, 0.018),
            tilt,
            ZINC,
        );
    }

    // Reclaimed boarding, tighter and less bleached at the knockboard.
    s.collider(p + vec3(0., 1.074, 1.091), vec3(3.9, 0.07, 2.181));
    for i in -10..=10i16 {
        let x = f32::from(i) * 0.181;
        let board = tint(SILVER, 0.82 + (x * 37.34).cos() * 0.162);
        s.batch
            .block(p + vec3(x, 1.074, 1.091), vec3(0.176, 0.053, 2.181), board);
    }
    let table = p + vec3(0., -0.939, 0.874);
    s.solid(table.into(), [3.864, 0.668, 0.096], TIMBER);
    s.solid(
        (table - Vec3::Z * 0.428).into(),
        [3.715, 0.541, 0.813],
        BLUEBERRY,
    );
    for x in [-1.746, 1.766] {
        s.batch.block(
            table + vec3(x, -0.29, -0.441),
            vec3(0.094, 0.075, 0.786),
            HONEY,
        );
    }
    sign(s, table + vec3(0., -0.33, -0.398));
    for x in [-1.132, 0.84] {
        s.batch
            .block(p + vec3(x, 0.872, 1.233), vec3(1.376, 0.381, 0.055), TIMBER);
        for side in [-1., 1.] {
            beam(
                s,
                p + vec3(x + 0.539 * side, 1.046, 0.847),
                p + vec3(x + 0.539 * side, 0.799, 1.232),
                0.042,
                BARK,
            );
        }
    }
    let mut seed = Seed(0xa6c8);
    for (count, start, depth) in [
        (4, -1.42, 0.894),
        (7, 0.614, 0.809),
        (3, 1.211, -0.879),
        (2, 1.273, -1.064),
        (1, -0.274, -0.863),
    ] {
        for i in 0u16..count {
            let x = start + f32::from(i) * 0.132 + seed.range(-0.016, 0.016);
            let y = depth + seed.range(-0.058, 0.046);
            let z = if y > 0. { 1.262 } else { 0.922 };
            bottle(s, p + vec3(x, y, z), seed.range(0.903, 1.027));
        }
    }
    let till = table + vec3(0.325, -0.113, 0.121);
    s.batch.block(till, vec3(0.322, 0.293, 0.152), SAGE);
    s.batch.block(
        till + Vec3::Z * 0.085,
        vec3(0.343, 0.307, 0.033),
        tint(SAGE, 1.264),
    );
    s.batch.block(
        till + vec3(-0.026, 0., 0.105),
        vec3(0.108, 0.018, 0.008),
        RUBBER,
    );
    for at in [vec3(-1.27, -0.97, 0.922), vec3(-0.756, -0.91, 0.922)] {
        let p = p + at;
        s.batch
            .block(p + Vec3::Z * 0.061, vec3(0.434, 0.351, 0.122), TIMBER);
        for i in 0..14i16 {
            let x = f32::from(i % 4) * 0.093 - 0.14;
            let y = f32::from(i / 4) * 0.087 - 0.122;
            let color = if i % 4 == 0 { HONEY } else { FALU };
            s.batch.sphere(
                p + vec3(x, y, seed.range(0.121, 0.159)),
                vec3(0.091, 0.089, 0.092),
                tint(color, seed.range(0.96, 1.261)),
            );
        }
    }
    let bin = p + vec3(2.831, -0.745, 0.);
    s.group(bin, Vec3::ZERO, 0.226, |s| garden::basket(s, bin));
}

fn bottle(s: &mut Scene, p: Vec3, scale: f32) {
    let glass = [0.327, 0.222, 0.116, 15.];
    for (z, d, h, color) in [
        (0.117, 0.091, 0.234, glass),
        (0.248, 0.043, 0.107, glass),
        (0.119, 0.096, 0.114, CREAM),
        (0.084, 0.098, 0.023, BLUEBERRY),
        (0.299, 0.049, 0.029, OXBLOOD),
    ] {
        s.batch.cylinder(
            p + Vec3::Z * z * scale,
            vec3(d, d, h) * scale,
            Quat::IDENTITY,
            color,
        );
    }
    s.batch.sphere(
        p + Vec3::Z * 0.228 * scale,
        vec3(0.089, 0.09, 0.063) * scale,
        glass,
    );
}

fn sign(s: &mut Scene, p: Vec3) {
    // Brush strokes on a removable board. The colour and size intentionally
    // differ slightly from the newer paint around the press.
    s.batch
        .block(p, vec3(2.261, 0.066, 0.556), tint(BLUEBERRY, 0.754));
    let up = Vec3::Z;
    for (glyph, x) in [
        (&[(0, 1), (1, 5), (5, 7), (7, 6)][..], -0.731),
        (&[(1, 0), (0, 6), (6, 7)][..], -0.236),
        (&[(7, 1), (1, 2), (2, 8), (8, 6), (6, 0)][..], 0.243),
        (&[(1, 7), (4, 3)][..], 0.71),
    ] {
        let at = |i: i16| {
            let u = (f32::from(i / 3) - 1.) * 0.131;
            let z = match i % 3 {
                0 => -0.161,
                1 => 0.162,
                _ => 0.007,
            };
            p + vec3(x + u, -0.042, z)
        };
        for &(a, b) in glyph {
            beam(s, at(a), at(b), 0.039, CREAM);
        }
    }
    for x in [-1.036, 1.034] {
        for h in [-0.185, 0.183] {
            s.batch.cylinder(
                p + vec3(x, -0.042, 0.) + up * h,
                Vec3::splat(0.031),
                Quat::from_rotation_x(FRAC_PI_2),
                ZINC,
            );
        }
    }
}
