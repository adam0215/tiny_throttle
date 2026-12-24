//! All openings face the garden. The gap in each masonry wall is real,
//! with one continuous, transparent, collidable pane behind the muntins.
use super::*;
use crate::world::mesh::asset;
use std::f32::consts::PI;

const PLASTER: Paint = [0.93, 0.884, 0.789, 6.];
const GLASS: Paint = [0.65, 0.77, 0.75, 29.];
const DOOR: Paint = [0.81, 0.79, 0.70, 26.];
const LINTEL: f32 = 2.56;

pub(super) fn build(s: &mut Scene) {
    s.solid([0., 0., -0.105], [10., 6.9, 0.21], OAK);
    // The ceiling is matt plaster. Reserve the painted wood for trim.
    s.solid([0., 0., 3.155], [10., 6.9, 0.21], PLASTER);
    s.solid([-4.9, 0., 1.525], [0.20, 6.9, 3.05], PLASTER);
    s.solid([0., 3.35, 1.525], [9.67, 0.20, 3.05], PLASTER);

    s.group(Vec3::ZERO, vec3(0., -3.25, 0.), 0., |s| {
        openings(
            s,
            9.66,
            &[
                (-2.87, 2.31, 0.73),
                (-0.20, 1.78, 0.015),
                (2.65, 2.58, 0.73),
            ],
        );
        for (x, w) in [(-2.87, 2.31), (2.65, 2.58)] {
            radiator(s, x, w - 0.37);
            drapes(s, x, w);
        }
    });
    s.group(Vec3::ZERO, vec3(4.8, 0., 0.), FRAC_PI_2, |s| {
        openings(s, 6.9, &[(-0.02, 2.32, 1.042)]);
    });

    for (pivot, angle, width) in [
        (vec3(0., -3.25, 0.), 0., 9.6),
        (vec3(4.8, 0., 0.), FRAC_PI_2, 6.5),
        (vec3(0., 3.25, 0.), PI, 9.6),
        (vec3(-4.8, 0., 0.), -FRAC_PI_2, 6.5),
    ] {
        s.group(Vec3::ZERO, pivot, angle, |s| {
            for (z, depth, h, tone) in [
                (2.929, 0.028, 0.018, 0.91),
                (2.953, 0.042, 0.031, 1.),
                (2.986, 0.061, 0.039, 0.97),
                (3.014, 0.098, 0.021, 0.94),
                (3.037, 0.139, 0.027, 1.),
            ] {
                s.trim([0., depth * 0.5, z], [width, depth, h], tint(LINEN, tone));
            }
            // Bound the broad, stepped cornice. Keep the 2 mm beads cosmetic.
            s.collider(vec3(0., 0.042, 3.003), vec3(width, 0.084, 0.092));
            if angle == 0. {
                skirting(s, -4.8, -1.14);
                skirting(s, 0.74, 4.8);
            } else if angle < 0. {
                skirting(s, -3.25, 1.08);
                skirting(s, 2.22, 3.25);
            } else {
                skirting(s, -width * 0.5, width * 0.5);
            }
        });
    }
    s.group(Vec3::ZERO, vec3(-4.8, -1.65, 0.), -FRAC_PI_2, hall_door);
}

fn skirting(s: &mut Scene, a: f32, b: f32) {
    s.solid([(a + b) * 0.5, 0.012, 0.063], [b - a, 0.024, 0.126], LINEN);
    s.trim(
        [(a + b) * 0.5, 0.014, 0.116],
        [b - a, 0.028, 0.009],
        tint(LINEN, 0.95),
    );
    s.trim([(a + b) * 0.5, 0.008, 0.133], [b - a, 0.016, 0.017], LINEN);
}

fn openings(s: &mut Scene, width: f32, panes: &[(f32, f32, f32)]) {
    let wall = |s: &mut Scene, a: f32, b: f32, base: f32, top: f32| {
        s.solid(
            [(a + b) * 0.5, -0.10, (base + top) * 0.5],
            [b - a, 0.20, top - base],
            PLASTER,
        );
    };
    let mut left = -0.5 * width;
    for &(x, w, base) in panes {
        let a = x - 0.5 * w;
        let b = x + 0.5 * w;
        wall(s, left, a, 0., LINTEL);
        wall(s, a, b, 0., base);
        s.group(Vec3::ZERO, vec3(x, 0., 0.), 0., |s| casement(s, w, base));
        left = b;
    }
    wall(s, left, 0.5 * width, 0., LINTEL);
    wall(s, -0.5 * width, 0.5 * width, LINTEL, 3.05);
}

fn casement(s: &mut Scene, w: f32, base: f32) {
    let door = base < 0.1;
    let h = LINTEL - base;
    let z = (base + LINTEL) * 0.5;
    let glass = [0., -0.103, z];
    s.solid(glass, [w + 0.006, 0.014, h + 0.006], GLASS);
    for side in [-1., 1.] {
        let end = side * (w - 0.06) * 0.5;
        s.solid([end, -0.078, z], [0.06, 0.174, h], LINEN);
        s.trim(
            [end + side * 0.06, 0.008, z],
            [0.08, 0.024, h + 0.095],
            LINEN,
        );
        s.trim(
            [end + side * 0.091, 0.017, z],
            [0.018, 0.019, h + 0.106],
            LINEN,
        );
    }
    for (y, depth, end) in [(-0.061, 0.076, 0.064), (-0.132, 0.052, 0.049)] {
        for height in [LINTEL - 0.032, base + 0.032] {
            s.trim([0., y, height], [w - 0.105, depth, 0.064], LINEN);
        }
        let count = if door { 2 } else { 3 };
        let pitch = (w - 0.12) / f32::from(count);
        for i in 0i16..count {
            let x = (f32::from(i) + 0.5) * pitch - (w - 0.12) * 0.5;
            for side in [-1., 1.] {
                s.trim(
                    [x + side * (pitch - end * 0.66) * 0.5, y, z],
                    [end * 0.62, depth, h - 0.108],
                    LINEN,
                );
            }
            s.trim([x, y, 2.073], [pitch - 0.06, depth * 0.82, 0.044], LINEN);
            if door {
                s.trim([x, y, 0.22], [pitch - 0.064, depth, 0.33], DOOR);
                s.trim([x, y, 0.458], [pitch - 0.062, depth, 0.15], LINEN);
                s.trim([x, y, 1.297], [pitch - 0.062, depth * 0.65, 0.025], LINEN);
            } else if base < 1. {
                s.trim(
                    [x, y, (base + 2.10) * 0.5],
                    [pitch - 0.06, depth * 0.6, 0.021],
                    LINEN,
                );
            }
        }
    }
    s.trim(
        [0., 0.014, LINTEL + 0.043],
        [w + 0.171, 0.035, 0.086],
        LINEN,
    );
    s.trim(
        [0., 0.023, LINTEL + 0.075],
        [w + 0.182, 0.032, 0.018],
        LINEN,
    );
    if door {
        s.solid([0., -0.044, 0.245], [w - 0.12, 0.036, 0.468], LINEN);
        s.solid([0., -0.009, 0.031], [w + 0.06, 0.188, 0.036], OAK);
        lever(s, vec3(0.046, -0.018, 1.034));
    } else {
        // A deeper return on either side of the mixer holds geraniums.
        let depth = if base > 1. { 0.178 } else { 0.276 };
        s.solid(
            [0., depth * 0.5 - 0.143, base + 0.012],
            [w + 0.214, depth, 0.034],
            LINEN,
        );
        if base > 1. {
            for sign in [-1., 1.] {
                s.solid(
                    [sign * 0.776, 0.11, base + 0.012],
                    [0.936, 0.15, 0.034],
                    LINEN,
                );
                s.trim(
                    [sign * 0.776, 0.163, base - 0.009],
                    [0.938, 0.041, 0.011],
                    LINEN,
                );
            }
        }
        s.trim([0., 0.013, base - 0.035], [w + 0.106, 0.041, 0.07], LINEN);
        for side in [-1., 1.] {
            let p = vec3(side * (w * 0.5 - 0.082), -0.019, 1.31);
            s.batch.block(p, vec3(0.022, 0.008, 0.073), BRASS);
            rod(s, p, p + Vec3::Y * 0.031, 0.012, BRASS);
            rod(
                s,
                p + Vec3::Y * 0.031,
                p + vec3(0., 0.034, -0.073),
                0.013,
                BRASS,
            );
        }
    }
}

fn lever(s: &mut Scene, p: Vec3) {
    s.batch.block(p, vec3(0.035, 0.012, 0.174), BRASS);
    rod(
        s,
        p + Vec3::Z * 0.047,
        p + vec3(0., 0.062, 0.047),
        0.021,
        BRASS,
    );
    bar(
        s,
        p + vec3(0., 0.062, 0.047),
        p + vec3(0.122, 0.062, 0.047),
        0.019,
        BRASS,
    );
    s.batch
        .sphere(p + vec3(0., 0.005, -0.045), vec3(0.015, 0.009, 0.015), INK);
    s.batch
        .block(p + vec3(0., 0.007, -0.052), vec3(0.007, 0.005, 0.016), INK);
}

fn hall_door(s: &mut Scene) {
    s.trim([0., 0.004, 1.07], [0.993, 0.018, 2.14], INK);
    s.solid([0., 0.017, 1.074], [0.974, 0.024, 2.104], DOOR);
    for side in [-1., 1.] {
        s.trim([side * 0.532, 0.017, 1.10], [0.078, 0.042, 2.20], LINEN);
        s.trim([side * 0.552, 0.035, 1.10], [0.017, 0.025, 2.20], LINEN);
        s.trim(
            [side * 0.425, 0.033, 1.072],
            [0.122, 0.023, 2.106],
            tint(DOOR, 1.08),
        );
    }
    for (z, h) in [
        (0.081, 0.116),
        (0.722, 0.108),
        (1.107, 0.108),
        (2.065, 0.12),
    ] {
        s.trim([0., 0.033, z], [0.737, 0.023, h], tint(DOOR, 1.08));
    }
    s.trim([0., 0.017, 2.167], [1.14, 0.041, 0.082], LINEN);
    s.trim([0., 0.035, 2.206], [1.18, 0.050, 0.026], LINEN);
    s.solid([0., 0.026, 0.013], [0.996, 0.111, 0.026], OAK);
    lever(s, vec3(-0.411, 0.048, 1.002));
    for h in [0.25, 1.83] {
        rod(
            s,
            vec3(0.489, 0.045, h),
            vec3(0.489, 0.045, h + 0.088),
            0.019,
            BRASS,
        );
    }
    s.trim([-0.78, 0.011, 1.004], [0.081, 0.023, 0.081], LINEN);
    s.trim(
        [-0.78, 0.026, 1.004],
        [0.048, 0.013, 0.050],
        tint(LINEN, 0.92),
    );
}

fn radiator(s: &mut Scene, x: f32, w: f32) {
    s.solid([x, 0.077, 0.382], [w, 0.104, 0.452], tint(LINEN, 0.76));
    let count = 27i16;
    for i in -count..=count {
        let step = w / f32::from(2 * count + 1);
        s.trim(
            [x + step * f32::from(i), 0.127, 0.371],
            [step * 0.86, 0.035, 0.417],
            LINEN,
        );
    }
    s.trim([x, 0.102, 0.602], [w + 0.01, 0.088, 0.016], LINEN);
    for dir in [-1., 1.] {
        let pipe = x + dir * (w * 0.5 - 0.058);
        rod(
            s,
            vec3(pipe, 0.051, 0.),
            vec3(pipe, 0.051, 0.193),
            0.019,
            LINEN,
        );
    }
}

// Bunched linen, with a soft return at each selvage.
fn drapes(s: &mut Scene, x: f32, w: f32) {
    let half = w * 0.5 + 0.265;
    bar(
        s,
        vec3(x - half, 0.141, 2.784),
        vec3(x + half, 0.141, 2.784),
        0.023,
        BRASS,
    );
    for sign in [-1., 1.] {
        let end = vec3(x + half * sign, 0.141, 2.784);
        s.batch.sphere(end, Vec3::splat(0.05), BRASS);
        rod(
            s,
            end - Vec3::X * 0.06 * sign,
            end - vec3(0.06 * sign, 0.145, 0.),
            0.015,
            BRASS,
        );
        let center = x + (half - 0.273) * sign;
        asset::on_base(
            s,
            asset::GARDIN_ID,
            vec3(center, 0.171, 0.0653),
            Vec3::ONE,
            Quat::IDENTITY,
        );
    }
}
