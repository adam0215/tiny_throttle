//! Two slipway aprons enclose the dry dock. Split the ground at the
//! perimeter of the pit so pilots can follow the keel down to the blocks.
use super::*;

pub(super) fn build(s: &mut Scene) {
    for (a, b, c, d, material) in [
        (-184., 168., -75., -52., CEMENT),
        (-184., -106., -52., -14., ROAD),
        (114., 168., -52., -14., CEMENT),
        (-184., 168., -14., 0., ROAD),
        (-184., 168., 0., 41., CEMENT),
        (-184., 168., 41., 145., ROAD),
    ] {
        s.solid(
            [(a + b) * 0.5, (c + d) * 0.5, 3.5],
            [b - a, d - c, 7.],
            material,
        );
    }
    s.solid([4., -33., 0.175], [220., 38., 0.35], SLIP);
    for j in -9..=8_i16 {
        let x = f32::from(j) * 19.;
        wall(s, x);
        if j % 3 == 0 {
            ladder(s, x + 6.);
        }
        let p = vec3(x, -73.72, 7.);
        bollard(s, p);
        if j % 2 == 0 {
            bollard(s, p + Vec3::X * 4.);
        }
    }
    lane(s);
    jetty(s);
    tug(s, vec3(-45., -81., 0.));
    tug(s, vec3(83., -81., 0.));
    skerries(s);
}

fn wall(s: &mut Scene, x: f32) {
    // Steel sheet piling. The oxidized belt just above the waterline
    // wraps the wooden rub strips at the front of the coping.
    s.trim([x, -75.12, 3.25], [19., 0.29, 6.5], RUST);
    s.trim([x, -75.25, 0.72], [19., 0.26, 1.44], SLIP);
    for j in -5..=5_i16 {
        let dx = f32::from(j) * 1.726;
        s.trim([x + dx, -75.32, 3.25], [0.83, 0.49, 6.5], IRON);
    }
    s.trim([x, -75.18, 6.75], [19., 1.24, 0.52], SLIP);
    for dx in [-7.5, -1.7, 1.7] {
        s.trim([x + dx, -75.67, 3.68], [0.52, 0.39, 5.78], OAK);
        for z in [1.73, 6.17] {
            s.trim([x + dx, -75.67, z], [0.54, 0.49, 0.21], IRON);
        }
    }
    s.solid([x, -75.91, 3.77], [2., 0.72, 3.67], RUBBER);
    for dx in [-0.71, 0., 0.71] {
        s.trim([x + dx, -76.29, 3.77], [0.37, 0.23, 3.53], RUBBER);
    }
    for sign in [-1., 1.] {
        wire(
            s,
            vec3(x + sign * 1.74, -75.89, 6.14),
            vec3(x + sign * 0.71, -76.19, 5.04),
            0.082,
            ZINC,
        );
    }
}

fn ladder(s: &mut Scene, x: f32) {
    for dx in [-0.36, 0.36] {
        let foot = vec3(x + dx, -76.12, 0.4);
        wire(s, foot, foot + Vec3::Z * 7.52, 0.091, YELLOW);
        wire(
            s,
            foot + Vec3::Z * 7.52,
            foot + vec3(0., 1.52, 7.52),
            0.091,
            YELLOW,
        );
        wire(
            s,
            foot + vec3(0., 1.52, 7.52),
            foot + vec3(0., 1.52, 6.6),
            0.091,
            YELLOW,
        );
    }
    for j in 0..=20_u16 {
        let p = vec3(x, -76.12, 0.53 + f32::from(j) * 0.32);
        wire(s, p - Vec3::X * 0.36, p + Vec3::X * 0.36, 0.057, YELLOW);
    }
}

fn bollard(s: &mut Scene, p: Vec3) {
    s.batch
        .block(p + Vec3::Z * 0.07, vec3(1.47, 1.04, 0.14), IRON);
    for sign in [-1., 1.] {
        let center = p + Vec3::X * sign * 0.37;
        pipe(
            s,
            center + Vec3::Z * 0.14,
            center + Vec3::Z * 0.77,
            0.43,
            IRON,
        );
        column(s, center + Vec3::Z * 0.77, 0.307, 0.112, CRANE);
    }
}

fn lane(s: &mut Scene) {
    for y in [-12.19, -1.66, 44., 55.1] {
        s.trim([-7., y, 7.002], [304., 0.144, 0.005], CREAM);
    }
    for i in -28..=25_i16 {
        let x = f32::from(i) * 5.5;
        for y in [-6.9, 49.5] {
            s.trim([x, y, 7.002], [2.12, 0.146, 0.005], CREAM);
        }
        if i % 2 == 0 {
            s.drain(vec3(x, -12.63, 7.003));
        }
    }
    for x in [-111., -49., 66., 125.] {
        for y in [-4.6, -9.1] {
            s.trim([x, y, 7.003], [1.92, 0.19, 0.006], CREAM);
            for sign in [-1., 1.] {
                let d = if y < -6. { -1. } else { 1. };
                s.batch.oriented(
                    vec3(x + d * 0.61, y + sign * 0.21, 7.004),
                    vec3(0.9, 0.192, 0.008),
                    Quat::from_rotation_z(-sign * d * 0.55),
                    CREAM,
                );
            }
        }
        for y in [-10.91, -3.07] {
            for dx in [-1.4, 1.4] {
                s.trim([x + dx, y, 7.003], [0.19, 1.41, 0.005], CREAM);
            }
        }
    }
    for x in [-139., -103., -70., -46., 62., 89., 120., 151.] {
        let foot = vec3(x, 0.96, 7.);
        let head = foot + vec3(0., -2.95, 9.12);
        pipe(s, foot, foot + Vec3::Z * 8.6, 0.169, ZINC);
        column(s, foot + Vec3::Z * 0.63, 0.214, 1.26, IRON);
        wire(s, foot + Vec3::Z * 8.55, head, 0.14, ZINC);
        s.batch.block(head, vec3(0.55, 1.17, 0.27), IRON);
        s.batch
            .block(head - Vec3::Z * 0.154, vec3(0.42, 0.93, 0.069), WARM);
    }
    for (x, y) in [
        (-94., -8.8),
        (-82., -2.3),
        (-78., -10.2),
        (-58., -2.2),
        (-46., -7.),
        (8., -10.3),
        (62., -7.),
    ] {
        let p = vec3(x, y, 7.006);
        column(s, p, 0.417, 0.013, IRON);
        column(s, p + Vec3::Z * 0.008, 0.373, 0.011, SLIP);
        for i in -3..=3_i16 {
            s.batch.block(
                p + vec3(f32::from(i) * 0.08, 0., 0.017),
                vec3(0.031, 0.41, 0.009),
                IRON,
            );
        }
    }
}

// Cross-braced timber landing. Leave both centre lanes open below the deck.
fn jetty(s: &mut Scene) {
    s.solid([-134., -105., 6.719], [10., 60., 0.562], OAK);
    s.solid([-134., -140., 6.719], [45., 10., 0.562], OAK);
    for sign in [-1., 1.] {
        let x = -134. + 4.48 * sign;
        s.solid([x, -105., 6.06], [0.47, 60., 0.76], IRON);
        for i in 0..9_u16 {
            let at = vec3(x, -78. - 7. * f32::from(i), 0.);
            pipe(s, at, at + Vec3::Z * 5.96, 0.68, OAK);
            for z in [1.32, 5.31] {
                column(s, at + Vec3::Z * z, 0.39, 0.21, IRON);
            }
            if i == 8 {
                continue;
            }
            girder(s, at + Vec3::Z * 1.44, at + vec3(0., -7., 5.42), 0.22, TEAL);
            girder(s, at + vec3(0., -7., 1.44), at + Vec3::Z * 5.42, 0.22, TEAL);
        }
        for y in [-144., -136.] {
            s.solid([-134., y, 6.06], [45., 0.47, 0.76], IRON);
            for dx in [4.1, 12., 20.] {
                let at = vec3(-134. + dx * sign, y, 0.);
                pipe(s, at, at + Vec3::Z * 5.96, 0.76, OAK);
                bollard(s, at + Vec3::Z * 7.);
            }
        }
    }
    for x in [-155.7, -112.3] {
        handrail(s, vec3(x, -144.75, 7.), vec3(x, -135.25, 7.), 6, RED);
        column(s, vec3(x, -140., 8.09), 0.113, 2.18, CREAM);
        column(s, vec3(x, -140., 9.26), 0.192, 0.21, BEACON);
    }
}

// The wheelhouse, towing winch and wheel fenders are independent of the
// hull so the tug can sit level alongside the seven metre sheet piling.
fn tug(s: &mut Scene, origin: Vec3) {
    let place = |x, y, z| origin + vec3(x, y, z);
    s.solid(place(-1.5, 0., 1.25).into(), [16., 6., 2.5], IRON);
    for i in 0..6_u16 {
        let f = f32::from(i);
        let width = 5.96 - 0.125 * f * f;
        s.solid(
            place(6.88 + f * 0.76, 0., 1.36 + 0.03 * f).into(),
            [0.76, width, 2.72 + 0.06 * f],
            TEAL,
        );
        s.trim(
            place(6.88 + f * 0.76, 0., 2.73 + 0.06 * f).into(),
            [0.78, width + 0.16, 0.128],
            CREAM,
        );
    }
    s.trim(place(-1.5, 0., 2.496).into(), [16.1, 6.19, 0.17], TEAL);
    s.solid(place(2., 0., 3.72).into(), [6., 4.47, 2.43], CREAM);
    s.solid(place(2.24, 0., 5.94).into(), [4.47, 4., 2.04], OXIDE);
    s.solid(place(2.24, 0., 6.99).into(), [4.91, 4.52, 0.27], CREAM);
    for sign in [-1., 1.] {
        for dx in [-1.43, 0., 1.43] {
            s.trim(
                place(2.24 + dx, sign * 2., 6.18).into(),
                [1.28, 0.11, 1.19],
                GLASS,
            );
        }
        for dy in [-1.26, 0., 1.26] {
            s.trim(
                place(2.24 + sign * 2.235, dy, 6.18).into(),
                [0.13, 1.11, 1.19],
                GLASS,
            );
        }
        for dx in [-0.04, 1.12, 2.28, 3.44] {
            wire(
                s,
                place(dx, 2.23 * sign, 4.1),
                place(dx, 2.29 * sign, 4.1),
                0.55,
                IRON,
            );
            wire(
                s,
                place(dx, 2.289 * sign, 4.1),
                place(dx, 2.323 * sign, 4.1),
                0.395,
                GLASS,
            );
        }
        handrail(
            s,
            place(-8.99, 2.76 * sign, 2.56),
            place(6.29, 2.76 * sign, 2.56),
            9,
            CREAM,
        );
        for x in [-8., -5., -2., 1., 4., 7.] {
            wire(
                s,
                place(x, 2.94 * sign, 1.38),
                place(x, 3.44 * sign, 1.38),
                1.46,
                RUBBER,
            );
            wire(
                s,
                place(x, 3.431 * sign, 1.38),
                place(x, 3.473 * sign, 1.38),
                0.75,
                IRON,
            );
        }
        let at = place(-2., 1.39 * sign, 2.545);
        column(s, at + Vec3::Z * 1.69, 0.577, 3.38, SEA_GREEN);
        column(s, at + Vec3::Z * 3.48, 0.592, 0.48, YELLOW);
        column(s, at + Vec3::Z * 3.98, 0.6, 0.53, IRON);
        wire(
            s,
            place(-5.4, sign * 1.3, 3.51),
            place(-5.4, sign * 1.5, 3.51),
            2.055,
            RUST,
        );
        s.trim(
            place(-5.4, sign * 1.54, 3.1).into(),
            [1.32, 0.18, 1.41],
            IRON,
        );
    }
    pipe(
        s,
        place(-5.4, -1.35, 3.51),
        place(-5.4, 1.35, 3.51),
        1.44,
        OAK,
    );
    for x in [-7., 6.] {
        wire(
            s,
            place(x, 2.75, 2.57),
            vec3(origin.x + x, -73.72, 7.4),
            0.117,
            OAK,
        );
    }
    pipe(s, place(2., 0., 7.), place(2., 0., 11.3), 0.142, CREAM);
    s.trim(place(2., 0., 9.6).into(), [0.15, 3.1, 0.13], IRON);
    column(s, place(2., 0., 11.4), 0.102, 0.27, BEACON);
}

fn skerries(s: &mut Scene) {
    let rock = [0.478, 0.412, 0.401, 21.];
    for (x, y, r, h) in [
        (-229., -135., 46., 5.),
        (-181., -251., 66., 14.),
        (-109., -244., 36., 7.),
        (-20., -302., 74., 10.),
        (107., -237., 30., 4.),
        (144., -253., 57., 13.),
        (244., -84., 53., 8.),
        (270., 23., 31., 6.),
        (182., 154., 74., 14.),
        (74., 186., 64., 10.),
        (-14., 195., 85., 25.),
        (-121., 174., 61., 13.),
        (-193., 155., 39., 7.),
    ] {
        for i in 0..13_u16 {
            let u = f32::from(i);
            let dir = u * 2.4 + x;
            let radius = r * 0.051 * u;
            let p = vec3(x + dir.sin() * radius, y + dir.cos() * radius * 0.81, 0.);
            let height = h * (1. - u * 0.056);
            let width = r * (1.12 - u * 0.041);
            s.batch
                .sphere(p, vec3(width, width * 0.764, height * 2.), rock);
            s.collider(
                p + Vec3::Z * height * 0.38,
                vec3(width * 0.59, width * 0.429, height * 0.76),
            );
            if i < 6 && h > 9. {
                for j in 0..4_u16 {
                    let t = f32::from(j) + u;
                    let root = p + vec3((t * 3.).sin() * 5., (t * 9.).cos() * 5., height - 1.6);
                    let crown = vec3(3.43, 3.69, 5.16 + (t * 3.).sin());
                    column(s, root + Vec3::Z * 2., 0.19, 4., OAK);
                    s.batch
                        .crown(root + Vec3::Z * 5.3, crown, [0.164, 0.253, 0.204, 22.]);
                }
            }
        }
    }
}
