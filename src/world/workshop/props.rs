//! Bench parts share the aircraft builder's millimetres, bevels and lofts.
//! Paint classes 10 and up belong to the bench, below 10 to the aircraft.
use super::{
    airframe::{I, Z},
    forms::{Builder, Finish, radial},
    model::Model,
};
use glam::{Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

#[path = "details.rs"]
mod details;
use details::{Print, cap_screw, coil, sticker};

pub(in crate::world) const PAD_MM: f32 = 3.;
const OAK: Finish = [0.78, 0.54, 0.335, 10.];
const MAT: Finish = [0.18, 0.39, 0.44, 11.];
const STEEL: Finish = [0.71, 0.74, 0.76, 12.];
const BRASS: Finish = [0.9, 0.65, 0.28, 12.];
const GRAPHITE: Finish = [0.20, 0.23, 0.25, 12.];
const RUBBER: Finish = [0.075, 0.079, 0.085, 13.];
const INK: Finish = [0.12, 0.16, 0.19, 13.];
const PETROL: Finish = [0.12, 0.32, 0.34, 13.];
const CREAM: Finish = [0.85, 0.83, 0.72, 13.];
const RED: Finish = [0.76, 0.085, 0.095, 13.];
const ORANGE: Finish = [0.99, 0.41, 0.037, 13.];
const SHADE: Finish = [0.107, 0.093, 0.086, 14.];
const JACKET: Finish = [0.101, 0.109, 0.121, 25.];
const NICKEL: Finish = [0.38, 0.359, 0.35, 12.];
const GLOW: Finish = [1., 0.88, 0.68, 15.];
const BACKDROP: Finish = [1., 1., 1., 17.];
const LABEL: Finish = [0.89, 0.89, 0.83, 19.];
const RIBBED: Finish = [0.195, 0.25, 0.26, 20.];

pub(in crate::world) fn garage() -> Model {
    let mut b = Builder::default();
    // Top surface at zero. The front edge and cabinet are visible at entry.
    b.slab(vec3(0., 15., -21.), I, vec3(1740., 840., 42.), 9., OAK);
    b.slab(vec3(0., 255., -257.), I, vec3(1610., 89., 423.), 5., INK);
    b.slab(vec3(0., -333., -76.), I, vec3(1630., 61., 68.), 5., OAK);
    b.slab(vec3(0., 172., -698.), I, vec3(1330., 73., 58.), 5., OAK);
    let front = Quat::from_rotation_x(FRAC_PI_2);
    for side in [-1., 1.] {
        let x = side * 623.;
        b.slab(vec3(x, 10., -450.), I, vec3(382., 712., 816.), 8., INK);
        for size in [-1., 1.] {
            b.slab(
                vec3(x + 185. * size, -348., -451.),
                I,
                vec3(10., 23., 802.),
                2.,
                GRAPHITE,
            );
        }
        let mut top = -57.;
        for (i, h) in [84., 84., 84., 116., 116., 127., 141.]
            .into_iter()
            .enumerate()
        {
            let z = top - h * 0.5;
            let paint = [0.185 + 0.013 * (i as f32).sin(), 0.255, 0.245, 24.];
            b.slab(vec3(x, -357., z), front, vec3(351., h - 6., 15.), 3., paint);
            b.slab(
                vec3(x, -366., z + 6.),
                front,
                vec3(114., 24., 2.8),
                3.,
                RUBBER,
            );
            b.slab(
                vec3(x, -377., z + 12.),
                front,
                vec3(126., 8., 27.),
                2.,
                GRAPHITE,
            );
            b.slab(
                vec3(x, -389., z + 6.),
                front,
                vec3(125., 14., 3.),
                1.,
                STEEL,
            );
            for s in [-1., 1.] {
                cap_screw(&mut b, vec3(x + 54. * s, -391., z + 6.), front, 2.);
            }
            if i % 3 != 2 {
                b.slab(
                    vec3(x - 118., -365., z + 5.),
                    front,
                    vec3(71., 23., 3.),
                    2.,
                    GRAPHITE,
                );
                b.slab(
                    vec3(x - 118., -366.7, z + 5.),
                    front,
                    vec3(61., 15., 0.6),
                    0.3,
                    LABEL,
                );
            }
            top -= h;
        }
    }
    b.slab(vec3(95., 0., 1.5), I, vec3(730., 370., PAD_MM), 10., MAT);

    // Parallax against the physical bench and its lamp. The far wall
    // continues into the dark wings when the window is unusually wide.
    b.slab(
        vec3(0., 1766., 0.),
        I,
        vec3(17400., 12., 8000.),
        1.,
        BACKDROP,
    );
    lamp(&mut b);
    b.mesh
}

fn lamp(b: &mut Builder) {
    // Counterbalanced lamp with two parallel arms, visible hinge pins and cord.
    let a = vec3(673., 265., 47.);
    let elbow = vec3(780., 266., 406.);
    let wrist = vec3(393., 73., 574.);
    let face = vec3(311., 57., 455.);
    let cross = Quat::from_rotation_x(FRAC_PI_2);
    b.disc(vec3(673., 265., 10.), I, 92., 20., SHADE);
    b.disc(vec3(673., 265., 30.), I, 27., 35., BRASS);
    for p in [a, elbow, wrist] {
        b.disc(p, cross, 23., 41., SHADE);
        b.disc(p - Vec3::Y * 22., cross, 12., 5., BRASS);
        b.turn(p - Vec3::Y * 26., cross, 6., 6., 6, GRAPHITE);
    }
    for (p, q) in [(a, elbow), (elbow, wrist)] {
        let dir = (q - p).normalize();
        let d = dir.cross(Vec3::Y).normalize();
        for sign in [-1., 1.] {
            b.rod(p + d * sign * 13., q + d * sign * 13., 6., SHADE);
        }
        let start = p + dir * 56. - Vec3::Y * 14.;
        let end = p + dir * 182. - Vec3::Y * 14.;
        b.rod(start - dir * 5., end + dir * 6., 1.8, GRAPHITE);
        coil(b, start, end, 5.6, 1.08, 32);
        for pin in [start, end] {
            b.disc(pin, cross, 5.8, 19., BRASS);
            cap_screw(b, pin - Vec3::Y * 10., cross, 3.8);
        }
    }
    b.hose(
        [
            wrist + Z * 10.,
            wrist + Z * 86.,
            elbow + Z * 11.,
            elbow + Vec3::X * 16.,
        ],
        2.65,
        RUBBER,
    );
    b.hose(
        [
            elbow + Vec3::X * 16.,
            elbow + vec3(43., 0., -23.),
            a + vec3(61., 17., 19.),
            a,
        ],
        2.65,
        RUBBER,
    );
    b.hose(
        [
            a,
            vec3(568., 179., -25.),
            vec3(699., 348., 0.),
            vec3(625., 446., 0.),
        ],
        3.2,
        RUBBER,
    );
    let q = Quat::from_rotation_arc(Z, (wrist - face).normalize());
    let up = q * Z;
    b.disc(wrist - up * 29., q, 37., 64., SHADE);
    b.disc(wrist - up * 54., q, 40., 17., BRASS);
    b.loft(72, 16, SHADE, |i, j| {
        let d = radial(i, 72);
        let t = f32::from(j) / 16.;
        let r = 100. - 54. * t * t;
        let slope = 108. * t / 90.;
        (
            face + q * (d * r + Z * (90. * t)),
            q * (d + Z * slope).normalize(),
        )
    });
    for i in 0..22u16 {
        let d = radial(i, 22);
        let vent = face + q * (d * 37. + Z * 105.);
        b.turn(
            vent,
            q * Quat::from_rotation_arc(Z, d),
            3.7,
            1.8,
            10,
            RUBBER,
        );
    }
    b.disc(face + up * 85., q, 49., 5., SHADE);
    b.ring(face + up * 7., q, 100.8, 95., 3., SHADE);
    b.ring(face, q, 102., 95., 6., BRASS);
    // Pearl bulb reflected in the rolled enamel liner.
    b.loft(72, 10, [1., 0.74, 0.37, 26.], |i, j| {
        let d = radial(72 - i, 72);
        let t = f32::from(j) / 10.;
        let r = 96. - 68. * t * t;
        (
            face + q * (d * r + Z * (74. * t)),
            q * (-d - Z * (1.64 * t)).normalize(),
        )
    });
    b.loft(48, 18, GLOW, |i, j| {
        let d = radial(i, 48);
        let a = FRAC_PI_2 * (f32::from(j) / 9. - 1.);
        let n = d * a.cos() + Z * a.sin();
        (face + up * 30. + q * n * 34., q * n)
    });
    for i in 0..3u16 {
        let t = f32::from(i);
        b.ring(
            face + up * (1. + t * 1.7),
            q,
            102. - t * 0.39,
            98.,
            1.4,
            NICKEL,
        );
    }
}

// Only the loose objects cast onto the worktop. The room and the window
// stay out of the small, high-resolution lamp map.
pub(in crate::world) fn tools() -> Model {
    let mut b = Builder::default();

    // Two charged six-cell packs, heat-shrink lips, straps and XT60s.
    for (origin, angle) in [
        (vec3(-224., -27., PAD_MM), 0.32),
        (vec3(92., 227., 0.), 1.82),
    ] {
        let q = Quat::from_rotation_z(angle);
        let p = |x, y, z| origin + q * vec3(x, y, z);
        b.slab(p(0., 0., 18.5), q, vec3(40., 80., 37.), 5., JACKET);
        for k in 0..6u16 {
            b.slab(
                p(0., 0., f32::from(k) * 5.8 + 3.1),
                q,
                vec3(40.3, 79.6, 5.75),
                4.7,
                JACKET,
            );
        }
        b.slab(p(0., 0., 36.2), q, vec3(38., 76., 1.7), 3., JACKET);
        sticker(&mut b, p(0., -14., 37.12), q, [33., 38.], Print::SixCell);
        for sign in [-1., 1.] {
            b.slab(
                p(sign * 20.14, -12., 16.),
                q,
                vec3(0.65, 46., 27.),
                0.3,
                INK,
            );
            for i in 0..3u16 {
                b.slab(
                    p(sign * 20.55, -28. + f32::from(i) * 6., 18.),
                    q * Quat::from_rotation_x(0.38),
                    vec3(0.41, 3., 15.),
                    0.14,
                    if i == 0 { RED } else { STEEL },
                );
            }
        }
        b.slab(p(0., 15., 38.1), q, vec3(42., 18., 4.), 0.6, RIBBED);
        for y in [10., 20.] {
            b.slab(p(0., y, 40.34), q, vec3(38., 1., 0.6), 0.2, GRAPHITE);
        }
        b.slab(p(0., 15., 40.55), q, vec3(21., 5., 0.4), 0.16, RED);

        b.slab(p(0., 16., 18.5), q, vec3(41., 12., 39.), 2., RIBBED);
        for (x, c) in [(-3., RUBBER), (3., RED)] {
            b.hose(
                [
                    p(x, 37., 26.),
                    p(x, 78., 31.),
                    p(58. + x, 70., 16.),
                    p(56. + x, 30., 4.),
                ],
                2.35,
                c,
            );
        }
        b.slab(p(56., 22., 5.), q, vec3(14., 21., 10.), 1.8, ORANGE);
        b.slab(p(56., 27., 5.), q, vec3(15., 7., 11.), 1.5, RUBBER);
        for x in [52.7, 59.3] {
            let t = q * Quat::from_rotation_x(FRAC_PI_2);
            b.disc(p(x, 11.3, 5.), t, 2.52, 0.8, BRASS);
            b.disc(p(x, 10.8, 5.), t, 1.64, 0.45, RUBBER);
        }
        for i in 0..5u16 {
            let x = f32::from(i) * 1.8 - 4.;
            b.hose(
                [
                    p(x, 40., 17.),
                    p(x, 60., 3.),
                    p(x - 16., 54., 3.),
                    p(x - 28., 43., 4.),
                ],
                0.72,
                if i == 0 { RED } else { RUBBER },
            );
        }
        b.slab(p(-28., 41., 4.), q, vec3(12., 9., 8.), 0.75, CREAM);
    }
    // Loose propellers, zip ties and driver.
    propeller(&mut b, vec3(373., -105., PAD_MM + 3.), 0.2, 0.75, RED);
    propeller(&mut b, vec3(391., -99., PAD_MM + 10.), 0.66, 0.75, GRAPHITE);
    driver(
        &mut b,
        vec3(-11., -144., PAD_MM),
        0.38 + std::f32::consts::PI,
        1.,
    );
    for i in 0..4u16 {
        let q = Quat::from_rotation_z(0.089 * f32::from(i) - 1.34);
        let lock = vec3(
            152. + f32::from(i) * 9.,
            -66. - f32::from(i) * 2.,
            PAD_MM + 1.6,
        );
        b.slab(lock, q, vec3(5., 5., 3.2), 0.6, JACKET);
        b.slab(lock + Z * 1.66, q, vec3(2.4, 2.4, 0.25), 0.1, RUBBER);
        let p = lock + q * Vec3::X * 55. - Z * 0.76;
        b.slab(p, q, vec3(108., 3.3, 1.3), 0.4, JACKET);
        b.slab(p - Z * 0.02, q, vec3(106., 1.9, 1.5), 0.14, RUBBER);
    }
    for (x, y) in [(91., -141.), (106., -137.), (120., -140.), (122., -122.)] {
        let p = vec3(x, y, PAD_MM);
        b.turn(p + Z * 2.7, I, 5.6, 5.4, 6, NICKEL);
        b.ring(p + Z * 5.45, I, 4.6, 3.8, 1.22, STEEL);
        b.ring(p + Z * 5.61, I, 3.83, 2.3, 0.7, [0.05, 0.12, 0.24, 14.]);
        b.disc(p + Z * 5.45, I, 2.32, 0.12, RUBBER);
    }
    b.ring(vec3(-254., 165., PAD_MM + 1.), I, 5., 2.5, 2., BRASS);
    b.hose(
        [
            vec3(-254., 165., PAD_MM + 3.),
            vec3(-261., 278., 36.),
            vec3(-374., 191., 0.),
            vec3(-373., 324., 5.),
        ],
        2.,
        RUBBER,
    );
    details::soldering(&mut b);
    details::reel(&mut b);
    details::tray(&mut b);
    details::meter(&mut b);
    details::mug(&mut b);
    details::connectors(&mut b);
    b.mesh
}

fn driver(b: &mut Builder, origin: Vec3, angle: f32, scale: f32) {
    let q = Quat::from_rotation_z(angle) * Quat::from_rotation_y(FRAC_PI_2);
    let p = |x| origin + (Z * 8. + q * Z * x) * scale;
    for (x, r, len, c) in [
        (-41., 1.46, 63., STEEL),
        (-73., 1.18, 7., GRAPHITE),
        (-10., 4.7, 13., NICKEL),
        (-1., 6.1, 9., STEEL),
        (32., 7.14, 62., JACKET),
        (62., 7.98, 7., NICKEL),
        (68., 7.82, 5., GRAPHITE),
    ] {
        b.turn(p(x), q, r * scale, len * scale, 34, c);
    }
    // Machined collars and two diamond-cut gripping surfaces.
    for x in [0., 1.5, 3., 22., 24., 25.7, 27.1, 60., 62., 64.] {
        b.turn(p(x), q, 8. * scale, 1.33 * scale, 36, STEEL);
    }
    for (x, len, count) in [(5., 15.5, 9u16), (28., 31., 18)] {
        b.loft(96, count * 4, NICKEL, |i, j| {
            let d = radial(i, 96);
            let across = Z.cross(d);
            let u = f32::from(i) * FRAC_PI_2;
            let v = f32::from(j) * FRAC_PI_2;
            let t = f32::from(j) / f32::from(count * 4);
            let h = (u + v).cos() + (u - v).cos();
            let normal = (d + 0.45
                * (across * ((u + v).sin() + (u - v).sin()) + Z * ((u + v).sin() - (u - v).sin())))
            .normalize();
            (
                p(x + len * t) + q * d * (7.58 + 0.17 * h) * scale,
                q * normal,
            )
        });
    }
}
fn propeller(b: &mut Builder, hub: Vec3, angle: f32, size: f32, paint: Finish) {
    b.ring(hub, I, 6. * size, 2.4 * size, 6. * size, paint);
    for k in 0..3u16 {
        let q = Quat::from_rotation_z(angle + f32::from(k) * TAU / 3.);
        b.loft(10, 12, paint, |i, j| {
            let t = f32::from(j) / 12.;
            let a = radial(i, 10);
            let root = vec3(4. + 55. * t, 6. * t * t, 0.);
            let width = (4. + 4.4 * t.sqrt()) * (1. - t.powi(9)).sqrt();
            let tilt = Quat::from_rotation_x(0.48 - 0.31 * t);
            (
                hub + q * (root + tilt * vec3(0., a.x * width, a.y * 0.68)) * size,
                q * tilt * vec3(0., 0.12 * a.x, a.y).normalize(),
            )
        });
    }
}

pub(in crate::world) fn micro() -> Model {
    let mut b = Builder::default();
    let q = Quat::from_rotation_z(0.36);
    let p = |x, y, z| vec3(172., 49., PAD_MM) + q * vec3(x, y, z);
    b.slab(p(0., 0., 3.4), q, vec3(13., 48., 6.8), 1.1, STEEL);
    b.slab(p(0., 0., 3.5), q, vec3(13.5, 43., 7.1), 1.1, CREAM);
    sticker(
        &mut b,
        p(0., -3., 7.14),
        q * Quat::from_rotation_z(FRAC_PI_2),
        [27., 12.7],
        Print::SingleCell,
    );
    for sign in [-1., 1.] {
        for y in [-22., 22.] {
            b.slab(p(sign * 5., y, 3.65), q, vec3(2., 3., 6.9), 0.8, RIBBED);
        }
    }
    for i in 0..13u16 {
        b.slab(
            p(f32::from(i) * 0.84 - 5., -23.8, 3.2),
            q,
            vec3(0.42, 0.74, 4.2),
            0.16,
            GRAPHITE,
        );
    }
    b.slab(p(0., 23., 3.7), q, vec3(12., 4., 6.4), 0.5, INK);
    b.slab(p(0., 14., 7.1), q, vec3(13.4, 8., 0.3), 0.3, PETROL);
    b.slab(p(0., 19., 7.1), q, vec3(13.3, 1.3, 0.3), 0.3, ORANGE);
    for (x, c) in [(-1., RED), (1., RUBBER)] {
        b.hose(
            [
                p(x, 24., 4.),
                p(x, 34., 8.),
                p(-8. + x, 27., 5.),
                p(-12. + x, 32., 3.),
            ],
            0.7,
            c,
        );
    }
    b.slab(p(-12., 35., 3.), q, vec3(6., 8., 4.), 1., CREAM);
    for x in [-13.3, -10.7] {
        let insert = q * Quat::from_rotation_x(-FRAC_PI_2);
        b.disc(p(x, 39.1, 3.), insert, 1.1, 0.5, BRASS);
        b.disc(p(x, 39.4, 3.), insert, 0.67, 0.35, RUBBER);
    }
    driver(&mut b, vec3(306., 121., PAD_MM), -0.032, 0.54);
    propeller(&mut b, vec3(293., -37., PAD_MM + 0.9), 0.32, 0.26, ORANGE);
    propeller(&mut b, vec3(299., -35., PAD_MM + 2.6), 0.91, 0.26, GRAPHITE);
    for (x, y) in [(306., 11.), (315., 16.), (313., 7.), (307., 22.)] {
        let c = vec3(x, y, PAD_MM);
        b.turn(c + Z * 0.66, I, 1.6, 1.3, 10, STEEL);
        b.turn(c + Z * 2.8, I, 0.61, 3.2, 8, GRAPHITE);
    }
    b.mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bench_fittings_have_complete_triangles_and_their_own_finish_range() {
        for model in [garage(), tools(), micro()] {
            assert!(model.indices.len().is_multiple_of(3));
            assert!(
                model
                    .indices
                    .iter()
                    .all(|i| (*i as usize) < model.vertices.len())
            );
            for p in &model.vertices {
                assert!(Vec3::from_array(p.position).is_finite());
                let n = Vec3::from_array(p.normal);
                assert!((n.length_squared() - 1.).abs() < 0.001, "{n}");
                // Tools and aircraft have distinct material namespaces.
                assert!(p.finish[3] >= 10.);
            }
        }
    }
}
