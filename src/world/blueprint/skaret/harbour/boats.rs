use super::*;

/// Piecewise waterline offsets for a clinker-built double ender. The gunwale
/// follows the sheer while the planks below it darken towards the keel.
fn hull(s: &mut Scene, at: Site, length: f32, beam: f32, paint: Paint) {
    let sections = [
        (-0.49, 0.12, 0.33),
        (-0.39, 0.379, 0.275),
        (-0.2, 0.478, 0.223),
        (0.03, 0.5, 0.216),
        (0.216, 0.44, 0.237),
        (0.37, 0.291, 0.282),
        (0.5, 0., 0.387),
    ];
    for &[(a, u, za), (b, v, zb)] in sections.array_windows::<2>() {
        let span = (b - a) * length;
        let x = (a + b) * length * 0.5;
        let edge = beam * (za + zb) * 0.5;
        let width = (u + v) * beam;
        at.box_at(
            s,
            vec3(x, 0., (edge - 0.537) * 0.5),
            vec3(span + 0.007, width * 0.708, edge + 0.382),
            TAR,
        );
        at.trim(
            s,
            vec3(x, 0., edge - 0.202),
            vec3(span + 0.011, width * 0.799, 0.081),
            DECK,
        );
        for side in [-1., 1.] {
            let from = vec3(a * length, u * side * beam, za * beam);
            let to = vec3(b * length, v * side * beam, zb * beam);
            let diff = to - from;
            let turn = diff.y.atan2(diff.x);
            let slope = diff.z.atan2(diff.truncate().length());
            let yaw = at.yaw * Quat::from_rotation_z(turn) * Quat::from_rotation_y(-slope);
            let height = edge + 0.32;
            let center = at.at((from + to) * 0.5 - Vec3::Z * (height * 0.5));
            s.batch.oriented(
                center,
                vec3(diff.length() + 0.084, 0.126, height),
                yaw,
                paint,
            );
            for (shift, paint) in [(0., TAR), (-0.119, SNOW), (-edge + 0.054, RED)] {
                let up = Vec3::Z * shift;
                at.rod(s, from + up, to + up, 0.139, paint);
            }
        }
    }
    at.trim(
        s,
        vec3(-length * 0.49, 0., 0.215 * beam),
        vec3(0.13, beam * 0.246, beam * 0.282),
        paint,
    );
    for side in [-1., 1.] {
        for x in [-0.168, 0.112] {
            let center = vec3(x * length, side * 0.529 * beam, 0.13 * beam);
            at.rod(
                s,
                center - Vec3::Z * 0.16,
                center + Vec3::Z * 0.149,
                0.171,
                LIME,
            );
            at.rod(
                s,
                center + Vec3::Z * 0.195,
                center - Vec3::Y * side * 0.211 + 0.277 * Vec3::Z,
                0.022,
                TAR,
            );
        }
    }
}

fn fishing(s: &mut Scene, at: Site, paint: Paint) {
    hull(s, at, 11.86, 3.98, paint);
    let cabin = at.shifted(vec3(0.953, 0., 0.629), 0.);
    cabin.box_at(s, vec3(0., 0., 1.16), vec3(3.57, 2.96, 2.357), SNOW);
    cabin.box_at(s, vec3(0., 0., 2.317), vec3(4., 3.212, 0.128), paint);
    for side in [-1., 1.] {
        for i in -1i16..=1 {
            let k = f32::from(i);
            cabin.trim(
                s,
                vec3(1.791 * side, k * 0.887, 1.622),
                vec3(0.072, 0.745, 0.824),
                GLASS,
            );
            cabin.trim(
                s,
                vec3(k * 1.03, 1.488 * side, 1.622),
                vec3(0.843, 0.068, 0.824),
                GLASS,
            );
        }
        let edge = vec3(-4.68, side * 1.221, 1.051);
        at.pile(s, edge, vec3(-4.023, side * 1.221, 3.692), 0.123, SLATE);
        at.rod(
            s,
            vec3(-4.3, side * 1.221, 3.644),
            vec3(-0.622, side * 1.104, 3.23),
            0.026,
            CABLE,
        );
        for offset in [0., 1.5] {
            lobster_pot(
                s,
                at.shifted(vec3(-3.432 + offset, side * 0.833, 0.817), 0.),
            );
        }
    }
    at.pile(
        s,
        vec3(-4.023, 1.221, 3.692),
        vec3(-4.023, -1.221, 3.692),
        0.123,
        IRON,
    );
    at.pile(
        s,
        vec3(-0.34, 0., 2.997),
        vec3(-0.34, 0., 5.711),
        0.148,
        ZINC,
    );
    at.rod(
        s,
        vec3(-0.34, -1.149, 4.479),
        vec3(-0.34, 1.149, 4.479),
        0.098,
        IRON,
    );
    at.rod(
        s,
        vec3(-0.34, 0., 5.707),
        vec3(-0.34, 0., 5.86),
        0.154,
        LAMP,
    );
    at.rod(
        s,
        vec3(1.153, 0., 3.004),
        vec3(1.153, 0., 3.46),
        0.129,
        ZINC,
    );
    at.rod(
        s,
        vec3(1.153, 0., 3.45),
        vec3(1.153, 0., 3.71),
        0.598,
        CHALK,
    );
    at.rod(
        s,
        vec3(1.153, 0., 3.71),
        vec3(1.153, 0., 3.741),
        0.601,
        SLATE,
    );
}

fn yacht(s: &mut Scene, at: Site) {
    hull(s, at, 10.641, 3.07, LIME);
    at.box_at(s, vec3(-0.07, 0., 0.727), vec3(4.713, 2., 0.613), SNOW);
    for side in [-1., 1.] {
        for x in [-1.34, 0., 1.34] {
            at.trim(
                s,
                vec3(x, side * 1.001, 0.843),
                vec3(1.091, 0.070, 0.22),
                GLASS,
            );
        }
        let base = vec3(0.348, side * 1.327, 0.812);
        at.rod(s, base, vec3(0.448, 0., 12.721), 0.029, ZINC);
        at.rod(s, base, vec3(0.448, side * 1.012, 7.452), 0.025, ZINC);
    }
    let mast = vec3(0.448, 0., 13.41);
    at.pile(s, mast.with_z(1.011), mast, 0.165, ZINC);
    at.pile(s, mast.with_z(2.412), vec3(-3.704, 0., 2.42), 0.329, BLUE);
    at.rod(s, mast, vec3(-4.887, 0., 1.038), 0.029, ZINC);
    at.rod(s, mast, vec3(4.977, 0., 1.169), 0.076, LIME);
    at.rod(
        s,
        vec3(0.448, -1.042, 7.453),
        vec3(0.448, 1.042, 7.453),
        0.067,
        ZINC,
    );
    at.rod(s, mast, mast + 0.203 * Vec3::Z, 0.14, LAMP);
    at.trim(s, vec3(-3.129, 0., 0.681), vec3(1.412, 1.849, 0.377), BLUE);
}

pub(super) fn tender(s: &mut Scene, at: Site, length: f32, color: Paint) {
    let beam = length * 0.373;
    hull(s, at, length, beam, color);
    for (t, r) in [(-0.219, 0.63), (-0.013, 0.78), (0.236, 0.65)] {
        at.trim(
            s,
            vec3(t * length, 0., 0.381),
            vec3(0.255, r * beam, 0.084),
            tint(WOOD, 1.22),
        );
    }
    for side in [-1., 1.] {
        at.rod(
            s,
            vec3(-length * 0.29, side * 0.44, 0.508),
            vec3(length * 0.274, side * 0.193, 0.522),
            0.072,
            WOOD,
        );
        at.rod(
            s,
            vec3(-length * 0.35, side * 0.47, 0.512),
            vec3(-length * 0.246, side * 0.43, 0.51),
            0.113,
            SNOW,
        );
        let fender = at.at(vec3(-0.28, side * beam * 0.525, 0.30));
        s.batch.sphere(fender, vec3(0.178, 0.178, 0.415), LIME);
    }
}

/// Register the painter at the actual deck fitting. The boats float at the
/// common datum even where a carpenter has shimmed an individual platform.
pub(super) fn alongside(s: &mut Scene, serial: u16, edge: Site, raised: f32) {
    let (offset, gap, yaw, len, color) = match serial {
        2 => (2.16, 3.93, 1.99, 4.395, WOOD),
        3 => (0.193, 3.48, 1.74, 4.187, tint(SNOW, 0.81)),
        4 => (-2.32, 3.75, 1.24, 3.907, PINE),
        13 => (-1.88, 3.76, 1.724, 4.762, BLUE),
        _ => return,
    };
    let boat = edge.shifted(vec3(offset, -gap, -edge.origin.z - raised), yaw);
    tender(s, boat, len, color);
    let stem = boat.at(vec3(0.482 * len, 0., 0.618));
    let tie = edge.at(vec3(offset * 0.5, 0.21, 0.09));
    cleat(s, edge.shifted(vec3(offset * 0.5, 0.21, 0.), 0.));
    let slack = (stem + tie) * 0.5 - Vec3::Z * 0.164;
    let rope = Site::new(Vec3::ZERO, 0.);
    rope.rod(s, stem, slack, 0.024, TAR);
    rope.rod(s, slack, tie, 0.024, TAR);
}

pub(super) fn mooring(s: &mut Scene) {
    fishing(s, Site::new(vec3(-40., -9.558, 0.), 0.104), PINE);
    fishing(s, Site::new(vec3(17., -10.113, 0.), PI + 0.08), BLUE);
    for (x, y, angle, color) in [
        (-67., -3.137, 0.19, OCHRE),
        (-47.49, -12.774, 1.43, RED),
        (-17.237, -7.452, -0.172, BLUE),
        (53., -7.44, 0.226, LIME),
        (74.538, -21.075, 0.15, SNOW),
        (130., -87.5, -0.386, RED),
    ] {
        let at = Site::new(vec3(x, y, 0.), angle);
        hull(s, at, 4.512, 1.653, color);
        for sx in [-1., 0., 1.] {
            at.trim(
                s,
                vec3(sx * 0.914, 0., 0.417),
                vec3(0.24, 1.279 - sx.abs() * 0.152, 0.097),
                WOOD,
            );
        }
        at.rod(
            s,
            vec3(-1.379, -0.529, 0.506),
            vec3(1.54, 0.132, 0.517),
            0.078,
            TAR,
        );
    }
    for (x, y, yaw) in [
        (52., -32., 0.313),
        (-20., -66., -0.174),
        (23., -114., 0.243),
        (110., -81., -0.66),
    ] {
        yacht(s, Site::new(vec3(x, y, 0.), yaw));
    }
    for (x, y) in [
        (-52., -23.),
        (-20., -15.),
        (31., -19.),
        (65., -43.),
        (-88., -63.),
        (-94., -79.),
        (74., -134.),
    ] {
        let at = Site::new(vec3(x, y, 0.), 0.);
        s.batch.sphere(at.origin, vec3(0.716, 0.716, 0.895), BUOY);
        at.rod(s, Vec3::Z * 0.29, Vec3::Z * 1.751, 0.086, SNOW);
        at.rod(s, Vec3::Z * 1.487, Vec3::Z * 1.94, 0.266, RED);
    }
}
