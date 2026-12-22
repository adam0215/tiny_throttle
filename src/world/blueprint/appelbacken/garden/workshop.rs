//! Drive-through tractor bay and a workbench sheltered by the western wall.
use super::*;

pub(super) fn build(s: &mut Scene, p: Vec3) {
    let rear = p - Vec3::Y * 3.76;
    for (x, span, z, h) in [
        (-2.70, 6.60, 1.84, 3.68),
        (5.49, 1.02, 1.84, 3.68),
        (2.79, 4.38, 3.42, 0.52),
    ] {
        s.solid((rear + vec3(x, 0., z)).into(), [span, 0.19, h], FALU);
    }
    shutter(s, rear);
    workbench(s, rear + vec3(-2.87, 0.573, 0.));
    supplies(s, rear + vec3(-0.41, 0.91, 0.069));
    for x in [-3.1, 2.79] {
        let ridge = p + vec3(x, -0.41, 3.483);
        for span in [-1.22, 1.22] {
            let tip = ridge + Vec3::Y * span;
            rod(s, tip, tip + Vec3::Z * 1.262, 0.018, TAR);
        }
        s.solid(ridge.into(), [0.229, 2.613, 0.116], ZINC);
        let warm = [1., 0.884, 0.687, 2.];
        for offset in [-0.054, 0.054] {
            let tube = ridge + vec3(offset, 0., -0.059);
            rod(s, tube - Vec3::Y * 1.21, tube + Vec3::Y * 1.21, 0.046, warm);
        }
    }
}

fn shutter(s: &mut Scene, rear: Vec3) {
    for x in [0.53, 5.05] {
        s.batch.block(
            rear + vec3(x, 0., 1.564),
            vec3(0.167, 0.297, 3.128),
            LINSEED,
        );
        s.batch.block(
            rear + vec3(x, 0.172, 1.564),
            vec3(0.092, 0.054, 3.128),
            IRON,
        );
        s.batch
            .block(rear + vec3(x, 0.243, 3.21), vec3(0.054, 0.416, 0.362), IRON);
    }
    let drum = rear + vec3(2.79, 0.238, 3.22);
    let sideways = Quat::from_rotation_y(FRAC_PI_2);
    s.pillar(drum, vec3(0.326, 0.326, 4.423), sideways, ZINC);
    for dx in [-1.62, -0.417, 1.84] {
        s.batch.cylinder(
            drum + Vec3::X * dx,
            vec3(0.342, 0.342, 0.045),
            sideways,
            IRON,
        );
    }
    s.solid(
        (drum - vec3(0., 0.154, 0.322)).into(),
        [4.32, 0.052, 0.613],
        tint(SAGE, 0.84),
    );
    for n in 0..7_i16 {
        let rib = drum - vec3(0., 0.151, 0.169 + f32::from(n) * 0.0731);
        s.batch.block(rib, vec3(4.32, 0.071, 0.024), SAGE);
    }
    s.batch.block(
        drum - vec3(0., 0.151, 0.639),
        vec3(4.32, 0.072, 0.048),
        RUBBER,
    );
}

fn workbench(s: &mut Scene, p: Vec3) {
    let birch = [0.649, 0.47, 0.267, 17.];
    let enamel = [0.184, 0.333, 0.372, 19.];
    let board = p + vec3(0., -0.304, 1.718);
    s.solid((p + Vec3::Z * 0.539).into(), [3.51, 0.782, 0.941], enamel);
    s.batch
        .block(p + Vec3::Z * 0.964, vec3(3.622, 0.877, 0.138), birch);
    s.batch
        .block(board, vec3(3.517, 0.081, 1.269), tint(TIMBER, 1.127));
    for h in [-0.484, 0.021, 0.484] {
        s.batch
            .block(board + vec3(0., 0.057, h), vec3(3.524, 0.059, 0.076), IRON);
    }
    // Drawers are deliberately unequal. The narrower top one is left ajar.
    for (x, width) in [(-1.11, 1.17), (-0.014, 0.932), (1.09, 1.172)] {
        for (z, height) in [(0.287, 0.301), (0.569, 0.191), (0.787, 0.15)] {
            let open = if x < -1. && z > 0.7 { 0.165 } else { 0. };
            let front = p + vec3(x, 0.412 + open, z);
            if open > 0. {
                s.batch
                    .block(front - Vec3::Y * 0.084, vec3(width, 0.191, 0.135), IRON);
            }
            s.batch.block(
                front,
                vec3(width, 0.058, height),
                tint(enamel, 1.21 - z * 0.347),
            );
            s.batch.block(
                front + vec3(0., 0.065, 0.021),
                vec3(0.373, 0.089, 0.029),
                ZINC,
            );
        }
    }

    let rack = board + vec3(-1.399, 0.114, 0.392);
    for i in 0..7_i16 {
        let span = 0.371 - f32::from(i) * 0.0229;
        let hook = rack + Vec3::X * (f32::from(i) * 0.131);
        let jaw = hook + vec3(0.067, 0., -span);
        rod(
            s,
            hook - Vec3::Y * 0.079,
            hook + Vec3::Y * 0.063,
            0.021,
            IRON,
        );
        rod(s, hook, jaw, 0.027, ZINC);
        for sign in [-1., 1.] {
            beam(s, jaw, jaw + vec3(0.032 * sign, 0., -0.034), 0.024, ZINC);
        }
    }

    // Narrow-necked tins left in a mismatched row in front of the rack.
    for (x, y, h, coat) in [
        (-0.943, 0.021, 0.226, SAGE),
        (-1.133, -0.078, 0.172, FALU),
        (-0.771, -0.048, 0.196, OCHRE),
    ] {
        let at = p + vec3(x, y, 1.035);
        for (z, r, depth, finish) in [
            (h * 0.5, 0.122, h, coat),
            (h * 0.589, 0.124, 0.057, LINSEED),
            (h, 0.073, 0.048, ZINC),
            (h + 0.028, 0.069, 0.027, TAR),
        ] {
            s.batch
                .cylinder(at + Vec3::Z * z, vec3(r, r, depth), Quat::IDENTITY, finish);
        }
    }

    let vice = p + vec3(1.34, 0.204, 1.124);
    s.batch.block(vice, vec3(0.312, 0.398, 0.184), FALU);
    for sign in [-1., 1.] {
        s.batch.block(
            vice + vec3(0., sign * 0.131, 0.092),
            vec3(0.201, 0.062, 0.133),
            IRON,
        );
    }
    rod(s, vice, vice + Vec3::Y * 0.262, 0.051, ZINC);
    rod(
        s,
        vice + vec3(-0.109, 0.261, -0.096),
        vice + vec3(0.094, 0.261, 0.082),
        0.016,
        ZINC,
    );
}

fn supplies(s: &mut Scene, foot: Vec3) {
    let blue = [0.136, 0.302, 0.449, 19.];
    let center = foot + Vec3::Z * 0.444;
    s.pillar(center, vec3(0.579, 0.579, 0.888), Quat::IDENTITY, blue);
    for dz in [-0.431, -0.154, 0.154, 0.431] {
        s.batch.cylinder(
            center + Vec3::Z * dz,
            vec3(0.607, 0.607, 0.038),
            Quat::IDENTITY,
            tint(blue, 1.213),
        );
    }
    s.batch
        .cylinder(center, vec3(0.58, 0.58, 0.253), Quat::IDENTITY, LINSEED);
    let tap = foot + vec3(0.12, -0.122, 0.89);
    let spout = tap + Vec3::Z * 0.339;
    rod(s, tap, spout, 0.061, ZINC);
    rod(s, spout, spout + Vec3::Y * 0.27, 0.037, TAR);
    let rim = spout + vec3(0.09, -0.091, 0.023);
    rod(s, spout, rim, 0.021, FALU);
    rod(s, rim, rim + Vec3::Z * 0.079, 0.033, RUBBER);
}
