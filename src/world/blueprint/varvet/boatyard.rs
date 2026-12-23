//! Before the steel works, launches were hauled out here on timber ways.
//! The sheds follow the older pier line and open at both ends over water.
use super::*;
use crate::world::mesh::asset;

pub(super) const ORIGIN: Vec3 = vec3(-129.1, -116., 0.);
pub(super) const YAW: f32 = 0.272;
const RED_LEAD: Paint = [0.613, 0.206, 0.134, 26.];
const SUN_BLEACHED: Paint = [0.685, 0.621, 0.504, 17.];
const TAR: Paint = [0.224, 0.176, 0.14, 17.];
const VERDIGRIS: Paint = [0.239, 0.355, 0.309, 19.];

pub(super) fn build(s: &mut Scene) {
    s.group(Vec3::ZERO, ORIGIN, YAW, |s| {
        stair(s);
        for side in [-1., 1.] {
            landing(s, side);
            wall(s, side);
        }
        for i in 0..=4_u16 {
            truss(s, 14. + f32::from(i) * 6., i);
        }
        for x in [14., 38.] {
            gable(s, x);
        }
        joinery(s);
        gear(s);
        lifting_rail(s);
        for (x, y, angle) in [(41., -4.83, 0.18), (16.71, 5.62, -1.578)] {
            asset::on_base(
                s,
                asset::WINCH_ID,
                vec3(x, y, 1.99),
                Vec3::ONE,
                Quat::from_rotation_z(angle),
            );
        }
        launch(s);
    });
}

fn stair(s: &mut Scene) {
    let a = vec3(1.38, 5.86, 7.);
    let b = vec3(11.04, 5.86, 1.967);
    let angle = ((a.z - b.z) / (b.x - a.x)).atan();
    s.obb(
        (a + b) * 0.5 - Vec3::Z * 0.14,
        vec3(a.distance(b), 1.58, 0.18),
        Quat::from_rotation_y(angle),
        OAK,
    );
    for j in 1..=28_u16 {
        let t = f32::from(j) / 28.;
        s.batch
            .block(a.lerp(b, t), vec3(0.376, 1.59, 0.085), SUN_BLEACHED);
    }
    for y in [-0.784, 0.784] {
        let offset = Vec3::Y * y;
        girder(
            s,
            a + offset - Vec3::Z * 0.095,
            b + offset - Vec3::Z * 0.095,
            0.186,
            VERDIGRIS,
        );
        handrail(s, a + offset, b + offset, 6, ZINC);
    }
}

fn landing(s: &mut Scene, side: f32) {
    let (a, b) = if side < 0. { (9.5, 47.6) } else { (7.4, 43.1) };
    let mid = (a + b) * 0.5;
    s.solid([mid, side * 5.87, 1.857], [b - a, 4.437, 0.22], OAK);
    for line in 0..16_u16 {
        let u = f32::from(line);
        let y = side * (3.785 + 0.278 * u);
        let joint = 17. + (u * 7.67 + side).sin() * 3.77;
        for (start, end) in [(a, joint), (joint, 31.52), (31.52, b)] {
            let paint = weathered(SUN_BLEACHED, 0.77 + 0.123 * (0.78 * start + 1.47 * u).sin());
            s.trim(
                [(start + end) * 0.5, y, 1.962],
                [end - start - 0.017, 0.266, 0.056],
                paint,
            );
        }
    }
    for y in [3.89, 7.72] {
        s.solid([mid, side * y, 1.559], [b - a, 0.28, 0.39], TAR);
        for x in [10.26, 14., 20., 26., 32., 38., b - 0.638] {
            let p = vec3(x, side * y, -0.62);
            let above = if y > 5. { 3.19 } else { 2.45 };
            pipe(s, p, p + Vec3::Z * above, 0.443, TAR);
            column(
                s,
                p + Vec3::Z * 1.04,
                0.232,
                0.39,
                [0.251, 0.275, 0.167, 19.],
            );
            column(s, p + Vec3::Z * (above - 0.077), 0.241, 0.154, IRON);
            if y > 5. {
                column(s, p + Vec3::Z * (above + 0.012), 0.217, 0.032, SUN_BLEACHED);
            }
        }
        if y > 5. {
            s.trim([mid, side * 8.01, 1.38], [b - a, 0.193, 0.332], TAR);
            for x in [12.87, 18.1, 23.88, 27.1, 33.14, 36., 41.52] {
                let p = vec3(x, side * 8.138, 1.11 + 0.204 * (x * 4.841).cos());
                // Open tyre centre and two chains through the sidewall.
                let rim = |i: u16| {
                    let (u, v) = (TAU * f32::from(i) / 14.).sin_cos();
                    p + vec3(0.377 * u, 0.031 * v, 0.377 * v)
                };
                for j in 0..14 {
                    let a = rim(j);
                    let b = rim(j + 1);
                    wire(s, a.lerp(b, -0.164), a.lerp(b, 1.164), 0.226, RUBBER);
                }
                for dx in [-0.192, 0.192] {
                    wire(
                        s,
                        p + vec3(dx, 0., 0.377),
                        vec3(x + dx, side * 7.991, 1.961),
                        0.039,
                        OAK,
                    );
                }
            }
        }
    }
    for x in [13., 19., 25., 31., 37., b - 0.48] {
        s.solid([x, side * 5.887, 1.594], [0.244, 4.118, 0.296], OAK);
    }
    let post = vec3(b - 0.5, side * 3.989, 1.987);
    pipe(s, post, post + Vec3::Z * 1.133, 0.171, CREAM);
    column(
        s,
        post + Vec3::Z * 1.191,
        0.142,
        0.169,
        if side < 0. { BEACON } else { WARM },
    );
}

fn wall(s: &mut Scene, side: f32) {
    let y = 7.02 * side;
    for i in 0..4_u16 {
        let x = 17. + f32::from(i) * 6.;
        let open = if side < 0. {
            i == 2
        } else {
            matches!(i, 0 | 3)
        };
        let bottom = if open { 6.859 } else { 6.449 };
        s.solid(
            [x, y, (bottom + 8.41) * 0.5],
            [6., 0.176, 8.41 - bottom],
            RED_LEAD,
        );
        if !open {
            // The true opening includes a reveal on both sides. Split the
            // replacement boards so no planks extend behind the new glass.
            s.solid([x, y, 3.447], [6., 0.176, 2.932], RED_LEAD);
            for dx in [-2.708, 2.708] {
                s.solid([x + dx, y, 5.681], [0.584, 0.176, 1.536], RED_LEAD);
            }
            for j in 0..18_u16 {
                let u = f32::from(j);
                let xx = x + (u - 8.5) / 3.;
                let paint = if (i == 1 && j < 3) || (i == 3 && j == 9) {
                    OAK
                } else {
                    weathered(RED_LEAD, 0.89 + 0.126 * (x + u * 3.41).sin())
                };
                let yy = y + side * (0.092 + 0.011 * (u * 1.8).cos());
                for (z, h) in [(3.458, 2.862), (7.432, 1.914)] {
                    s.trim([xx, yy, z], [0.319, 0.033, h], paint);
                }
                if j == 0 || j == 17 {
                    s.trim([xx, yy, 5.681], [0.319, 0.033, 1.61], paint);
                }
            }
            s.trim([x, y + 0.092 * side, 2.127], [6., 0.118, 0.29], TAR);
            window(
                s,
                vec3(x, y + 0.021 * side, 5.681),
                [4.832, 1.536],
                true,
                6,
                SUN_BLEACHED,
                PANE,
            );
            for dx in [-2.45, 2.45] {
                s.trim(
                    [x + dx, y + 0.104 * side, 5.681],
                    [0.146, 0.139, 1.628],
                    CREAM,
                );
            }
            s.trim([x, y + 0.152 * side, 4.855], [5.038, 0.278, 0.111], OAK);
            s.trim(
                [x, y + 0.174 * side, 6.52],
                [5.137, 0.347, 0.062],
                VERDIGRIS,
            );
            for z in [2.782, 4.81, 7.713] {
                s.trim([x, y - 0.169 * side, z], [6., 0.159, 0.204], OAK);
            }
            if i == 1 && side < 0. {
                let patch = vec3(x + 1.212, y + side * 0.141, 5.294);
                s.trim(patch.into(), [0.81, 0.056, 0.763], OAK);
                for dx in [-0.283, 0.283] {
                    let bolt = patch + Vec3::X * dx;
                    wire(s, bolt, bolt + Vec3::Y * side * 0.058, 0.066, ZINC);
                }
            }
        } else {
            s.solid([x, y, 6.821], [6., 0.364, 0.262], OAK);
            s.trim([x, y - 0.267 * side, 7.19], [6., 0.486, 0.467], VERDIGRIS);
            for j in 0..5_u16 {
                s.trim(
                    [x, y - 0.572 * side, 6.99 + f32::from(j) * 0.076],
                    [5.66, 0.095, 0.053],
                    ZINC,
                );
            }
        }
    }
    wire(
        s,
        vec3(13.52, side * 7.84, 8.32),
        vec3(38.48, side * 7.84, 8.32),
        0.206,
        VERDIGRIS,
    );
    for x in [14.32, 37.76] {
        let at = vec3(x, side * 7.286, 8.09);
        wire(s, at, at - Vec3::Z * 6.02, 0.176, VERDIGRIS);
        wire(s, at, vec3(x, side * 7.849, 8.32), 0.176, VERDIGRIS);
        for dz in [0.71, 2.988, 5.624] {
            column(s, at - Vec3::Z * dz, 0.107, 0.092, IRON);
        }
    }
}

fn truss(s: &mut Scene, x: f32, index: u16) {
    let ridge = vec3(x, 0., 11.281);
    s.solid([x, 0., 7.834], [0.26, 14.33, 0.371], OAK);
    for side in [-1., 1.] {
        let at = vec3(x, side * 6.747, 1.962);
        girder(s, at, at + Vec3::Z * 6.821, 0.364, TAR);
        s.trim([x, at.y, 2.431], [0.397, 0.404, 0.925], ZINC);
        girder(
            s,
            vec3(x, at.y, 5.666),
            vec3(x, side * 4.687, 7.792),
            0.192,
            OAK,
        );
        girder(s, ridge, vec3(x, side * 7.783, 8.315), 0.264, OAK);
        girder(
            s,
            vec3(x, 0., 7.97),
            vec3(x, side * 3.797, 9.786),
            0.157,
            OAK,
        );
        if index == 4 {
            continue;
        }
        let rot = Quat::from_rotation_x(-side * 0.381_f32.atan());
        let at = |y| vec3(x + 3., side * y, 11.431 - 0.381 * y);
        let z = rot * Vec3::Z;
        let roof = if side > 0. && index == 1 {
            VERDIGRIS
        } else {
            ROOF
        };
        for (a, b) in [(0., 1.97), (1.97, 4.36), (4.36, 7.831)] {
            let light = a == 1.97 && (index == 2 || index == 1);
            if light && side > 0. && index == 2 {
                continue;
            }
            let p = at((a + b) * 0.5);
            let width = (b - a) * 1.07;
            s.obb(
                p,
                vec3(6., width, 0.113),
                rot,
                if light { PANE } else { roof },
            );
            for i in 0..7_i16 {
                let offset = Vec3::X * (f32::from(i) - 3.) * 0.984;
                s.batch
                    .oriented(p + offset + z * 0.076, vec3(0.057, width, 0.078), rot, IRON);
            }
        }
        s.batch
            .oriented(at(7.43) - z * 0.148, vec3(6., 0.224, 0.242), rot, TAR);
    }
}

fn gable(s: &mut Scene, x: f32) {
    let sign = if x < 26. { -1. } else { 1. };
    let position = vec3(x, 0., 9.879);
    s.batch.gable(
        position,
        vec3(0.237, 14.46, 2.938),
        Quat::IDENTITY,
        RED_LEAD,
    );
    for j in 0..6_i16 {
        let t = (f32::from(j) + 0.5) / 6.;
        s.collider(
            vec3(x, 0., 8.41 + 2.938 * t),
            vec3(0.237, 14.46 * (1. - t), 2.938 / 6.),
        );
    }
    s.solid([x, 0., 8.181], [0.236, 14.46, 0.489], RED_LEAD);
    for side in [-1., 1.] {
        let p = vec3(x + sign * 0.14, side * 7.937, 8.456);
        girder(s, p, vec3(p.x, 0., 11.584), 0.159, SUN_BLEACHED);
        s.solid([x, side * 5.669, 4.919], [0.206, 2.782, 5.887], RED_LEAD);
        s.trim(
            [x + sign * 0.124, side * 4.274, 4.956],
            [0.139, 0.239, 5.946],
            SUN_BLEACHED,
        );
        // Sliding doors overlap the side panels at rest.
        s.trim(
            [x + sign * 0.184, side * 5.854, 4.738],
            [0.164, 2.653, 5.476],
            weathered(RED_LEAD, 0.81),
        );
        for z in [2.311, 7.109] {
            s.trim(
                [x + sign * 0.278, side * 5.854, z],
                [0.096, 2.633, 0.146],
                OAK,
            );
        }
        let a = vec3(x + sign * 0.289, side * 4.633, 2.31);
        girder(s, a, a + vec3(0., side * 2.503, 4.79), 0.119, OAK);
        // A pair of loaded bogies runs on the projecting flat bar.
        for offset in [4.871, 6.842] {
            let p = vec3(x + sign * 0.306, side * offset, 7.586);
            wire(s, p - Vec3::X * 0.184, p + Vec3::X * 0.184, 0.372, IRON);
            s.trim(
                (p + vec3(sign * 0.134, 0., -0.261)).into(),
                [0.099, 0.139, 0.771],
                VERDIGRIS,
            );
            for dz in [0., -0.443, -0.584] {
                let head = p + vec3(sign * 0.171, 0., dz);
                wire(s, head, head + Vec3::X * sign * 0.069, 0.104, ZINC);
            }
        }
        let pull = vec3(x + sign * 0.428, side * 4.861, 3.241);
        for dz in [-0.229, 0.229] {
            let p = pull + Vec3::Z * dz;
            wire(s, p - Vec3::X * sign * 0.195, p, 0.061, IRON);
        }
        wire(s, pull - Vec3::Z * 0.23, pull + Vec3::Z * 0.23, 0.078, IRON);
    }
    s.trim([x + sign * 0.29, 0., 7.569], [0.152, 14.69, 0.173], IRON);
    mullions(
        s,
        vec3(x + sign * 0.198, 0., 9.375),
        4.335,
        1.162,
        false,
        5,
        SUN_BLEACHED,
    );
}

fn joinery(s: &mut Scene) {
    let cx = 22.991;
    let cy = -6.089;
    s.solid([cx, cy, 2.854], [4.266, 1.091, 0.187], OAK);
    for (i, paint) in (0_u16..).zip([SUN_BLEACHED, OAK, SUN_BLEACHED, OAK]) {
        s.trim(
            [cx, cy - 0.397 + f32::from(i) * 0.264, 2.951],
            [4.283, 0.253, 0.059],
            paint,
        );
    }
    for dx in [-1.854, 0.63, 1.887] {
        for dy in [-0.411, 0.411] {
            let p = vec3(cx + dx, cy + dy, 2.391);
            s.solid(p.into(), [0.147, 0.147, 0.802], TAR);
            s.trim((p - Vec3::Z * 0.324).into(), [0.174, 0.176, 0.148], ZINC);
        }
        s.trim([cx + dx, cy, 2.139], [0.154, 0.87, 0.138], OAK);
    }
    s.trim([cx, cy + 0.431, 2.743], [4.018, 0.128, 0.282], OAK);
    for z in [2.209, 2.298, 2.379] {
        s.trim([cx - 0.381, cy, z], [2.616, 0.372, 0.08], SUN_BLEACHED);
    }
    // Forged jaws, screw, an off-centre sliding handle and a small anvil.
    let p = vec3(21.54, cy + 0.319, 2.975);
    column(s, p + Vec3::Z * 0.044, 0.186, 0.101, IRON);
    for dy in [0., 0.268] {
        let jaw = p + vec3(0., dy, 0.189);
        s.trim(jaw.into(), [0.171, 0.119, 0.241], VERDIGRIS);
        s.trim((jaw + Vec3::Z * 0.123).into(), [0.257, 0.126, 0.071], IRON);
        s.trim((jaw + Vec3::Z * 0.159).into(), [0.237, 0.119, 0.02], ZINC);
    }
    let nose = p + vec3(0., 0.479, 0.122);
    wire(s, nose - Vec3::Y * 0.61, nose, 0.087, ZINC);
    let handle = vec3(0.127, 0., 0.203);
    wire(s, nose - handle, nose + handle * 0.418, 0.025, IRON);
    for place in [nose - handle, nose + handle * 0.418] {
        column(s, place, 0.027, 0.045, RUST);
    }
    // Half-models and sections hang above the bench. Their waterlines
    // run along the grain and the changing chord follows the carved bow.
    for (x, z, width) in [(23.013, 4.397, 2.412), (22.638, 3.809, 1.917)] {
        s.trim([x, -6.896, z], [width + 0.264, 0.102, 0.477], TAR);
        for i in -5..=5_i16 {
            let u = f32::from(i) / 5.;
            let h = 0.221 * (1. - 0.859 * u * u);
            let y = -6.857 + h * 0.38;
            s.trim(
                [x + u * width / 2.2, y, z + 0.042 * u * u],
                [width / 11., h, h],
                SUN_BLEACHED,
            );
            s.trim(
                [x + u * width / 2.2, y + h * 0.5, z],
                [width / 11., 0.022, 0.029],
                RED_LEAD,
            );
        }
    }
    for (x, y, radius, height, paint) in [
        (24.28, -6.234, 0.152, 0.306, RED),
        (24.63, -5.951, 0.114, 0.209, CREAM),
        (23.93, -6.431, 0.073, 0.161, TEAL),
        (24.26, -5.847, 0.115, 0.241, VERDIGRIS),
    ] {
        let base = vec3(x, y, 2.98);
        column(s, base + Vec3::Z * height * 0.5, radius, height, paint);
        column(s, base + Vec3::Z * height, radius + 0.009, 0.022, ZINC);
    }
}

fn gear(s: &mut Scene) {
    // The drying rack holds cut oak and dark tarred beams.
    for x in [21.367, 24.691, 28.36, 30.653] {
        let top = vec3(x, 6.789, 5.471);
        pipe(s, top - Vec3::Z * 3.493, top, 0.132, TEAL);
        for z in [2.437, 3.28, 4.11] {
            let foot = vec3(x, 6.788, z);
            girder(s, foot, foot - Vec3::Y * 1.013, 0.084, VERDIGRIS);
            girder(
                s,
                foot - Vec3::Z * 0.419,
                foot - Vec3::Y * 0.669,
                0.072,
                IRON,
            );
        }
    }
    for (x, length, z, paint) in [
        (25.93, 10.161, 2.558, OAK),
        (23.58, 5.581, 3.372, SUN_BLEACHED),
        (28.412, 4.861, 3.372, TAR),
        (25.441, 6.817, 4.201, OAK),
    ] {
        let height = if z < 3. { 0.159 } else { 0.101 };
        for j in 0..4_u16 {
            let n = f32::from(j);
            s.solid(
                [x + 0.134 * n.cos(), 6.541 - n * 0.202, z],
                [length + n * 0.115, 0.188, height],
                weathered(paint, 1. - n * 0.052),
            );
        }
    }
    for y in [-5.368, 5.427] {
        let a = vec3(14., y, 7.774);
        let b = vec3(20., y, 7.774);
        catenary(s, a, b, 0.486, 0.061, RUBBER);
        wire(s, a - Vec3::Z * 0.226, a, 0.084, IRON);
        column(s, a - Vec3::Z * 0.272, 0.165, 0.111, VERDIGRIS);
        column(s, a - Vec3::Z * 0.393, 0.081, 0.182, WARM);
    }
}

fn lifting_rail(s: &mut Scene) {
    for z in [7.187, 7.596] {
        s.trim([26., 0., z], [27.66, 0.409, 0.094], VERDIGRIS);
    }
    s.solid([26., 0., 7.401], [27.62, 0.111, 0.411], VERDIGRIS);
    s.solid([25.58, 0., 7.061], [0.908, 0.832, 0.288], CRANE);
    cranes::pulley(
        s,
        vec3(25.58, 0., 7.063),
        5.052,
        Quat::IDENTITY,
        Quat::from_rotation_z(-0.141),
        0.547,
    );
    for x in [17.71, 24.16, 33.53] {
        let p = vec3(x, 4.27, 7.079);
        wire(s, p, p + Vec3::Z * 2.481, 0.034, IRON);
        column(s, p, 0.254, 0.134, ZINC);
        column(s, p - Vec3::Z * 0.091, 0.212, 0.056, WARM);
    }
}

fn launch(s: &mut Scene) {
    let at = vec3(31.58, -10.918, 0.);
    let rot = Quat::from_rotation_z(-0.085);
    // The outboards put the compiled centre 173 mm aft of the loft datum.
    // Preserve the original axes for the lines tied to the deck cleats.
    asset::on_base(
        s,
        asset::LAUNCH_ID,
        at + rot * vec3(-0.172864, 0., -0.74),
        Vec3::ONE,
        rot,
    );
    for (x, y, z, end) in [(-4.008, 1.801, 1.17, 26.), (3.818, 1.317, 1.42, 38.)] {
        let stem = at + rot * vec3(x, y, z);
        let post = vec3(end, -7.72, 2.394);
        catenary(s, stem, post, 0.284, 0.051, OAK);
        catenary(s, stem, post - Vec3::Z * 0.111, 0.346, 0.051, OAK);
    }
}
