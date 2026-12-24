//! The short ends of the table open onto the low line between the chairs.
//! The island opposite has a recessed plinth and bookcase facing the table.
use super::{
    cabinets::{knob, panel, pull},
    *,
};
use crate::world::mesh::asset;
use std::f32::consts::PI;

const CHAIR: Paint = [0.69, 0.516, 0.342, 17.];
const CREAM: Paint = [0.97, 0.93, 0.85, 4.];

pub(super) fn build(s: &mut Scene) {
    table(s);
    sideboard(s);
    s.group(Vec3::ZERO, vec3(1.6, 0.08, 0.), 0., island);

    pendant(s, vec3(-2.51, 0.08, 1.76), 0.482, CREAM);
    for x in [0.938, 2.262] {
        pendant(s, vec3(x, 0.08, 1.847), 0.396, CREAM);
    }
    for (x, y) in [
        (-3.64, 1.75),
        (-3.64, -1.62),
        (-0.49, 1.73),
        (2.17, 1.73),
        (3.36, -1.62),
    ] {
        let p = vec3(x, y, 3.044);
        disc(s, p, 0.102, 0.015, LINEN);
        disc(s, p - Vec3::Z * 0.007, 0.073, 0.01, BRASS);
        disc(s, p - Vec3::Z * 0.012, 0.059, 0.007, BULB);
    }
}

fn table(s: &mut Scene) {
    s.solid([-2.5, 0.08, 0.731], [2.30, 1.05, 0.038], OAK);
    // The hem hangs 245 mm on both sides. Align the woven part to the
    // surface of the oak so the bowl and the vase stand on the runner.
    asset::on_base(
        s,
        asset::LOPARE_ID,
        vec3(-3.120, 0.0805, 0.5049),
        Vec3::ONE,
        Quat::IDENTITY,
    );
    asset::on_base(
        s,
        asset::BLOMSTERVAS_ID,
        vec3(-3.115, 0.286, 0.753),
        Vec3::ONE,
        Quat::IDENTITY,
    );
    for side in [-1., 1.] {
        let x = -2.50 + side * 1.04;
        let y = 0.08 + side * 0.425;
        s.solid([x, 0.08, 0.689], [0.045, 0.82, 0.046], CHAIR);
        s.solid([-2.5, y, 0.677], [2.057, 0.049, 0.071], CHAIR);
        for y in [-0.345, 0.505] {
            s.solid([x, y, 0.61], [0.089, 0.089, 0.206], OAK);
            let foot = vec3(x + 0.026 * side, y + (y - 0.08) * 0.051, 0.);
            let join = vec3(x, y, 0.524);
            bar(s, foot, join, 0.070, CHAIR);
            disc(s, join - Vec3::Z * 0.032, 0.082, 0.027, OAK);
            disc(s, foot + Vec3::Z * 0.014, 0.072, 0.028, BRASS);
        }
    }

    for (x, y, angle) in [
        (-3.265, -0.682, -0.068),
        (-2.50, -0.897, 0.042),
        (-1.715, -0.66, -0.025),
        (-3.28, 0.97, 0.046),
        (-2.48, 0.82, -0.04),
        (-1.696, 1.092, -0.232),
    ] {
        let turn = if y > 0. { PI } else { 0. };
        let yaw = Quat::from_rotation_z(turn + angle);
        // Keep chair centres on the seat, independent of the raked back.
        let base = vec3(x, y, 0.) - yaw * Vec3::Y * 0.04306;
        asset::on_base(s, asset::PINNSTOL_ID, base, Vec3::ONE, yaw);
    }
}

fn island(s: &mut Scene) {
    s.solid([0., 0., 0.906], [2.7, 1.14, 0.038], STONE);
    // The 38 mm slab overhangs the two stools by 32 cm.
    s.solid([0., 0.136, 0.066], [2.508, 0.633, 0.132], tint(SAGE, 0.68));
    s.solid([0.153, 0.136, 0.51], [2.27, 0.745, 0.754], tint(SAGE, 0.68));

    for y in [-0.181, 0.453] {
        s.trim([0., y, 0.012], [2.509, 0.008, 0.024], BRASS);
    }
    for y in [-0.243, 0.514] {
        s.trim([0., y, 0.871], [2.601, 0.033, 0.032], SAGE);
        s.trim([0., y, 0.131], [2.601, 0.032, 0.035], SAGE);
        for x in [-1.272, -1.007, 1.271] {
            s.trim([x, y, 0.501], [0.055, 0.034, 0.707], SAGE);
        }
    }
    panel(s, vec3(-1.139, -0.246, 0.501), 0.203, 0.697, SAGE);
    for z in [0.326, 0.676] {
        panel(s, vec3(-0.605, -0.246, z), 0.727, 0.342, SAGE);
        pull(s, vec3(-0.605, -0.246, z + 0.141));
    }
    for x in [0.131, 0.867] {
        panel(s, vec3(x, -0.246, 0.501), 0.727, 0.697, SAGE);
    }
    s.group(Vec3::ZERO, vec3(1.296, 0.136, 0.), FRAC_PI_2, |s| {
        panel(s, vec3(0., 0., 0.507), 0.761, 0.749, SAGE);
    });

    s.group(Vec3::ZERO, vec3(0.132, 0.519, 0.), PI, |s| {
        for sign in [-1., 1.] {
            let outer = sign * 0.832;
            panel(s, vec3(outer, 0., 0.501), 0.543, 0.697, SAGE);
            knob(s, vec3(outer - sign * 0.21, 0., 0.784));
            for (z, h) in [(0.287, 0.271), (0.559, 0.258), (0.773, 0.154)] {
                let p = vec3(sign * 0.277, 0., z);
                panel(s, p, 0.547, h, SAGE);
                pull(s, p + Vec3::Z * (h * 0.5 - 0.031));
            }
        }
        panel(s, vec3(1.271, 0., 0.501), 0.203, 0.697, SAGE);
    });

    s.group(Vec3::ZERO, vec3(-1.3, 0.136, 0.), -FRAC_PI_2, bookcase);

    for x in [0.033, 0.759] {
        asset::on_base(
            s,
            asset::PALL_ID,
            vec3(x, -0.712 + 0.15 * x, 0.),
            Vec3::ONE,
            Quat::from_rotation_z(x * 0.15),
        );
    }
}

fn bookcase(s: &mut Scene) {
    for sign in [-1., 1.] {
        s.solid([0.364 * sign, 0.159, 0.508], [0.039, 0.319, 0.758], SAGE);
        s.trim([0.354 * sign, 0., 0.509], [0.061, 0.029, 0.76], SAGE);
    }
    s.solid([0., 0.314, 0.508], [0.698, 0.016, 0.745], tint(OAK, 0.67));
    for top in [0.18, 0.522, 0.881] {
        s.solid([0., 0.154, top - 0.014], [0.692, 0.305, 0.028], OAK);
    }
    let ochre = [0.783, 0.645, 0.452, 7.];
    let poppy = [0.648, 0.379, 0.245, 7.];
    let indigo = [0.237, 0.269, 0.273, 7.];
    let paper = [0.921, 0.876, 0.761, 7.];
    for (x, h, w, d, title) in [
        (-0.285, 0.299, 0.055, 0.212, indigo),
        (-0.231, 0.282, 0.047, 0.223, ochre),
        (-0.185, 0.275, 0.041, 0.201, poppy),
        (-0.134, 0.298, 0.055, 0.246, paper),
        (-0.078, 0.246, 0.048, 0.186, SAGE),
        (-0.032, 0.241, 0.038, 0.191, indigo),
        (0.006, 0.236, 0.031, 0.186, paper),
    ] {
        let y = 0.281 - d;
        let z = 0.18 + h * 0.5;
        s.solid([x, y + d * 0.5, z], [w, d, h], title);
        s.trim(
            [x, y + d * 0.5, 0.18 + h],
            [w - 0.008, d - 0.014, 0.001],
            paper,
        );
        for dz in [0.022, h - 0.052, h - 0.041] {
            s.trim([x, y, 0.18 + dz], [w * 0.98, 0.002, 0.003], BRASS);
        }
    }
    for (i, title) in [poppy, paper, indigo, ochre].into_iter().enumerate() {
        let z = 0.543 + 0.042 * i as f32;
        let x = -0.137 + 0.013 * (i as f32 * 2.5).sin();
        s.solid([x, 0.172, z], [0.301, 0.217, 0.042], title);
        s.trim([x, 0.178, z], [0.302, 0.202, 0.032], paper);
    }
    asset::on_base(
        s,
        asset::BASILIKA_ID,
        vec3(0.164, 0.089, 0.522),
        Vec3::splat(0.86),
        Quat::IDENTITY,
    );
    asset::on_base(
        s,
        asset::KRUS_ID,
        vec3(0.17, 0.138, 0.18),
        Vec3::ONE,
        Quat::from_rotation_z(-0.31),
    );
}

fn pendant(s: &mut Scene, p: Vec3, d: f32, paint: Paint) {
    let source = Vec3::from_array(asset::PENDEL.pack.size);
    let size = source * (d / source.x);
    asset::variant(
        s,
        asset::PENDEL_ID,
        p + Vec3::Z * size.z * 0.5,
        size,
        Quat::IDENTITY,
        Some(paint),
    );

    let ceiling = p.with_z(3.026);
    disc(s, ceiling, 0.123, 0.047, BRASS);
    bar(s, ceiling, p + Vec3::Z * size.z, 0.007, INK);
}

/// A print facing the island and an oak buffet against the dining wall.
/// Keep the entire length of the wall clear for the return turn.
fn sideboard(s: &mut Scene) {
    asset::on_base(
        s,
        asset::HERBARIUM_ID,
        vec3(-4.779, 0.48, 1.016),
        Vec3::ONE,
        Quat::from_rotation_z(FRAC_PI_2),
    );
    s.group(Vec3::ZERO, vec3(-2.951, 2.811, 0.), 0., |s| {
        let smoke = [0.257, 0.272, 0.236, 26.];
        let fumed = tint(OAK, 0.79);
        s.solid([0., 0.193, 0.493], [1.786, 0.369, 0.672], smoke);
        s.solid([0., 0.184, 0.847], [1.812, 0.41, 0.036], fumed);
        for sign in [-1., 1.] {
            for y in [0.051, 0.349] {
                bar(
                    s,
                    vec3(0.842 * sign, y, 0.),
                    vec3(0.83 * sign, y, 0.16),
                    0.053,
                    smoke,
                );
            }
            panel(s, vec3(0.585 * sign, 0., 0.49), 0.572, 0.638, fumed);
            knob(s, vec3(0.363 * sign, 0., 0.69));
            s.trim([0.882 * sign, 0.185, 0.493], [0.027, 0.366, 0.667], fumed);
        }
        for z in [0.275, 0.49, 0.705] {
            panel(s, vec3(0., 0., z), 0.577, 0.205, fumed);
            pull(s, vec3(0., 0., z + 0.07));
        }
        asset::on_base(
            s,
            asset::SERVERING_ID,
            vec3(0.412, 0.171, 0.865),
            Vec3::splat(0.89),
            Quat::IDENTITY,
        );
        asset::on_base(
            s,
            asset::PELARGON_ID,
            vec3(-0.658, 0.204, 0.865),
            Vec3::splat(1.147),
            Quat::from_rotation_z(1.734),
        );
        let dial = vec3(0., 0.386, 1.794);
        for (radius, depth, width, paint) in [
            (0.27, 0.01, 0.062, fumed),
            (0.245, -0.021, 0.012, BRASS),
            (0.235, -0.029, 0.009, CREAM),
        ] {
            s.batch.cylinder(
                dial + Vec3::Y * depth,
                vec3(2. * radius, 2. * radius, width),
                Quat::from_rotation_x(FRAC_PI_2),
                paint,
            );
        }
        s.collider(dial, vec3(0.493, 0.074, 0.493));
        for n in 0..12_i16 {
            let a = f32::from(n) * PI / 6.;
            let dir = vec3(a.sin(), 0., a.cos());
            rod(
                s,
                dial + dir * 0.19 - Vec3::Y * 0.036,
                dial + dir * 0.219 - Vec3::Y * 0.036,
                0.008,
                smoke,
            );
        }
        let pivot = dial - Vec3::Y * 0.043;
        rod(s, pivot, pivot + vec3(0.111, 0., -0.032), 0.014, smoke);
        rod(s, pivot, pivot - Vec3::Z * 0.177, 0.011, smoke);
        rod(s, pivot, pivot - Vec3::Y * 0.014, 0.022, BRASS);
    });
}
