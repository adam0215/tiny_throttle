//! Silkscreen panels use the spare shaft coordinates in the bench vertices.
//! UV rectangles are in the 1024-pixel design space of labels.svg.
use super::super::model::Point;
use super::{
    BRASS, Builder, CREAM, GRAPHITE, I, INK, ORANGE, PETROL, Quat, RED, RIBBED, RUBBER, STEEL,
    Vec3, Z, radial, vec3,
};
use std::f32::consts::FRAC_PI_2;

pub(super) enum Print {
    SixCell,
    SingleCell,
    Display,
    Case,
    Solder,
}

pub(super) fn sticker(b: &mut Builder, p: Vec3, q: Quat, [w, h]: [f32; 2], label: Print) {
    let [x, y, width, height] = match label {
        Print::SixCell => [2., 2., 491., 492.],
        Print::SingleCell => [517., 5., 500., 500.],
        Print::Display => [3., 515., 490., 240.],
        Print::Case => [4., 787., 487., 232.],
        Print::Solder => [516., 516., 504., 504.],
    };
    let kind = if matches!(label, Print::Display) {
        22.
    } else {
        21.
    };
    let first = u32::try_from(b.mesh.vertices.len()).unwrap_or_default();
    let mut corner = |u, v| {
        b.mesh.vertices.push(Point {
            position: (p + q * vec3(w * (u - 0.5), h * (v - 0.5), 0.)).into(),
            normal: (q * Z).into(),
            finish: [1., 1., 1., kind],
            rotor: [(x + width * u) / 1024., (y + height * (1. - v)) / 1024., 0.],
        });
    };
    if matches!(label, Print::Solder) {
        corner(0.5, 0.5);
        for i in 0..=48u16 {
            let at = radial(i, 48) * 0.492;
            corner(0.5 + at.x, 0.5 + at.y);
        }
        for i in 1..=48u32 {
            b.mesh.indices.extend([first, first + i, first + i + 1]);
        }
    } else {
        for [u, v] in [[0., 0.], [1., 0.], [1., 1.], [0., 1.]] {
            corner(u, v);
        }
        b.mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
}

pub(super) fn cap_screw(b: &mut Builder, p: Vec3, q: Quat, r: f32) {
    b.turn(p, q, r, 0.44 * r, 12, STEEL);
    b.turn(p + q * Z * (0.223 * r), q, 0.47 * r, 0.03 * r, 6, RUBBER);
}

// An actual round wire, wound around a line. Used for the hot barrel's
// spring cradle, lamp tension springs and the eyelets on the test leads.
pub(super) fn coil(b: &mut Builder, a: Vec3, z: Vec3, r: f32, gauge: f32, turns: u16) {
    let axis = (z - a).normalize();
    let t = axis.any_orthonormal_vector();
    let other = axis.cross(t);
    b.loft(7, turns * 18, STEEL, |i, j| {
        let v = radial(j, 18);
        let away = v.x * t + v.y * other;
        let pos = a.lerp(z, f32::from(j) / f32::from(turns * 18)) + away * r;
        let d = radial(i, 7);
        let n = away * d.x - axis * d.y;
        (pos + gauge * n, n)
    });
}

pub(super) fn soldering(b: &mut Builder) {
    let q = Quat::from_rotation_z(0.19);
    let front = q * Quat::from_rotation_x(FRAC_PI_2);
    let pos = |x, y, z| vec3(-526., 194., 0.) + q * vec3(x, y, z);

    // Rubber stand-offs, aluminium chassis, elastomer bumpers and heat vents.
    for sign in [-1., 1.] {
        for end in [-1., 1.] {
            b.disc(pos(76. * sign, 71. * end, 6.), I, 12., 12., RUBBER);
            cap_screw(b, pos(84. * sign, -103., 64. + end * 41.), front, 3.8);
        }
    }
    b.slab(pos(0., 0., 66.), q, vec3(201., 187., 115.), 9., INK);
    for y in [-89., 85.] {
        b.slab(pos(0., y, 67.), q, vec3(206., 13., 119.), 6., RUBBER);
    }
    for i in 0..15u16 {
        let y = 66. - f32::from(i) * 6.;
        b.slab(pos(0., y, 123.7), q, vec3(142., 3., 1.), 1.4, RUBBER);
        for side in [-1., 1.] {
            b.slab(pos(100.6 * side, y, 69.), q, vec3(1., 3., 61.), 0.4, RUBBER);
        }
    }
    b.slab(
        pos(0., -97., 65.),
        front,
        vec3(190., 102., 9.),
        6.,
        GRAPHITE,
    );
    b.slab(pos(-27., -102., 81.), front, vec3(96., 48., 5.), 6., RUBBER);
    sticker(b, pos(-27., -104.7, 81.), front, [86., 40.], Print::Display);
    sticker(b, pos(-43., -101.7, 32.), front, [47., 21.], Print::Case);

    let knob = pos(55., -105., 77.);
    b.disc(knob, front, 25., 9., RUBBER);
    b.disc(knob + front * Z * 6., front, 21., 8., BRASS);
    b.disc(knob + front * Z * 16., front, 19., 18., RIBBED);
    b.disc(knob + front * Z * 24., front, 18., 2.8, GRAPHITE);
    for i in 0..32u16 {
        let n = radial(i, 32);
        b.turn(knob + front * (n * 19. + Z * 16.), front, 0.72, 15., 6, INK);
        if i % 2 == 0 {
            b.turn(knob + front * (n * 28. - Z * 3.), front, 0.58, 1., 6, CREAM);
        }
    }
    b.slab(
        knob + front * vec3(-3., 12., 25.7),
        front * Quat::from_rotation_z(0.24),
        vec3(1.7, 9., 0.6),
        0.4,
        CREAM,
    );
    b.slab(pos(55., -104., 33.), front, vec3(25., 15., 7.), 2., RUBBER);
    b.slab(
        pos(49., -108., 33.),
        front,
        vec3(3., 7., 1.),
        1.,
        [0.29, 1., 0.72, 15.],
    );

    // Lock ring, plug and soft strain relief.
    for (y, r, l, c) in [
        (-104., 12., 6., RUBBER),
        (-110., 9.6, 8., STEEL),
        (-121., 8.3, 17., INK),
        (-137., 6., 17., RIBBED),
    ] {
        b.turn(pos(0., y, 35.), front, r, l, 16, c);
    }
    for i in 0..5u16 {
        b.turn(
            pos(0., -128. - f32::from(i) * 3., 35.),
            front,
            6.7,
            1.8,
            14,
            RUBBER,
        );
    }
    let a = pos(0., -145., 35.);
    let c = vec3(-741., -88., 7.);
    let end = vec3(-750., 122., 118.);
    b.hose(
        [a, a - q * Vec3::Y * 116., c + vec3(93., -67., 0.), c],
        3.7,
        RUBBER,
    );
    b.hose(
        [c, c + vec3(-77., 47., 0.), end - vec3(12., 60., -30.), end],
        3.7,
        RUBBER,
    );

    let rest = vec3(-739., 262., 0.);
    b.slab(rest + Z * 11., I, vec3(133., 167., 22.), 8., GRAPHITE);
    b.slab(
        rest + vec3(0., -42., 22.),
        I,
        vec3(99., 54., 5.),
        6.,
        RUBBER,
    );
    b.slab(
        rest + vec3(0., -42., 25.),
        I,
        vec3(95., 46., 4.),
        5.,
        [0.77, 0.57, 0.15, 13.],
    );
    let tip = rest + vec3(0., 54., 42.);
    let axis = (end - tip).normalize();
    let turn = Quat::from_rotation_arc(Z, axis);
    b.rod(tip, end, 5.5, STEEL);
    b.rod(tip.lerp(end, 0.51), end, 14., PETROL);
    b.disc(end, turn, 16., 8., RUBBER);
    b.disc(tip.lerp(end, 0.52), turn, 18., 9., INK);
    b.rod(rest + Z * 12., tip + axis * 24., 8., GRAPHITE);
    coil(b, tip, tip + axis * 98., 17., 2.2, 12);
}

pub(super) fn reel(b: &mut Builder) {
    let p = vec3(-334., 116., 0.);
    b.disc(p + Z * 31., I, 35., 54., STEEL);
    coil(b, p + Z * 4.8, p + Z * 57., 35.6, 0.86, 32);
    for z in [2., 60.] {
        b.disc(p + Z * z, I, 45.5, 4., PETROL);
        b.ring(p + Z * z, I, 46., 44., 5., INK);
    }
    sticker(b, p + Z * 62.1, I, [82., 82.], Print::Solder);
    b.ring(p + Z * 63., I, 15., 9., 5., PETROL);
    b.disc(p + Z * 63., I, 9., 2., RUBBER);
    b.hose(
        [
            p + vec3(34., -4., 17.),
            p + vec3(57., -105., 27.),
            p + vec3(33., -82., -2.),
            p + vec3(48., -126., 2.),
        ],
        0.71,
        STEEL,
    );
}

pub(super) fn tray(b: &mut Builder) {
    let q = Quat::from_rotation_z(-0.2);
    let p = |x, y, z| vec3(-364., -92., 0.) + q * vec3(x, y, z);
    b.slab(p(0., 0., 2.), q, vec3(127., 84., 4.), 6., GRAPHITE);
    b.slab(p(0., 0., 4.), q, vec3(124., 81., 1.4), 5., RUBBER);
    for sign in [-1., 1.] {
        b.slab(p(62. * sign, 0., 6.), q, vec3(2., 76., 12.), 0.85, GRAPHITE);
        b.slab(
            p(0., 40. * sign, 6.),
            q,
            vec3(121., 2., 12.),
            0.85,
            GRAPHITE,
        );
    }
    b.slab(p(4., 0., 7.), q, vec3(2., 81., 8.), 0.8, GRAPHITE);
    for i in 0..23u16 {
        let x = f32::from(i % 5) * 8. + 14.;
        let y = f32::from(i / 5) * 12. - 26. + 3. * f32::from(i).cos();
        let r = p(x, y, 7.);
        if i % 4 == 0 {
            b.ring(r, I, 3.8, 2., 4., if i % 3 == 0 { BRASS } else { STEEL });
        } else {
            let axis = radial(i * 7, 33);
            b.rod(r - axis * 4., r + axis * 4., 1.3, GRAPHITE);
            cap_screw(b, r + axis * 4., Quat::from_rotation_arc(Z, axis), 2.6);
        }
    }
    // Open spare bell with a copper-wound stator beside it.
    for i in 0..2u16 {
        let hub = p(-39. + f32::from(i) * 19., -13. + f32::from(i) * 27., 5.);
        b.disc(hub + Z * 2., I, 14., 4., GRAPHITE);
        b.ring(hub + Z * 8., I, 14., 12.6, 12., INK);
        b.ring(hub + Z * 14., I, 14.4, 12.4, 1.3, [0.83, 0.14, 0.07, 12.]);
        b.ring(hub + Z * 9., I, 5.7, 2.4, 12., BRASS);
        for j in 0..12u16 {
            let d = radial(j, 12);
            b.turn(
                hub + d * 9. + Z * 8.,
                I,
                2.24,
                10.,
                8,
                [0.91, 0.41, 0.12, 12.],
            );
        }
    }
}

pub(super) fn meter(b: &mut Builder) {
    let q = Quat::from_rotation_z(-0.36);
    let p = |x, y, z| vec3(569., -39., 0.) + q * vec3(x, y, z);
    b.slab(
        p(0., 0., 17.),
        q,
        vec3(106., 178., 34.),
        12.,
        [0.82, 0.49, 0.045, 13.],
    );
    b.slab(p(0., 0., 33.), q, vec3(95., 165., 8.), 9., RUBBER);
    b.slab(p(0., 55., 37.), q, vec3(84., 43., 4.), 4., INK);
    b.slab(
        p(0., 55., 39.3),
        q,
        vec3(76., 34., 1.),
        1.4,
        [0.45, 0.51, 0.44, 14.],
    );
    for i in 0..4u16 {
        b.slab(
            p(f32::from(i) * 21. - 31., 23., 39.),
            q,
            vec3(14., 8., 5.),
            2.,
            if i == 0 { ORANGE } else { GRAPHITE },
        );
    }
    let dial = p(0., -14., 39.);
    b.disc(dial, I, 26., 8., GRAPHITE);
    b.slab(
        dial + Z * 7.,
        q * Quat::from_rotation_z(0.3),
        vec3(11., 52., 13.),
        5.,
        RIBBED,
    );
    for i in 0..20u16 {
        let d = radial(i, 20);
        if d.y > -0.8 {
            b.turn(dial + q * d * 30. - Z, I, 1.5, 3., 8, CREAM);
        }
    }
    for (s, color) in [(-1., RUBBER), (1., RED)] {
        let c = p(27. * s, -65., 38.);
        b.ring(c, I, 9., 6., 6., STEEL);
        b.disc(c + Z * 6., I, 7., 14., color);
        let start = p(27. * s, -65., 50.);
        let bend = p(77. * s, -157., 4.);
        b.hose(
            [
                start,
                start + vec3(0., -40., 4.),
                bend - q * Vec3::X * s * 65.,
                bend,
            ],
            2.1,
            color,
        );
        let probe = p(95. * s, -50., 7.);
        b.hose(
            [
                bend,
                bend + q * Vec3::X * s * 50.,
                probe - q * Vec3::Y * 79.,
                probe,
            ],
            2.1,
            color,
        );
        b.rod(probe, probe + q * Vec3::Y * 95., 6.8, color);
        b.rod(
            probe + q * Vec3::Y * 95.,
            probe + q * Vec3::Y * 122.,
            1.4,
            STEEL,
        );
        b.disc(
            probe + q * Vec3::Y * 84.,
            q * Quat::from_rotation_x(FRAC_PI_2),
            10.,
            6.,
            color,
        );
    }
}

pub(super) fn mug(b: &mut Builder) {
    let p = vec3(413., 262., 0.);
    b.disc(p + Z * 4., I, 39., 8., CREAM);
    b.ring(p + Z * 55., I, 43., 38., 104., [0.21, 0.26, 0.29, 14.]);
    b.ring(p + Z * 107., I, 44., 38., 5., CREAM);
    b.hose(
        [
            p + vec3(41., 0., 87.),
            p + vec3(97., 4., 86.),
            p + vec3(85., 0., 29.),
            p + vec3(41., 0., 29.),
        ],
        5.4,
        CREAM,
    );
    for i in 0..6u16 {
        let d = radial(i, 6);
        let base = p + d * 16. + Z * 48.;
        let top = p + d * 54. + Z * (195. + i as f32 * 6.);
        let axis = (top - base).normalize();
        let q = Quat::from_rotation_arc(Z, axis);
        let color = match i % 3 {
            0 => ORANGE,
            1 => PETROL,
            _ => RED,
        };
        b.rod(base, top, 3., STEEL);
        b.rod(top - 63. * axis, top, 9., RIBBED);
        for j in 0..3u16 {
            b.turn(
                top - axis * (12. + f32::from(j) * 4.),
                q,
                9.3,
                2.,
                16,
                color,
            );
        }
        b.turn(top, q, 10., 7., 18, color);
        b.turn(top + axis * 4., q, 6., 1.5, 6, INK);
    }
}

// A parts case with removable dividers and a few used bullet connectors.
// Keep the front lip low enough to see into the compartments at entry.
pub(super) fn connectors(b: &mut Builder) {
    let q = Quat::from_rotation_z(-0.15);
    let p = |x, y, z| vec3(-204., 291., 0.) + q * vec3(x, y, z);
    let wall = [0.185, 0.213, 0.227, 14.];
    b.slab(p(0., 0., 3.), q, vec3(262., 137., 6.), 5., INK);
    for side in [-1., 1.] {
        b.slab(p(0., 66. * side, 21.), q, vec3(256., 4., 39.), 1.8, wall);
        b.slab(p(0., 66. * side, 41.), q, vec3(259., 5., 4.), 1.9, GRAPHITE);
        b.slab(p(129. * side, 0., 21.), q, vec3(4., 135., 39.), 1.9, wall);
        b.slab(p(72. * side, -71., 37.), q, vec3(40., 8., 19.), 2., RUBBER);
    }
    b.slab(p(0., 0., 21.), q, vec3(256., 2., 30.), 1., wall);
    for i in 0..4u16 {
        let x = f32::from(i) * 52. - 77.;
        b.slab(p(x, 0., 21.), q, vec3(2., 130., 35.), 1., wall);
    }
    for i in 0..5u16 {
        let x = f32::from(i) * 52. - 103.;
        for j in 0..3u16 {
            let y = f32::from(j) * 17. + 14.;
            let t = q * Quat::from_rotation_z(0.34 * f32::from(j) - 0.25);
            let plug = if i % 3 == 0 {
                ORANGE
            } else if i % 2 == 0 {
                RED
            } else {
                INK
            };
            let z = 13. + f32::from(j) * 8.;
            b.slab(p(x, -y, z), t, vec3(24., 14., 14.), 2., plug);
            for s in [-1., 1.] {
                b.disc(
                    p(x, -y, z) + t * vec3(12., 3.3 * s, 0.),
                    t * Quat::from_rotation_y(FRAC_PI_2),
                    2.6,
                    7.,
                    BRASS,
                );
            }
            b.turn(p(x, y, z), t, 9., 15., 12, GRAPHITE);
            b.ring(p(x, y, z + 7.), t, 8.4, 4., 2., BRASS);
        }
    }
}
