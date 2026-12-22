//! Dimensions use the eaves as the top of the rectangular shell. Both roof
//! slopes are solid, leaving precise clearance beneath their projecting tips.
use super::*;

pub(super) fn roof(s: &mut Scene, site: Site, size: Vec3, paint: Paint, tiles: Paint) {
    let [length, width, rise] = size.to_array();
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

fn entrance(s: &mut Scene, site: Site, paint: Paint, tall: bool) {
    let width = if tall { 2.16 } else { 1.02 };
    let sides = if tall { 2.41 } else { 2.14 };
    let center = vec3(-0.039, 0., 0.5 * sides);
    site.trim(s, center, vec3(0.113, width, sides), paint);
    for side in [-1., 1.] {
        site.trim(
            s,
            center + vec3(-0.039, side * (width * 0.5 + 0.04), 0.),
            vec3(0.161, 0.113, sides),
            SNOW,
        );
        if tall {
            let at = center + vec3(-0.084, side * 0.25 * width, 0.);
            let angle = -side * 0.438;
            s.batch.oriented(
                site.at(at),
                vec3(0.046, 0.12, 2.4),
                site.yaw * Quat::from_rotation_x(angle),
                tint(paint, 1.24),
            );
            for h in [-0.97, 0.97] {
                site.trim(
                    s,
                    at + Vec3::Z * h,
                    vec3(0.042, 1.07, 0.111),
                    tint(paint, 1.24),
                );
                site.trim(
                    s,
                    at + vec3(-0.026, side * 0.33, h),
                    vec3(0.044, 0.49, 0.058),
                    IRON,
                );
            }
        }
    }
    if tall {
        site.trim(
            s,
            center + vec3(-0.065, 0., 0.),
            vec3(0.049, 0.065, sides),
            tint(paint, 0.76),
        );
    } else {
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
    }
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
    roof(
        s,
        site.shifted(Vec3::Z * size.z, 0.),
        vec3(
            size.x,
            size.y,
            size.y * (0.353 + 0.046 * (f32::from(serial) * 1.8).cos()),
        ),
        paint,
        roof_color,
    );
    let front = site.shifted(vec3(-size.x * 0.5, 0., 0.), 0.);
    entrance(s, front, accent, true);
    let upper = front.shifted(Vec3::Z * (size.z + 0.42), 0.);
    if matches!(serial, 1 | 2 | 4 | 6 | 7 | 9 | 12) {
        let offset = if serial == 4 { 0.28 } else { 0. };
        upper.trim(s, vec3(-0.02, offset, 0.), vec3(0.045, 1.29, 1.25), TAR);
        for sign in [-1., 1.] {
            let wing = upper.shifted(vec3(-0.08, offset + sign * 0.314, 0.), 0.);
            wing.trim(s, Vec3::ZERO, vec3(0.082, 0.604, 1.194), accent);
            for end in [-1., 1.] {
                wing.trim(
                    s,
                    vec3(-0.055, sign * 0.157, end * 0.422),
                    vec3(0.031, 0.325, 0.048),
                    IRON,
                );
            }
        }
        upper.trim(
            s,
            vec3(-0.096, offset, -0.66),
            vec3(0.231, 1.57, 0.074),
            SNOW,
        );
    } else if serial != 8 {
        sash(s, upper, 0.76, 0.72);
    }
    if matches!(serial, 0 | 3 | 5 | 8 | 11 | 13) {
        sash(s, front.shifted(vec3(0., -1.715, 1.57), 0.), 0.693, 0.894);
    }
    let back = site.shifted(vec3(size.x * 0.5, 0., 0.), PI);
    entrance(s, back.shifted(vec3(0., 0.79, 0.), 0.), accent, false);
    sash(s, back.shifted(vec3(0., -0.79, 1.61), 0.), 0.93, 0.94);
    for sign in [-1., 1.] {
        let at = vec3(sign * size.x * 0.23, sign * size.y * 0.5, 1.75);
        sash(s, site.shifted(at, -sign * FRAC_PI_2), 1.01, 0.98);
    }
    // Projecting lifting beam with iron stay and tackle over the double doors.
    if serial.is_multiple_of(2) {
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

fn porch(s: &mut Scene, site: Site, wide: bool) {
    let half = if wide { 2.85 } else { 1.71 };
    let out = if wide { 2.78 } else { 1.89 };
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
    for i in 0..3u16 {
        let n = f32::from(i);
        site.box_at(
            s,
            vec3(-out - 0.155 - n * 0.31, 0., -0.154 - n * 0.145),
            vec3(0.311, 1.62, 0.158),
            WOOD,
        );
    }
}

pub(super) fn cottage(s: &mut Scene, site: Site, size: Vec3, paint: Paint, serial: u16) {
    let wall = size.z;
    let top = site.shifted(Vec3::Z * wall, 0.);
    let rise = size.y * (0.283 + 0.043 * f32::from(serial % 3));
    let tiles = match serial % 7 {
        0 => SLATE,
        1..=3 => ROOF,
        _ => CLAY,
    };
    site.box_at(
        s,
        vec3(0., 0., -1.355),
        vec3(size.x - 0.16, size.y - 0.16, 2.71),
        GRANITE,
    );
    site.box_at(s, Vec3::Z * wall * 0.5, size, paint);
    fascia(s, site, size);
    roof(s, top, vec3(size.x, size.y, rise), paint, tiles);
    let chimney = vec3(0.27 * size.x, -0.114 * size.y, rise);
    top.box_at(
        s,
        chimney,
        vec3(0.72, 0.67, 2.468),
        [0.41, 0.213, 0.143, 18.],
    );
    top.trim(
        s,
        chimney + 1.285 * Vec3::Z,
        vec3(0.871, 0.799, 0.131),
        SLATE,
    );
    top.trim(s, chimney + 1.381 * Vec3::Z, vec3(0.45, 0.367, 0.077), IRON);
    let front = site.shifted(-Vec3::X * size.x * 0.5, 0.);
    let accent = match serial % 4 {
        0 => OXIDE,
        1 => PINE,
        2 => BLUE,
        _ => SAGE,
    };
    entrance(s, front, accent, false);
    if serial % 3 != 1 {
        porch(s, front, serial.is_multiple_of(3));
    } else {
        front.box_at(s, vec3(-0.41, 0., -0.152), vec3(0.85, 1.807, 0.32), GRANITE);
        front.box_at(
            s,
            vec3(-0.964, 0., -0.33),
            vec3(0.316, 1.807, 0.186),
            GRANITE,
        );
    }
    for sign in [-1., 1.] {
        let end = site.shifted(
            Vec3::X * (size.x * 0.5 * sign),
            if sign > 0. { PI } else { 0. },
        );
        sash(s, end.shifted(Vec3::Z * (wall + 0.56), 0.), 1.13, 1.244);
        let side = site.shifted(Vec3::Y * (size.y * 0.5 * sign), -sign * FRAC_PI_2);
        for y in [-1., 1.] {
            sash(
                s,
                end.shifted(vec3(0., y * size.y * 0.29, 1.566), 0.),
                1.24,
                1.496,
            );
        }
        for y in [-0.335, 0., 0.335] {
            sash(
                s,
                side.shifted(vec3(0., y * size.x, 1.566), 0.),
                1.248,
                1.496,
            );
            if wall > 5. {
                sash(
                    s,
                    side.shifted(vec3(0., y * size.x, 4.259), 0.),
                    1.249,
                    1.199,
                );
            }
        }
    }
    if serial.is_multiple_of(4) {
        // Roof-mounted aerial and three cross-elements.
        let foot = chimney + vec3(-0.409, 0., 0.3);
        top.rod(s, foot, foot + 3.1 * Vec3::Z, 0.044, IRON);
        top.rod(
            s,
            foot + vec3(-0.5, 0., 3.),
            foot + vec3(0.5, 0., 3.),
            0.029,
            ZINC,
        );
        for x in [-0.38, 0., 0.38] {
            top.rod(
                s,
                foot + vec3(x, -0.48, 3.),
                foot + vec3(x, 0.48, 3.),
                0.025,
                ZINC,
            );
        }
    }
}

pub(super) fn chapel(s: &mut Scene, at: Vec3) {
    let site = Site::new(at, 0.26);
    site.box_at(s, -Vec3::Z, vec3(20., 9.2, 2.), GRANITE);
    site.box_at(s, 3.8 * Vec3::Z, vec3(20., 9.2, 7.6), CHALK);
    roof(
        s,
        site.shifted(Vec3::Z * 7.6, 0.),
        vec3(20., 9.2, 4.2),
        CHALK,
        CLAY,
    );
    for side in [-1., 1.] {
        for x in [-6., -2., 2., 6.] {
            let window = site.shifted(vec3(x, side * 4.6, 3.807), -side * FRAC_PI_2);
            sash(s, window, 1.56, 3.89);
            window.rod(s, vec3(-0.07, 0., 1.896), vec3(0., 0., 1.896), 1.55, GLASS);
            window.trim(s, vec3(-0.088, 0., 2.18), vec3(0.035, 0.057, 0.93), SNOW);
        }
    }
    let belfry = site.shifted(vec3(-11., 0., 0.), 0.);
    belfry.box_at(s, vec3(0., 0., 6.5), vec3(5.6, 5.6, 15.1), CHALK);
    belfry.box_at(s, vec3(0., 0., 14.1), vec3(6., 6., 0.36), SLATE);
    entrance(s, belfry.shifted(vec3(-2.8, 0., 0.), 0.), PINE, true);
    for j in 0..4u16 {
        let face = belfry.shifted(Vec3::ZERO, f32::from(j) * FRAC_PI_2);
        face.trim(s, vec3(-2.809, 0., 11.858), vec3(0.11, 1.525, 2.754), TAR);
        for n in 0..11u16 {
            face.trim(
                s,
                vec3(-2.877, 0., 10.615 + 0.246 * f32::from(n)),
                vec3(0.092, 1.533, 0.136),
                WOOD,
            );
        }
        face.rod(
            s,
            vec3(-2.864, 0., 8.81),
            vec3(-2.809, 0., 8.81),
            2.01,
            SLATE,
        );
        face.trim(s, vec3(-2.9, 0., 9.131), vec3(0.062, 0.048, 0.707), OCHRE);
        face.trim(s, vec3(-2.9, 0.26, 8.81), vec3(0.062, 0.53, 0.059), OCHRE);
    }
    // Seamed copper spire.
    for i in 0..32u16 {
        let n = f32::from(i);
        let w = 5.52 * (1. - n / 32.);
        belfry.box_at(
            s,
            vec3(0., 0., 14.401 + n * 0.228),
            vec3(w, w, 0.235),
            COPPER,
        );
    }
    belfry.rod(s, Vec3::Z * 21.59, Vec3::Z * 23.69, 0.132, OCHRE);
    belfry.rod(
        s,
        vec3(0., -0.53, 23.03),
        vec3(0., 0.53, 23.03),
        0.134,
        OCHRE,
    );
}
