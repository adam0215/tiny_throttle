//! Dimensions use the eaves as the top of the rectangular shell. Both roof
//! slopes are solid, leaving precise clearance beneath their projecting tips.
use super::*;

mod boathouse;
mod metalwork;

pub(super) fn roof(s: &mut Scene, site: Site, size: Vec3, paint: Paint, tiles: Paint) {
    let [length, width, rise] = size.to_array();
    metalwork::roof(s, site, size, tiles == SLATE);
    let pitch = rise.atan2(width * 0.5);
    let half = 0.5 * width + 0.29;
    let rafter = half / pitch.cos();
    s.batch
        .gable(site.at(Vec3::Z * (rise * 0.5)), size, site.yaw, paint);
    for side in [-1., 1.] {
        let q = site.yaw * Quat::from_rotation_x(-side * pitch);
        let center = site.at(vec3(0., half * 0.5 * side, rise - half * 0.5 * pitch.tan()));
        s.obb(center, vec3(length + 0.64, rafter + 0.05, 0.17), q, tiles);
        for end in [-1., 1.] {
            s.batch.oriented(
                center + q * vec3(end * (length * 0.5 + 0.32), 0., -0.058),
                vec3(0.082, rafter + 0.12, 0.22),
                q,
                SNOW,
            );
        }
        let edge = vec3(0., side * half, -0.29 * pitch.tan() - 0.075);
        site.rod(
            s,
            edge - Vec3::X * (length * 0.5 + 0.22),
            edge + Vec3::X * (length * 0.5 + 0.22),
            0.128,
            ZINC,
        );
    }
    site.rod(
        s,
        vec3(-length * 0.5 - 0.33, 0., rise + 0.054),
        vec3(length * 0.5 + 0.33, 0., rise + 0.054),
        0.18,
        tint(tiles, 0.9),
    );
}

pub(super) fn sash(s: &mut Scene, site: Site, width: f32, height: f32) {
    let half = width * 0.5;
    let top = height * 0.5;
    site.trim(s, vec3(-0.027, 0., 0.), vec3(0.072, width, height), GLASS);
    for sign in [-1., 1.] {
        site.trim(
            s,
            vec3(-0.062, half * sign, 0.),
            vec3(0.122, 0.115, height + 0.12),
            SNOW,
        );
        site.trim(
            s,
            vec3(-0.083, 0., sign * top),
            vec3(0.201, width + 0.21, 0.097),
            SNOW,
        );
        site.trim(
            s,
            vec3(-0.071, 0., sign * height * 0.17),
            vec3(0.04, width, 0.034),
            SNOW,
        );
    }
    site.trim(s, vec3(-0.069, 0., 0.), vec3(0.063, 0.063, height), SNOW);
}

fn entrance(s: &mut Scene, site: Site, paint: Paint) {
    let width = 1.02;
    let sides = 2.14;
    let center = vec3(-0.039, 0., 0.5 * sides);
    site.trim(s, center, vec3(0.113, width, sides), paint);
    for side in [-1., 1.] {
        site.trim(
            s,
            center + vec3(-0.039, side * (width * 0.5 + 0.04), 0.),
            vec3(0.161, 0.113, sides),
            SNOW,
        );
    }
    site.trim(
        s,
        vec3(-0.103, 0., 1.62),
        vec3(0.028, width * 0.73, 0.55),
        GLASS,
    );
    site.trim(s, vec3(-0.14, 0.367, 1.03), vec3(0.144, 0.052, 0.16), ZINC);
    site.trim(
        s,
        vec3(-0.206, 0.304, 1.057),
        vec3(0.043, 0.16, 0.038),
        ZINC,
    );
    site.trim(
        s,
        vec3(-0.076, 0., sides),
        vec3(0.202, width + 0.31, 0.129),
        SNOW,
    );
}

fn fascia(s: &mut Scene, site: Site, size: Vec3) {
    for sign in [-1., 1.] {
        for edge in [-1., 1.] {
            let p = vec3(
                sign * (size.x * 0.5 - 0.028),
                edge * (size.y * 0.5 - 0.028),
                size.z * 0.5,
            );
            site.trim(s, p, vec3(0.158, 0.156, size.z + 0.025), SNOW);
        }
        let foot = vec3(
            sign * (size.x * 0.5 - 0.29),
            sign * (size.y * 0.5 + 0.08),
            0.13,
        );
        let joint = foot.with_z(size.z - 0.62);
        site.rod(s, foot, joint, 0.107, ZINC);
        site.rod(s, joint, joint + vec3(0., 0.206 * sign, 0.418), 0.107, ZINC);
        site.rod(s, foot, foot + vec3(0., 0.21 * sign, -0.09), 0.111, ZINC);
    }
}

pub(super) fn shed(s: &mut Scene, site: Site, size: Vec3, paint: Paint, serial: u16) {
    let accent = match serial {
        0 | 1 | 2 | 4 | 6 | 7 | 9 | 11 => SNOW,
        3 | 5 | 12 => LIME,
        8 => tint(paint, 0.66),
        10 => PINE,
        _ => tint(paint, 0.76),
    };
    site.box_at(s, Vec3::Z * size.z * 0.5, size, paint);
    fascia(s, site, size);
    let roof_color = match serial {
        3 | 13 => SLATE,
        0 | 2 | 8 | 12 => CLAY,
        6 | 9 => tint(ROOF, 1.21),
        _ => ROOF,
    };
    let rise = size.y * (0.353 + 0.046 * (f32::from(serial) * 1.8).cos());
    roof(
        s,
        site.shifted(Vec3::Z * size.z, 0.),
        vec3(size.x, size.y, rise),
        paint,
        roof_color,
    );
    let front = site.shifted(vec3(-size.x * 0.5, 0., 0.), 0.);
    boathouse::gable(s, front, vec3(rise, size.y, size.z), paint, accent);
    let upper = front.shifted(Vec3::Z * (size.z + 0.42), 0.);
    if matches!(serial, 1 | 2 | 4 | 6 | 7 | 9 | 12) {
        let offset = if serial == 4 { 0.28 } else { 0. };
        let frame = upper.shifted(vec3(-0.027, offset, 0.), 0.);
        frame.trim(s, vec3(-0.072, 0., 0.), vec3(0.033, 1.315, 1.252), TAR);
        for sign in [-1., 1.] {
            let open = match serial {
                2 if sign < 0. => 1.25,
                4 => 0.77 + 0.42 * sign,
                7 if sign > 0. => 0.503,
                _ => 0.,
            };
            boathouse::shutter(s, frame, accent, sign, open);
        }
        upper.trim(
            s,
            vec3(-0.096, offset, -0.66),
            vec3(0.231, 1.57, 0.074),
            SNOW,
        );
    } else if serial != 8 {
        boathouse::casement(s, upper, 0.76, 0.72);
    }
    if matches!(serial, 0 | 3 | 5 | 8 | 11 | 13) {
        boathouse::casement(s, front.shifted(vec3(0., -1.715, 1.57), 0.), 0.693, 0.894);
    }
    let back = site.shifted(vec3(size.x * 0.5, 0., 0.), PI);
    metalwork::vent(
        s,
        site.shifted(vec3(size.x * 0.208, 0., size.z + rise), 0.),
        serial,
    );
    metalwork::loft(s, front, size.z, serial, accent);
    if serial % 3 != 2 {
        metalwork::hood(s, back.shifted(vec3(0., 0.79, 2.565), 0.), 1.699, None);
    }
    entrance(s, back.shifted(vec3(0., 0.79, 0.), 0.), accent);
    boathouse::casement(s, back.shifted(vec3(0., -0.79, 1.61), 0.), 0.93, 0.94);
    for sign in [-1., 1.] {
        let at = vec3(sign * size.x * 0.23, sign * size.y * 0.5, 1.75);
        boathouse::casement(s, site.shifted(at, -sign * FRAC_PI_2), 1.01, 0.98);
    }
    // Projecting lifting beam with iron stay and tackle over the double doors.
    if serial.is_multiple_of(2) && !matches!(serial, 4 | 12) {
        front.trim(s, vec3(-0.397, 0., 2.85), vec3(0.929, 0.108, 0.129), TAR);
        front.rod(s, vec3(-0.731, 0., 2.905), vec3(0., 0., 3.289), 0.03, IRON);
        front.rod(
            s,
            vec3(-0.731, 0., 2.85),
            vec3(-0.731, 0., 2.36),
            0.021,
            TAR,
        );
        front.rod(
            s,
            vec3(-0.731, -0.046, 2.37),
            vec3(-0.731, 0.046, 2.37),
            0.175,
            IRON,
        );
    }
}

fn porch(s: &mut Scene, site: Site) -> Site {
    let half = 1.71;
    let out = 1.89;
    site.box_at(
        s,
        vec3(-out * 0.5, 0., -0.127),
        vec3(out, 2. * half, 0.255),
        DECK,
    );
    let top = site.at(vec3(-out * 0.5, 0., 2.81));
    s.obb(
        top,
        vec3(out + 0.36, 2. * half + 0.5, 0.135),
        site.yaw * Quat::from_rotation_y(-0.161),
        SLATE,
    );
    for sign in [-1., 1.] {
        let y = sign * (half - 0.107);
        site.box_at(
            s,
            vec3(0.14 - out, y, 1.297),
            vec3(0.141, 0.141, 2.65),
            SNOW,
        );
        site.trim(
            s,
            vec3(-out * 0.49, y, 0.847),
            vec3(out - 0.11, 0.121, 0.109),
            SNOW,
        );
        for n in 0..8u16 {
            let x = -0.13 - f32::from(n) * ((out - 0.42) / 7.);
            site.trim(s, vec3(x, y, 0.421), vec3(0.046, 0.071, 0.837), SNOW);
        }
    }
    site.shifted(-Vec3::X * out, 0.)
}

mod cottages;

pub(super) fn cottage(s: &mut Scene, site: Site, size: Vec3, paint: Paint, serial: u16) {
    cottages::build(s, site, size, paint, serial);
}

pub(super) fn chapel(s: &mut Scene, at: Vec3) {
    use crate::world::mesh::asset::{CHAPEL_ID, on_base};
    // The local anchor sits on the nave floor. The stone courses continue
    // into the hill and the western porch projects past the bell tower.
    let site = Site::new(at, 0.26);
    on_base(
        s,
        CHAPEL_ID,
        site.at(vec3(-1.029_625, 0., -1.8035)),
        Vec3::ONE,
        site.yaw,
    );
    // Continue the plinth below the downhill edge. A quarter turn under
    // the west door keeps the stairs clear of the neighbouring cottage.
    site.box_at(
        s,
        vec3(-11., 0., -2.084),
        vec3(5.773, 5.773, 3.994),
        GRANITE,
    );
    site.box_at(s, vec3(0., 0., -2.831), vec3(20.009, 9.278, 2.597), GRANITE);
    site.pile(
        s,
        vec3(9.463, 0., -4.107),
        vec3(9.463, 0., -1.602),
        7.207,
        GRANITE,
    );
    let landing = site.shifted(vec3(-15.114, 0., -0.218), 0.);
    landing.box_at(s, vec3(0., 0., -1.95), vec3(2.567, 3.174, 3.89), GRANITE);
    landing.trim(s, vec3(0., 0., 0.), vec3(2.677, 3.292, 0.144), CHALK);
    let steps = 14u16;
    let tread = 0.317;
    let edge = |u: f32| -1.612 - u * tread;
    let foot = landing.at(vec3(0., edge(f32::from(steps)), 0.));
    let rise = (landing.origin.z - ground(foot.x, foot.y)) / f32::from(steps);
    let rail = |x: f32, u: f32| vec3(x, edge(u), 1. - rise * u);
    for i in 0..steps {
        let u = f32::from(i) + 0.5;
        landing.box_at(
            s,
            vec3(0., edge(u), -rise * u - 0.574),
            vec3(2.492, tread + 0.006, 1.138),
            GRANITE,
        );
        landing.trim(
            s,
            vec3(0., edge(u), -rise * u),
            vec3(2.581, tread + 0.074, 0.098),
            CHALK,
        );
    }
    for x in [-1.137, 1.137] {
        for u in [0., 3.5, 7., 10.5, 14.] {
            let p = rail(x, u);
            landing.pile(s, p - Vec3::Z * 1.118, p, 0.072, IRON);
        }
        landing.pile(s, rail(x, 0.), rail(x, 14.), 0.083, IRON);
        landing.rod(
            s,
            rail(x, 0.) - 0.479 * Vec3::Z,
            rail(x, 14.) - 0.479 * Vec3::Z,
            0.048,
            IRON,
        );
    }
    let corner = vec3(-1.137, 1.417, 1.);
    let end = vec3(1.137, 1.417, 1.);
    for p in [corner, end] {
        landing.pile(s, p - Vec3::Z, p, 0.078, IRON);
    }
    landing.pile(s, rail(-1.137, 0.), corner, 0.074, IRON);
    landing.pile(s, corner, end, 0.074, IRON);

    // A row of flat-set slabs connects the stair head to the cobbled landing.
    let a = vec3(36., 63., 0.);
    let walk = |u: f32| {
        let p = a.lerp(foot, u);
        p.with_z(ground(p.x, p.y) + 0.103)
    };
    for n in 0..25u16 {
        let p = walk(f32::from(n) / 25.);
        let q = walk(f32::from(n + 1) / 25.);
        let dir = q - p;
        let yaw = Quat::from_rotation_z(dir.y.atan2(dir.x));
        let pitch = Quat::from_rotation_y(-dir.z.atan2(dir.truncate().length()));
        s.obb(
            (p + q) * 0.5 - Vec3::Z * 0.117,
            vec3(dir.length() + 0.035, 1.971, 0.246),
            yaw * pitch,
            [0.654, 0.601, 0.51, 28.],
        );
    }
}
