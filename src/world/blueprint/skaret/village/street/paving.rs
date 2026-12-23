//! The street drains to the harbour. The house side has a narrow raised
//! walk, the dry stone side keeps a gravel verge between the garden gates.
use super::*;

const KERB: Paint = [0.746, 0.704, 0.641, 21.];
const GUTTER: Paint = [0.552, 0.543, 0.519, 28.];
const WALK: Paint = [0.647, 0.591, 0.502, 28.];
const CHIP: Paint = [0.551, 0.474, 0.379, 25.];
const REPAIR: Paint = [0.483, 0.461, 0.452, 28.];

fn drop(x: f32, side: f32) -> f32 {
    let ports = if side > 0. {
        &[
            -67., -55.72, -40.1, -24., -13., -4., 21., 36., 49., 60.66, 67.,
        ][..]
    } else {
        &[-31., 40.][..]
    };
    let mut distance = (x - 5.).abs() - 2.53;
    for &access in ports {
        let half = if side > 0. { 0.681 } else { 1.564 };
        distance = distance.min((x - access).abs() - half);
    }
    smooth((distance + 0.23) / 0.82)
}

fn drain(s: &mut Scene, at: Site) {
    // Cast-iron grate with a rusted frame, recessed bars and two bolts.
    at.trim(s, Vec3::Z * 0.003, vec3(0.633, 0.296, 0.029), IRON);
    at.trim(s, Vec3::Z * 0.017, vec3(0.552, 0.256, 0.009), CABLE);
    for slot in -4i16..=4 {
        at.trim(
            s,
            vec3(0.061 * f32::from(slot), 0., 0.027),
            vec3(0.023, 0.266, 0.015),
            SLATE,
        );
    }
    for end in [-1., 1.] {
        let p = Vec3::X * 0.29 * end;
        at.rod(s, p, p + Vec3::Z * 0.026, 0.024, ZINC);
    }
}

fn verge(s: &mut Scene, site: Site, seed: &mut Seed, side: f32) {
    let shade = seed.range(0.71, 1.14);
    for _ in 0..4 {
        let h = seed.range(0.048, 0.198);
        let y = side * seed.range(0.121, 0.193);
        let foot = site.at(vec3(seed.range(-0.174, 0.192), y, 0.));
        s.batch.tuft(
            foot,
            vec3(0.168, 0.139, h),
            Quat::from_rotation_z(seed.range(0., TAU)),
            tint(GARDEN, shade),
        );
    }
}

fn edge(s: &mut Scene, site: Site, len: f32, side: f32, seed: &mut Seed) {
    let axis = side * Vec3::Y;
    let run = site.shifted(axis * 2.35, 0.);
    let gutter = site.shifted(axis * 2.092 - Vec3::Z * 0.022, 0.);
    gutter.box_at(s, -Vec3::Z * 0.064, vec3(len + 0.445, 0.364, 0.128), GUTTER);
    let at = gutter.shifted(Vec3::X * seed.range(-0.36, -0.133) * len, 0.);
    drain(s, at);
    let mut a = -len * 0.5;
    let end = 0.5 * len;
    while a < end - 0.001 {
        let d = seed.range(0.795, 1.522);
        let b = if end - a < d + 0.413 { end } else { a + d };
        let mid = run.shifted(Vec3::X * (a + b) * 0.5, 0.);
        let exposure = drop(mid.origin.x, side);
        let height = 0.013 + 0.079 * exposure + seed.range(-0.005, 0.006);
        let w = b - a;
        let stone = tint(KERB, seed.range(0.876, 1.069));
        // Individual dressed blocks and chipped bevels. The sidewalk drops
        // with each ramp, including the arch and the two private driveways.
        mid.box_at(
            s,
            Vec3::Z * (height - 0.103),
            vec3(w - 0.011, 0.199, 0.206),
            stone,
        );
        let q = mid.yaw * Quat::from_rotation_x(side * 0.65);
        s.batch.oriented(
            mid.at(vec3(0., -side * 0.098, height - 0.018)),
            vec3(w - 0.017, 0.047, 0.039),
            q,
            tint(stone, 1.081),
        );
        let width = if side > 0. { 0.329 } else { 1.226 };
        let walk = mid.shifted(axis * (0.092 + 0.5 * width), 0.);
        let surface = if exposure < 0.24 {
            REPAIR
        } else if side > 0. {
            CHIP
        } else {
            WALK
        };
        let top = height - 0.011;
        walk.box_at(
            s,
            Vec3::Z * (top - 0.087),
            vec3(w + 0.009, width, 0.174),
            tint(surface, seed.range(0.94, 1.053)),
        );
        if exposure > 0.8 && seed.range(0., 1.) > 0.62 {
            verge(s, mid.shifted(Vec3::Z * top, 0.), seed, side);
        }
        a = b;
    }
}

fn cover(s: &mut Scene, site: Site) {
    let rim = site.shifted(Vec3::Z * 0.007, 0.189);
    for (z, d, paint) in [
        (0., 0.812, GRANITE),
        (0.007, 0.721, IRON),
        (0.014, 0.659, SLATE),
    ] {
        rim.rod(s, Vec3::Z * (z - 0.025), Vec3::Z * z, d, paint);
    }
    for i in -4i16..=4 {
        let dx = f32::from(i) * 0.061;
        let len = 2. * (0.091 - dx * dx).sqrt();
        rim.trim(s, vec3(dx, 0., 0.016), vec3(0.023, len, 0.009), IRON);
    }
    for sign in [-1., 1.] {
        let p = vec3(0., sign * 0.264, 0.022);
        rim.trim(s, p, vec3(0.085, 0.031, 0.006), CABLE);
    }
}

pub(super) fn road(s: &mut Scene) {
    let mut seed = Seed(28_719_263);
    for (i, &[a, b]) in (0u16..).zip(LINE.array_windows()) {
        let run = at((a.0 + b.0) * 0.5);
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        let z = f32::from(i % 2) * 0.003;
        let run = run.shifted(Vec3::Z * z, 0.);
        run.box_at(
            s,
            Vec3::Z * (-0.081),
            vec3(len + 0.516, 3.858, 0.162),
            tint(SETTS, seed.range(0.93, 1.063)),
        );
        for side in [-1., 1.] {
            edge(s, run, len, side, &mut seed);
        }
    }
    // A row of headers separates the newer infill from the old street.
    for (x, w) in [(-31., 3.06), (5., 4.431), (40., 2.81)] {
        let p = at(x);
        p.trim(s, Vec3::Z * 0.008, vec3(w, 4.335, 0.016), WALK);
        for side in [-1., 1.] {
            p.trim(
                s,
                vec3(0.5 * side * w, 0., 0.011),
                vec3(0.163, 4.285, 0.027),
                GUTTER,
            );
        }
    }
    for (x, y) in [
        (-63.2, 0.625),
        (-36.27, -0.483),
        (-7.268, 0.946),
        (15.651, -1.147),
        (51.76, 0.53),
        (69.757, -0.376),
    ] {
        cover(s, at(x).shifted(Vec3::Y * y, x * 0.232));
    }
}
