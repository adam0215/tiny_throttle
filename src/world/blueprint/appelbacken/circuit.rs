//! An abandoned kart club in the floodplain. Its start straight and timing
//! hut orient the pilot at speed without adding artificial freestyle gates.
use super::*;

pub(super) const PAVING: f32 = 0.05;
const ASPHALT: Paint = [0.31, 0.298, 0.282, 20.];
const CHALK: Paint = [0.81, 0.777, 0.68, 6.];
const RED: Paint = [0.665, 0.27, 0.19, 6.];

pub(super) fn build(s: &mut Scene) {
    // Smooth tangents at all joins. The fast westbound return tightens into
    // an open figure of eight with an unobstructed infield for recovery.
    let route = [
        ((-156., -90.), (-47., -90.), (9., -90.), 11),
        ((68., -90.), (78., -161.), (9., -161.), 21),
        ((-36., -161.), (-20., -120.), (-74., -120.), 14),
        ((-116., -120.), (-116., -175.), (-59., -175.), 13),
        ((-2., -175.), (67., -199.), (29., -231.), 16),
        ((-9., -263.), (-57., -212.), (-93., -212.), 16),
        ((-129., -212.), (-112., -248.), (-160., -248.), 12),
        ((-208., -248.), (-221., -186.), (-164., -181.), 17),
        ((-107., -176.), (-110., -154.), (-163., -154.), 14),
        ((-216., -154.), (-214., -90.), (-156., -90.), 18),
    ];
    let mut corner = vec2(-156., -90.);
    for (number, ((bx, by), (cx, cy), (dx, dy), steps)) in route.into_iter().enumerate() {
        let start = corner;
        let end = vec2(dx, dy);
        for i in 1_i16..=steps {
            let t = f32::from(i) / f32::from(steps);
            let u = 1. - t;
            let next = start * (u * u * u)
                + vec2(bx, by) * (3. * u * u * t)
                + vec2(cx, cy) * (3. * u * t * t)
                + end * (t * t * t);
            let kerb = match number {
                1 | 3 | 4 | 7 | 9 => -1.,
                2 | 6 | 8 => 1.,
                _ => 0.,
            };
            section(s, corner, next, kerb, i);
            corner = next;
        }
    }
    for i in -4_i16..=4 {
        let x = -43. + f32::from(i) * 9.;
        let y = if i % 2 == 0 { -88.3 } else { -91.7 };
        s.batch.block(
            vec3(x, y, PADDOCK + PAVING + 0.006),
            vec3(0.134, 1.7, 0.01),
            CHALK,
        );
        for side in [-1., 1.] {
            s.batch.block(
                vec3(x - 0.357, y + 0.81 * side, PADDOCK + PAVING + 0.007),
                vec3(0.78, 0.079, 0.009),
                CHALK,
            );
        }
    }
    for i in -7_i16..=7 {
        let y = -90. + 0.46 * f32::from(i);
        let x = if i % 2 == 0 { -2. } else { -2.46 };
        s.batch.block(
            vec3(x, y, PADDOCK + PAVING + 0.007),
            vec3(0.46, 0.46, 0.014),
            CHALK,
        );
    }
    for (x, y, count, turn) in [
        (31., -85., 13, -0.5),
        (-85., -112., 17, 0.37),
        (-139., -173., 9, 0.13),
        (16., -239., 12, 0.25),
        (-158., -100., 12, 0.21),
        (-52., -166., 8, 0.14),
    ] {
        let along = Quat::from_rotation_z(turn) * Vec3::X;
        for i in 0_i16..count {
            let base = earth(x, y) + along * (0.734 * f32::from(i));
            s.pillar(
                base + 0.305 * Vec3::Z,
                vec3(0.744, 0.744, 0.61),
                Quat::IDENTITY,
                RUBBER,
            );
            for j in 0_i16..3 {
                let colour = if (i / 3) % 2 == 0 { RUBBER } else { CHALK };
                s.batch.cylinder(
                    base + Vec3::Z * (0.11 + 0.21 * f32::from(j)),
                    vec3(0.751, 0.751, 0.193),
                    Quat::IDENTITY,
                    colour,
                );
            }
            s.batch.cylinder(
                base + Vec3::Z * 0.624,
                vec3(0.412, 0.412, 0.009),
                Quat::IDENTITY,
                RUBBER,
            );
        }
    }
    timing(s, vec3(-15., -102., PADDOCK));
}

fn section(s: &mut Scene, a: Vec2, b: Vec2, kerb: f32, index: i16) {
    let len = a.distance(b);
    let at = ((a + b) * 0.5).extend(PADDOCK + PAVING);
    let q = Quat::from_rotation_z((b - a).to_angle());
    let along = q * Vec3::X;
    let across = q * Vec3::Y;
    // Alternate the top by a millimetre where the rolled joints overlap.
    let offset = f32::from(index % 2) * 0.001;
    s.obb(
        at - Vec3::Z * (0.082 + offset),
        vec3(len + 1.18, 7.5, 0.164),
        q,
        ASPHALT,
    );
    for side in [-1., 1.] {
        s.batch.oriented(
            at + across * (side * 3.32) + 0.006 * Vec3::Z,
            vec3(len * 0.96, 0.082, 0.01),
            q,
            CHALK,
        );
    }
    if kerb != 0. {
        for sign in [-1., 1.] {
            let p = at + across * (kerb * 3.68) + along * (len * 0.25 * sign);
            s.obb(
                p,
                vec3(len * 0.5, 0.493, 0.102),
                q,
                if sign < 0. { RED } else { CHALK },
            );
        }
    }
}

fn timing(s: &mut Scene, p: Vec3) {
    for x in [-2.46, 2.46] {
        for y in [-1.62, 1.62] {
            s.solid((p + vec3(x, y, 1.67)).into(), [0.18, 0.18, 3.34], TAR);
            beam(
                s,
                p + vec3(x, y, 2.34),
                p + vec3(0.64 * x, y, 3.26),
                0.128,
                TAR,
            );
        }
    }
    s.solid((p + Vec3::Z * 3.79).into(), [5.41, 3.73, 1.21], SAGE);
    s.solid((p + Vec3::Z * 5.01).into(), [5.31, 3.61, 1.23], GLASS);
    for y in [-1.79, 1.79] {
        for i in -2_i16..=2 {
            s.batch.block(
                p + vec3(f32::from(i) * 1.31, y, 4.99),
                vec3(0.083, 0.121, 1.31),
                LINSEED,
            );
        }
        let foot = p + vec3(-2.87, y * 0.51, 0.087);
        beam(s, foot - Vec3::X * 3.34, foot + Vec3::Z * 3.22, 0.18, TAR);
    }
    for i in 0_i16..16 {
        let t = f32::from(i) / 16.;
        s.solid(
            (p + vec3(-6.19 + t * 3.35, 0., 0.152 + t * 3.15)).into(),
            [0.278, 1.83, 0.128],
            SILVER,
        );
    }
    s.obb(
        p + Vec3::Z * 5.67,
        vec3(6.32, 4.81, 0.255),
        Quat::from_rotation_x(0.061),
        ZINC,
    );
    // Finish lights tucked under a cantilevered beam. The boxes are unlit.
    s.solid((p + vec3(0., 7.32, 4.17)).into(), [0.32, 12.52, 0.31], TAR);
    s.truss(p + vec3(0., 7.32, 4.58), Vec3::Y, 12.52, 18, TAR);
    s.solid((p + vec3(0., 12., 3.73)).into(), [0.4, 3.26, 0.68], RUBBER);
    for i in -2_i16..=2 {
        s.batch.cylinder(
            p + vec3(-0.2, 12. + f32::from(i) * 0.59, 3.71),
            vec3(0.435, 0.435, 0.18),
            Quat::from_rotation_y(FRAC_PI_2),
            [0.36, 0.047, 0.03, 15.],
        );
    }
}
