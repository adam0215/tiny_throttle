//! Attic windows cut the long farmhouse roof line. The cart shed has
//! exposed rafters, folded seams and a vented loft above the open bay.
use super::*;

pub(super) fn house(s: &mut Scene, p: Vec3) {
    for (x, side) in [(-3.52, 1.), (3.52, 1.), (-1.48, -1.)] {
        dormer(s, p + Vec3::X * x, side);
    }
    for side in [-1., 1.] {
        for span in -9_i16..=9 {
            let at = p + vec3(f32::from(span) * 0.763, 4.479 * side, 5.51);
            let tail = at + vec3(0., 0.478 * side, -0.287);
            beam(s, at, tail, 0.118, LINSEED);
            s.batch.cylinder(
                tail,
                vec3(0.134, 0.134, 0.119),
                Quat::from_rotation_y(FRAC_PI_2),
                LINSEED,
            );
        }
        let down = p + vec3(side * 6.62, 4.59, 0.);
        for z in [0.59, 2.88, 5.01] {
            s.batch.cylinder(
                down + Vec3::Z * z,
                vec3(0.121, 0.121, 0.053),
                Quat::IDENTITY,
                ZINC,
            );
        }
        rod(
            s,
            down + Vec3::Z * 0.2,
            down + vec3(0., 0.317, 0.062),
            0.108,
            TAR,
        );
        s.batch.block(
            down + vec3(0., 0.526, 0.03),
            vec3(0.338, 0.762, 0.086),
            PLINTH,
        );
    }
}

fn dormer(s: &mut Scene, p: Vec3, side: f32) {
    let n = Vec3::Y * side;
    let face = p + n * 3.294;
    let roof = Quat::from_rotation_z(FRAC_PI_2);
    let wood = tint(OCHRE, 0.946);
    s.batch.gable(
        face - n * 0.061 + Vec3::Z * 8.15,
        vec3(0.146, 1.936, 0.612),
        roof,
        wood,
    );
    s.solid(
        (face - n * 0.093 + Vec3::Z * 6.686).into(),
        [1.932, 0.18, 0.272],
        wood,
    );
    s.solid(
        (face - n * 0.093 + Vec3::Z * 7.849).into(),
        [1.932, 0.18, 0.11],
        wood,
    );
    asset::sash(s, face + Vec3::Z * 7.308, n, 1.148, 0.988);
    for end in [-1., 1.] {
        let q = Quat::from_rotation_y(end * 0.56);
        s.solid(
            (face - n * 0.093 + vec3(end * 0.765, 0., 7.313)).into(),
            [0.381, 0.18, 0.988],
            wood,
        );
        s.solid(
            (p + n * 2.174 + vec3(end * 0.889, 0., 7.244)).into(),
            [0.141, 2.153, 1.231],
            wood,
        );
        s.batch.block(
            face + vec3(end * 0.922, 0., 7.254),
            vec3(0.094, 0.104, 1.298),
            LINSEED,
        );
        let at = p + n * 1.961 + vec3(end * 0.585, 0., 8.132);
        s.obb(at, vec3(1.397, 3.346, 0.116), q, TERRACOTTA);
        s.batch.oriented(
            at + n * 1.674 - Vec3::Z * 0.054,
            vec3(1.42, 0.085, 0.182),
            q,
            LINSEED,
        );
        let tie = face + n * 0.084 + vec3(end * 0.932, 0., 7.877);
        beam(s, tie, tie - vec3(end * 0.483, 0., -0.017), 0.09, LINSEED);
        beam(s, tie, tie + vec3(0., side * 0.253, -0.182), 0.067, LINSEED);
        for i in 0_i16..3 {
            let rail = face + n * 0.029 + vec3(end * (0.667 + 0.098 * f32::from(i)), 0., 7.301);
            s.batch.block(rail, vec3(0.029, 0.028, 0.914), OCHRE);
        }
    }
    s.batch.cylinder(
        p + n * 1.961 + Vec3::Z * 8.522,
        vec3(0.164, 0.164, 3.418),
        Quat::from_rotation_x(FRAC_PI_2),
        tint(TERRACOTTA, 0.833),
    );
    s.batch.block(
        face + n * 0.047 + Vec3::Z * 7.88,
        vec3(1.87, 0.098, 0.073),
        LINSEED,
    );
    for end in [-1., 1.] {
        beam(
            s,
            face + n * 0.074 + Vec3::Z * 8.356,
            face + n * 0.074 + vec3(end * 0.388, 0., 7.886),
            0.061,
            LINSEED,
        );
    }
}

pub(super) fn garage(s: &mut Scene, p: Vec3) {
    let steel = tint(IRON, 1.677);
    rod(
        s,
        p + vec3(0., -4.39, 5.86),
        p + vec3(0., 4.39, 5.86),
        0.221,
        steel,
    );
    for side in [-1., 1.] {
        let slope = Quat::from_rotation_y(side * 0.33);
        let roof = p + vec3(3.26 * side, 0., 4.68);
        for i in -7_i16..=7 {
            let seam = roof + slope * vec3(0., f32::from(i) * 0.572, 0.107);
            s.batch
                .oriented(seam, vec3(6.96, 0.033, 0.062), slope, steel);
        }
        for y in [-4.298, 4.298] {
            s.batch.oriented(
                roof + vec3(0., y, -0.069),
                vec3(6.93, 0.129, 0.272),
                slope,
                LINSEED,
            );
            let soffit = p + vec3(side * 5.96, y, 3.737);
            beam(
                s,
                soffit,
                soffit + vec3(-side * 0.497, 0., 0.694),
                0.118,
                SILVER,
            );
        }
        let drain = p + vec3(6.59 * side, 0., 3.515);
        rod(
            s,
            drain - 4.33 * Vec3::Y,
            drain + 4.33 * Vec3::Y,
            0.167,
            ZINC,
        );
        let joint = drain - 3.49 * Vec3::Y;
        let shoe = p + vec3(6.17 * side, -3.49, 0.198);
        let top = shoe + 3.031 * Vec3::Z;
        rod(s, joint, top, 0.113, IRON);
        rod(s, top, shoe, 0.113, IRON);
        rod(s, shoe, shoe + vec3(0., -0.385, -0.117), 0.122, IRON);
        // Shuttered attic vents on both gables. Slats tilt down, with a
        // recessed lining behind them so the opening reads from below.
        let vent = p + vec3(0., 3.956 * side, 4.49);
        s.batch.block(vent, vec3(1.128, 0.064, 0.564), TAR);
        for x in [-0.604, 0.604] {
            s.batch
                .block(vent + vec3(x, 0., 0.), vec3(0.071, 0.157, 0.733), SILVER);
        }
        for i in -2_i16..=2 {
            s.batch.oriented(
                vent + vec3(0., 0.061 * side, 0.118 * f32::from(i)),
                vec3(1.126, 0.149, 0.042),
                Quat::from_rotation_x(-side * 0.649),
                OXBLOOD,
            );
        }
        for z in [-0.334, 0.334] {
            s.batch
                .block(vent + vec3(0., 0., z), vec3(1.327, 0.184, 0.073), LINSEED);
        }
        // Opposing braces leave the full height of the cart bay open.
        let mount = p + vec3(side * 5.895, 4.014, 3.599);
        beam(
            s,
            mount,
            mount + vec3(-1.167 * side, 0., 0.548),
            0.107,
            TIMBER,
        );
    }
    let flue = p + vec3(-3.77, -1.337, 4.509);
    s.batch.oriented(
        flue,
        vec3(0.728, 0.644, 0.199),
        Quat::from_rotation_y(-0.33),
        TAR,
    );
    s.pillar(
        flue + Vec3::Z * 0.821,
        vec3(0.237, 0.237, 1.822),
        Quat::IDENTITY,
        ZINC,
    );
    for z in [0.213, 1.499] {
        s.batch.cylinder(
            flue + Vec3::Z * z,
            vec3(0.284, 0.284, 0.073),
            Quat::IDENTITY,
            IRON,
        );
    }
    for x in [-0.11, 0.11] {
        rod(
            s,
            flue + vec3(x, 0., 1.677),
            flue + vec3(x, 0., 1.84),
            0.019,
            TAR,
        );
    }
    s.batch.cylinder(
        flue + Vec3::Z * 1.844,
        vec3(0.367, 0.367, 0.048),
        Quat::IDENTITY,
        IRON,
    );
}
