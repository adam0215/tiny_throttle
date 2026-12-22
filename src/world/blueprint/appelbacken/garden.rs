//! The garden is laid out around a gravel walk. The veranda has a clear
//! east–west passage above the handrail, continuing through the orchard gate.
use super::*;

const OCHRE: Paint = [0.83, 0.62, 0.305, 26.];
const LEAF: Paint = [0.29, 0.41, 0.14, 22.];
const HORSE: Paint = [0.77, 0.19, 0.08, 3.];
const PLINTH: Paint = [0.515, 0.49, 0.455, 21.];

pub(super) fn build(s: &mut Scene) {
    house(s);
    garage(s);
    for (a, b) in [
        ((-25., -37.), (-25., -19.)),
        ((-25., -15.), (-25., -11.)),
        ((-25., -11.), (-11., -11.)),
        ((-7., -11.), (4., -11.)),
        ((4., -11.), (4., -15.)),
        ((4., -19.), (4., -37.)),
        ((4., -37.), (-25., -37.)),
    ] {
        pickets(s, earth(a.0, a.1), earth(b.0, b.1));
    }
    flowerbeds(s);
    tractor(s, vec3(15., -16., YARD));
    woodpile(s, vec3(-9., -30.4, YARD));
    basket(s, vec3(-13., 7., YARD));
    basket(s, vec3(-11.72, 7.24, YARD));
}

fn house(s: &mut Scene) {
    let p = vec3(-9., -24., YARD);
    s.solid((p + 2.92 * Vec3::Z).into(), [14., 9., 5.84], OCHRE);
    s.batch
        .block(p + 0.23 * Vec3::Z, vec3(14.24, 9.24, 0.46), PLINTH);
    s.batch
        .block(p + 3.21 * Vec3::Z, vec3(14.13, 9.13, 0.19), LINSEED);
    s.batch.gable(
        p + 7.19 * Vec3::Z,
        vec3(14., 9., 2.74),
        Quat::IDENTITY,
        OCHRE,
    );
    for side in [-1., 1.] {
        let q = Quat::from_rotation_x(-side * 0.547);
        let roof = p + vec3(0., side * 2.51, 7.10);
        s.obb(roof, vec3(15.15, 5.96, 0.20), q, TERRACOTTA);
        s.batch.block(
            p + vec3(0., side * 4.89, 5.49),
            vec3(15.11, 0.13, 0.19),
            LINSEED,
        );
        s.batch.cylinder(
            p + vec3(0., side * 5.037, 5.47),
            vec3(0.13, 0.13, 15.15),
            Quat::from_rotation_y(FRAC_PI_2),
            TAR,
        );
        for end in [-1., 1.] {
            s.batch.oriented(
                roof + end * 7.566 * Vec3::X,
                vec3(0.111, 6., 0.29),
                q,
                LINSEED,
            );
            s.batch.block(
                p + vec3(end * 6.96, side * 4.45, 3.13),
                vec3(0.22, 0.22, 5.39),
                LINSEED,
            );
            let down = p + vec3(end * 6.62, side * 4.59, 2.65);
            s.batch
                .cylinder(down, vec3(0.093, 0.093, 5.24), Quat::IDENTITY, TAR);
            beam(
                s,
                down + Vec3::Z * 2.6,
                down + vec3(0., side * 0.45, 2.81),
                0.09,
                TAR,
            );
        }
        for y in [-2.38, 2.38] {
            for z in [1.71, 4.38] {
                barn::window(s, p + vec3(side * 7.05, y, z), Vec3::X * side, 1.15, 1.55);
            }
        }
        barn::window(
            s,
            p + vec3(side * 7.055, 0., 6.72),
            Vec3::X * side,
            0.88,
            1.13,
        );
        for x in [-5.16, -2.94, 0., 2.94, 5.16] {
            for z in [1.78, 4.38] {
                if side > 0. && x == 0. && z < 3. {
                    continue;
                }
                let frame = p + vec3(x, side * 4.55, z);
                barn::window(s, frame, Vec3::Y * side, 1.15, 1.57);
                if z < 2. && side > 0. && x.abs() > 5. {
                    geraniums(s, frame + vec3(0., 0.133, -0.934));
                }
            }
        }
    }
    s.batch.cylinder(
        p + Vec3::Z * 8.67,
        vec3(0.234, 0.234, 15.17),
        Quat::from_rotation_y(FRAC_PI_2),
        tint(TERRACOTTA, 0.9),
    );
    s.solid(
        (p + vec3(3.12, -0.6, 8.45)).into(),
        [0.92, 0.83, 2.62],
        [0.47, 0.26, 0.17, 18.],
    );
    s.batch
        .block(p + vec3(3.12, -0.6, 9.6), vec3(1.05, 0.96, 0.22), TAR);
    for x in [2.93, 3.33] {
        s.batch.cylinder(
            p + vec3(x, -0.6, 9.84),
            vec3(0.284, 0.284, 0.47),
            Quat::IDENTITY,
            IRON,
        );
    }
    veranda(s, p + vec3(0., 4.51, 0.));
}

const IRON: Paint = [0.21, 0.21, 0.19, 19.];

fn veranda(s: &mut Scene, p: Vec3) {
    s.solid((p + vec3(0., 1.60, 0.22)).into(), [8.6, 3.2, 0.44], SILVER);
    s.batch
        .block(p + vec3(0., 0.07, 1.61), vec3(1.68, 0.134, 2.51), LINSEED);
    s.batch
        .block(p + vec3(0., 0.139, 1.53), vec3(1.46, 0.041, 2.18), SAGE);
    s.batch.cylinder(
        p + vec3(0.18, 0.202, 1.46),
        vec3(0.056, 0.056, 0.167),
        Quat::from_rotation_y(FRAC_PI_2),
        ZINC,
    );
    for side in [-1., 1.] {
        let x = 0.364 * side;
        s.batch
            .block(p + vec3(x, 0.16, 2.03), vec3(0.52, 0.073, 0.674), GLASS);
        for z in [0.79, 1.27] {
            s.batch.block(
                p + vec3(x, 0.16, z),
                vec3(0.512, 0.071, 0.397),
                tint(SAGE, 1.22),
            );
        }
        for dx in [1.29, 4.15] {
            let at = p + vec3(dx * side, 3.07, 1.72);
            s.solid(at.into(), [0.136, 0.136, 2.57], LINSEED);
            for z in [0.54, 2.82] {
                s.batch
                    .block(at.with_z(YARD + z), vec3(0.192, 0.192, 0.189), LINSEED);
            }
            beam(
                s,
                at + Vec3::Z * 0.556,
                at + vec3(0., -0.613, 1.139),
                0.085,
                LINSEED,
            );
        }
        for z in [0.55, 1.29] {
            s.solid(
                (p + vec3(side * 2.7, 3.08, z)).into(),
                [2.86, 0.09, 0.105],
                LINSEED,
            );
        }
        for i in 0_i16..18 {
            s.batch.block(
                p + vec3(side * (1.45 + f32::from(i) * 0.148), 3.08, 0.92),
                vec3(0.055, 0.061, 0.71),
                LINSEED,
            );
        }
    }
    s.obb(
        p + vec3(0., 1.76, 3.108),
        vec3(9.27, 3.68, 0.14),
        Quat::from_rotation_x(-0.15),
        SAGE,
    );
    s.batch
        .block(p + vec3(0., 3.47, 2.829), vec3(9.26, 0.13, 0.17), LINSEED);
    for i in 0_i16..3 {
        let f = f32::from(i);
        s.solid(
            (p + vec3(0., 3.375 + f * 0.35, 0.055 * (3. - f))).into(),
            [2.54, 0.35, 0.11 * (3. - f)],
            SILVER,
        );
    }
}

fn garage(s: &mut Scene) {
    let p = vec3(15., -25., YARD);
    s.solid((p + vec3(0., -3.76, 1.84)).into(), [12., 0.19, 3.68], FALU);
    for side in [-1., 1.] {
        s.solid(
            (p + vec3(6. * side, 0., 1.84)).into(),
            [0.21, 7.72, 3.68],
            FALU,
        );
        for x in [0., 6.] {
            s.solid(
                (p + vec3(x * side, 3.76, 1.84)).into(),
                [0.22, 0.22, 3.68],
                LINSEED,
            );
        }
        for y in [-1.88, 1.88] {
            barn::window(s, p + vec3(6.138 * side, y, 2.07), Vec3::X * side, 1.1, 0.9);
        }
        s.obb(
            p + vec3(3.26 * side, 0., 4.68),
            vec3(6.92, 8.65, 0.172),
            Quat::from_rotation_y(side * 0.33),
            tint(IRON, 1.5),
        );
        s.batch.gable(
            p + vec3(0., 3.75 * side, 4.7),
            vec3(0.21, 12., 2.1),
            Quat::from_rotation_z(FRAC_PI_2),
            FALU,
        );
        s.batch.block(
            p + vec3(0., side * 3.74, 3.63),
            vec3(12.1, 0.31, 0.24),
            LINSEED,
        );
        s.batch.block(
            p + vec3(0., side * 3.78, 4.49),
            vec3(1.19, 0.35, 0.61),
            OXBLOOD,
        );
        if side < 0. {
            for x in [-3.6, -1.6, 1.6, 3.6] {
                s.batch.block(
                    p + vec3(x, side * 3.64, 2.21),
                    vec3(0.14, 0.19, 2.85),
                    TIMBER,
                );
            }
        }
    }
    s.solid((p + Vec3::Z * 0.02).into(), [12., 7.6, 0.08], PLINTH);
}

fn pickets(s: &mut Scene, a: Vec3, b: Vec3) {
    let d = b - a;
    let q = Quat::from_rotation_arc(Vec3::X, d.normalize());
    for z in [0.27, 0.81] {
        s.obb(
            (a + b) * 0.5 + Vec3::Z * z,
            vec3(d.length(), 0.075, 0.082),
            q,
            LINSEED,
        );
    }
    let mut along = 0.;
    let mut i = 0;
    while along < d.length() {
        let foot = a + d.normalize() * along;
        if i % 12 == 0 {
            s.solid(
                (foot + 0.542 * Vec3::Z).into(),
                [0.14, 0.14, 1.135],
                LINSEED,
            );
        } else {
            s.batch.oriented(
                foot + 0.55 * Vec3::Z + q * Vec3::Y * 0.058,
                vec3(0.103, 0.046, 0.96),
                q,
                LINSEED,
            );
        }
        i += 1;
        along += 0.203;
    }
}

fn geraniums(s: &mut Scene, p: Vec3) {
    s.batch.block(p, vec3(1.32, 0.269, 0.19), SAGE);
    for i in 0_i16..7 {
        let flower = p + vec3(-0.55 + f32::from(i) * 0.181, 0.05, 0.167);
        s.batch.crown(flower, vec3(0.269, 0.25, 0.195), LEAF);
        s.batch.crown(
            flower + vec3(0.025, 0.024, 0.083),
            vec3(0.164, 0.119, 0.153),
            [0.94, 0.25, 0.31, 22.],
        );
    }
}

fn flowerbeds(s: &mut Scene) {
    let mut seed = Seed(201);
    for row in 0_i16..3 {
        let at = vec3(-21.95 + 1.78 * f32::from(row), -28., YARD);
        s.solid((at + Vec3::Z * 0.11).into(), [1.3, 5.9, 0.22], TIMBER);
        s.batch
            .block(at + Vec3::Z * 0.219, vec3(1.216, 5.77, 0.047), BARK);
        for i in -6_i16..=6 {
            for side in [-1., 1.] {
                let x = seed.range(0.163, 0.288) * side;
                let height = seed.range(0.22, 0.51);
                let top = at + vec3(x, f32::from(i) * 0.433, 0.21 + height * 0.5);
                s.batch.crown(
                    top,
                    vec3(0.49, 0.421, height),
                    tint(LEAF, seed.range(0.86, 1.22)),
                );
            }
        }
    }
    for _ in 0_i16..26 {
        let x = seed.range(-16., -2.);
        let y = seed.range(-36.7, -35.6);
        let size = seed.range(1.09, 2.49);
        s.batch.crown(
            earth(x, y) + Vec3::Z * 0.52,
            vec3(1.53, 1.35, size),
            tint(LEAF, seed.range(0.89, 1.37)),
        );
    }
}

fn tractor(s: &mut Scene, p: Vec3) {
    s.collider(p + vec3(0., 0., 0.91), vec3(1.18, 3.49, 1.45));
    s.collider(p + vec3(0., -0.69, 2.), vec3(1.39, 1.28, 1.48));
    s.batch
        .block(p + vec3(0., 0., 0.69), vec3(0.87, 3.53, 0.56), IRON);
    s.batch
        .block(p + vec3(0., 0.71, 1.18), vec3(1.08, 1.99, 0.81), HORSE);
    s.batch
        .block(p + vec3(0., 1.69, 1.18), vec3(0.87, 0.13, 0.72), TAR);
    s.batch
        .block(p + vec3(0., -0.69, 1.99), vec3(1.39, 1.29, 1.35), GLASS);
    s.batch
        .block(p + vec3(0., -0.69, 2.73), vec3(1.58, 1.53, 0.146), LINSEED);
    s.batch
        .block(p + vec3(0., -0.69, 1.29), vec3(1.39, 1.41, 0.58), HORSE);
    s.batch.cylinder(
        p + vec3(0.37, 0.665, 2.06),
        vec3(0.095, 0.095, 1.04),
        Quat::IDENTITY,
        IRON,
    );
    for i in -5_i16..=5 {
        s.batch.block(
            p + vec3(0., 1.762, 1.18 + 0.061 * f32::from(i)),
            vec3(0.814, 0.021, 0.023),
            ZINC,
        );
    }
    for side in [-1., 1.] {
        for y in [-1.29, -0.45, -0.105] {
            s.batch
                .block(p + vec3(side * 0.69, y, 2.07), vec3(0.067, 0.107, 1.2), TAR);
        }
        s.batch.block(
            p + vec3(side * 0.9, -1.01, 1.67),
            vec3(0.51, 1.39, 0.12),
            HORSE,
        );
        s.batch.cylinder(
            p + vec3(side * 0.574, 1.48, 1.22),
            vec3(0.218, 0.218, 0.267),
            Quat::from_rotation_x(FRAC_PI_2),
            LINSEED,
        );
        for (y, radius) in [(-1.04, 0.754), (1.224, 0.502)] {
            let center = p + vec3(side * 0.877, y, radius);
            let q = Quat::from_rotation_y(FRAC_PI_2);
            s.pillar(center, vec3(2. * radius, 2. * radius, 0.46), q, RUBBER);
            for (d, depth, paint) in [
                (1.26, 0.48, LINSEED),
                (0.91, 0.493, HORSE),
                (0.39, 0.568, IRON),
            ] {
                s.batch
                    .cylinder(center, vec3(radius * d, radius * d, depth), q, paint);
            }
            for i in 0_i16..21 {
                let angle = TAU * f32::from(i) / 21.;
                let wheel = Quat::from_rotation_x(angle);
                s.batch.oriented(
                    center + wheel * Vec3::Z * radius,
                    vec3(0.448, 0.086, 0.075),
                    wheel * Quat::from_rotation_z(side * 0.32),
                    RUBBER,
                );
            }
        }
    }
}

fn woodpile(s: &mut Scene, p: Vec3) {
    let mut seed = Seed(789);
    s.collider(p + Vec3::Z * 0.558, vec3(4.69, 0.688, 1.107));
    for level in 0_i16..6 {
        for i in -13_i16..=13 {
            let x = f32::from(i) * 0.166 + f32::from(level % 2) * 0.081;
            let at = p + vec3(
                x,
                seed.range(-0.047, 0.047),
                0.085 + f32::from(level) * 0.145,
            );
            let len = seed.range(0.605, 0.701);
            let q = Quat::from_rotation_x(FRAC_PI_2);
            s.batch.cylinder(at, vec3(0.164, 0.164, len), q, BARK);
            s.batch.cylinder(
                at,
                vec3(0.143, 0.143, len + 0.02),
                q,
                tint(STRAW, seed.range(0.82, 1.11)),
            );
        }
    }
    s.batch
        .block(p + Vec3::Z * 0.95, vec3(4.91, 0.85, 0.082), IRON);
}

pub(super) fn basket(s: &mut Scene, p: Vec3) {
    s.collider(p + 0.35 * Vec3::Z, vec3(1.14, 0.94, 0.7));
    s.batch
        .block(p + 0.313 * Vec3::Z, vec3(1.04, 0.84, 0.589), BARK);
    for side in [-1., 1.] {
        for y in [-0.419, 0.419] {
            s.batch.block(
                p + vec3(side * 0.515, y, 0.36),
                vec3(0.094, 0.094, 0.72),
                TIMBER,
            );
        }
        for i in 0_i16..5 {
            let z = 0.126 * f32::from(i) + 0.141;
            s.batch.block(
                p + vec3(side * 0.549, 0., z),
                vec3(0.035, 0.891, 0.1),
                SILVER,
            );
            s.batch.block(
                p + vec3(0., side * 0.445, z),
                vec3(1.084, 0.048, 0.1),
                SILVER,
            );
        }
    }
    let mut seed = Seed(p.x.to_bits().wrapping_add(2243));
    for i in 0_i16..84 {
        let x = f32::from(i % 10) * 0.098 - 0.43;
        let y = f32::from(i / 10) * 0.096 - 0.344;
        let z = seed.range(0.604, 0.694);
        let hue = if i % 3 == 0 {
            [0.79, 0.68, 0.19, 4.]
        } else {
            [0.68, 0.125, 0.062, 4.]
        };
        s.batch.sphere(
            p + vec3(x, y, z),
            vec3(0.101, 0.099, 0.098),
            tint(hue, seed.range(0.88, 1.19)),
        );
    }
}
