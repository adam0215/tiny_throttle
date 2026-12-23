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
                wire(s, p - Vec3::Y * 0.144, p + Vec3::Y * 0.144, 0.941, RUBBER);
                wire(s, p - Vec3::Y * 0.151, p + Vec3::Y * 0.151, 0.552, TAR);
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
        let bottom = if open { 6.859 } else { 1.981 };
        s.solid(
            [x, y, (bottom + 8.41) * 0.5],
            [6., 0.176, 8.41 - bottom],
            RED_LEAD,
        );
        if !open {
            // Alternating courses of old tar and new red-lead replacement boards.
            for j in 0..18_u16 {
                let u = f32::from(j);
                let paint = if (i == 1 && j < 3) || (i == 3 && j == 9) {
                    OAK
                } else {
                    weathered(RED_LEAD, 0.89 + 0.126 * (x + u * 3.41).sin())
                };
                s.trim(
                    [x + u * 0.331 - 2.835, y + 0.088 * side, 5.201],
                    [0.319, 0.033, 6.378],
                    paint,
                );
            }
            s.trim([x, y + 0.092 * side, 2.127], [6., 0.118, 0.29], TAR);
            mullions(
                s,
                vec3(x, y + 0.153 * side, 5.681),
                4.832,
                1.536,
                true,
                6,
                SUN_BLEACHED,
            );
            s.trim([x, y + 0.152 * side, 4.855], [4.989, 0.269, 0.097], OAK);
            for z in [2.782, 5.211, 7.713] {
                s.trim([x, y - 0.169 * side, z], [6., 0.159, 0.204], OAK);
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
                if light { GLASS } else { roof },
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
    asset::on_base(s, asset::LAUNCH_ID, at - Vec3::Z * 0.74, Vec3::ONE, rot);
    for (x, y, z, end) in [(-4.008, 1.801, 1.17, 26.), (3.818, 1.317, 1.42, 38.)] {
        let stem = at + rot * vec3(x, y, z);
        let post = vec3(end, -7.72, 2.394);
        catenary(s, stem, post, 0.284, 0.051, OAK);
        catenary(s, stem, post - Vec3::Z * 0.111, 0.346, 0.051, OAK);
    }
}
