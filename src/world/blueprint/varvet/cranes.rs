//! The heavy lift gantry follows the two dockside rails. The two
//! slewing cranes face different ways and carry different boom angles.
use super::*;

pub(super) fn build(s: &mut Scene) {
    gantry(s, 6.);
    luffing_crane(s, vec3(-89., -65., 7.), 0.86, 0.51, OXIDE);
    luffing_crane(s, vec3(106., -65., 7.), 3.92, 0.87, CRANE);
}

fn gantry(s: &mut Scene, x: f32) {
    for sign in [-1., 1.] {
        let y = -33. + 21.35 * sign;
        let base = vec3(x, y, 7.);
        for face in [-1., 1.] {
            let at = base + Vec3::X * 7.9 * face;
            s.solid((at + Vec3::Z * 1.12).into(), [6.1, 3.04, 1.39], CRANE);
            for wheel in [-1., 1.] {
                let axle = at + vec3(wheel * 2.045, 0., 0.623);
                for side in [-1., 1.] {
                    let p = axle + Vec3::Y * side * 1.258;
                    wire(s, p - Vec3::Y * 0.473, p + Vec3::Y * 0.473, 1.21, IRON);
                    wire(s, p - Vec3::Y * 0.586, p + Vec3::Y * 0.586, 0.453, ROOF);
                }
            }
            s.trim((at + Vec3::Z * 1.9).into(), [6.43, 3.24, 0.26], RUST);
            let low = at + Vec3::Z * 1.92;
            let high = vec3(x + face * 2.21, y, 51.58);
            girder(s, low, high, 2.01, CRANE);
            for side in [-1., 1.] {
                let off = Vec3::Y * side * 1.04;
                girder(s, low + off, high + off, 0.165, YELLOW);
            }
            for i in 1..8_u16 {
                let p = low.lerp(high, f32::from(i) * 0.125);
                s.batch.block(p, vec3(2.31, 2.28, 0.22), RUST);
            }
            s.trim((at + Vec3::Z * 2.87).into(), [2.26, 2.21, 1.2], IRON);
            girder(
                s,
                high - Vec3::Z * 6.,
                high + Vec3::Y * sign * 6.,
                1.21,
                CRANE,
            );
            girder(
                s,
                high - Vec3::Z * 6.,
                high - Vec3::Y * sign * 6.,
                1.21,
                CRANE,
            );
        }
        let apex = vec3(x, y, 40.);
        s.solid(apex.into(), [8.3, 1.72, 1.21], CRANE);
        for side in [-1., 1.] {
            girder(
                s,
                apex + Vec3::X * side * 3.67,
                vec3(x - side * 2.3, y, 51.7),
                0.567,
                CRANE,
            );
        }
        // Three rest landings on the ladder side. Keep the centre of the
        // portal open right up to the knee brace.
        for n in 0..3_u16 {
            let foot = vec3(
                x + 7.82 - f32::from(n) * 1.39,
                y + 1.37,
                9.25 + 10. * f32::from(n),
            );
            let head = foot + vec3(-1.39, 0., 10.);
            for dx in [-0.38, 0.38] {
                wire(s, foot + Vec3::X * dx, head + Vec3::X * dx, 0.088, CREAM);
            }
            for i in 0..29_u16 {
                let p = foot.lerp(head, f32::from(i) / 29.);
                s.batch.block(p, vec3(0.82, 0.059, 0.058), CREAM);
            }
            s.trim((head + Vec3::Y * 0.35).into(), [2.37, 1.39, 0.15], IRON);
            handrail(
                s,
                head + vec3(-1.14, 0.97, 0.),
                head + vec3(1.14, 0.97, 0.),
                2,
                YELLOW,
            );
        }
    }

    for side in [-1., 1.] {
        let girder_x = x + side * 2.21;
        s.solid([girder_x, -33., 53.7], [1.84, 59., 4.7], CRANE);
        for z in [51.52, 55.926] {
            s.trim([girder_x, -33., z], [2.12, 59.221, 0.29], YELLOW);
        }
        for i in -11..=11_i16 {
            let y = -33. + f32::from(i) * 2.56;
            s.trim([girder_x, y, 53.7], [2.04, 0.129, 4.412], RUST);
            if i % 2 == 0 {
                s.trim([girder_x, y, 51.29], [0.61, 1.61, 0.17], IRON);
                s.trim([girder_x, y, 51.19], [0.413, 1.26, 0.072], WARM);
            }
        }
        for y in [-62.2, -3.8] {
            s.trim([girder_x, y, 56.35], [0.41, 0.41, 0.68], IRON);
            column(s, vec3(girder_x, y, 56.78), 0.162, 0.221, BEACON);
        }
        let path = girder_x + side * 1.72;
        s.solid([path, -33., 52.31], [1.68, 58.8, 0.21], TEAL);
        handrail(
            s,
            vec3(path + side * 0.714, -62., 52.41),
            vec3(path + side * 0.714, -4., 52.41),
            29,
            CREAM,
        );
        let letter = vec3(girder_x + side * 1.049, -33., 54.19);
        s.batch.block(letter, vec3(0.19, 9.75, 2.19), OXIDE);
        // Faded chevrons, visible from both ends of the dock.
        for i in -2..=2_i16 {
            let p = letter + vec3(side * 0.108, f32::from(i) * 1.68, 0.);
            for sign in [-1., 1.] {
                s.batch.oriented(
                    p + Vec3::Z * 0.419 * sign,
                    vec3(0.077, 0.56, 1.19),
                    Quat::from_rotation_x(sign * 0.64 * side),
                    CREAM,
                );
            }
        }
    }
    let y = -40.;
    s.solid([x, y, 56.61], [7.13, 7.24, 1.06], IRON);
    s.solid([x, y, 58.36], [5.41, 5.63, 2.61], CREAM);
    s.trim([x, y, 59.79], [5.68, 5.92, 0.31], ROOF);
    for dy in [-1.6, 0., 1.6] {
        s.vent(vec3(x + dy, y - 2.83, 58.63));
    }
    s.solid([x - 3.98, y, 49.05], [3.137, 4.57, 3.41], YELLOW);
    s.trim([x - 3.98, y, 50.77], [3.39, 4.84, 0.24], CRANE);
    for dx in [-1.57, 1.57] {
        mullions(s, vec3(x - 3.98 + dx, y, 49.17), 4.21, 2.21, false, 4, IRON);
    }
    for dy in [-2.27, 2.27] {
        mullions(s, vec3(x - 3.98, y + dy, 49.17), 2.79, 2.21, true, 3, IRON);
    }
    girder(
        s,
        vec3(x - 3.98, y, 50.74),
        vec3(x - 3.98, y, 52.26),
        1.07,
        RUST,
    );
    pulley(
        s,
        vec3(x, y, 56.59),
        23.,
        Quat::IDENTITY,
        Quat::from_rotation_z(0.041),
        1.46,
    );
}

// Tie four wire-rope falls to the actual sheave grooves. A yawing block is
// free to twist a little relative to the drum. Fairleads stay on its axis.
pub(super) fn pulley(
    s: &mut Scene,
    top: Vec3,
    bottom: f32,
    drum_axis: Quat,
    yaw: Quat,
    scale: f32,
) {
    use crate::world::mesh::asset;
    let base = vec3(top.x, top.y, bottom);
    let span = asset::on_base(s, asset::HOIST_ID, base, Vec3::splat(scale), yaw);
    for sign in [-1., 1.] {
        for side in [-1., 1.] {
            let slot = vec3(0.15 * sign, 0.5 * side, -0.536) * scale;
            let tangent = base + Vec3::Z * span.z + yaw * slot;
            let above = top + drum_axis * vec3(0.52 * sign, 0.548 * side, -0.031) * scale;
            wire(s, tangent, above, 0.05 * scale, [0.425, 0.462, 0.49, 10.]);
            let delta = above - tangent;
            let unit = delta.normalize() * scale;
            let guide = tangent + delta * 0.929;
            wire(s, guide, guide + unit * 0.177, 0.107 * scale, IRON);
            wire(s, guide, guide + unit * 0.053, 0.121 * scale, CRANE);
        }
    }
}

// A trapezoidal tower with a narrowing four-chord box lattice. The
// counterweight always points aft, opposite the suspended hook.
fn luffing_crane(s: &mut Scene, p: Vec3, yaw: f32, elevation: f32, paint: Paint) {
    let rotation = Quat::from_rotation_z(yaw);
    let radial = rotation * Vec3::X;
    let across = rotation * Vec3::Y;
    let point = |x, y, z| p + rotation * vec3(x, y, z);
    for side in [-1., 1.] {
        for end in [-1., 1.] {
            let foot = p + vec3(side * 4.88, end * 4.46, 0.);
            let head = p + vec3(side * 2.99, end * 2.79, 10.26);
            s.solid((foot + Vec3::Z * 0.67).into(), [3.42, 1.73, 1.36], IRON);
            girder(s, foot + Vec3::Z * 1.25, head, 1.379, paint);
            girder(
                s,
                foot + Vec3::Z * 4.9,
                head - Vec3::X * side * 3.41,
                0.61,
                paint,
            );
            for dx in [-1.08, 1.08] {
                let at = foot + vec3(dx, 0., 0.54);
                wire(s, at - Vec3::Y * 0.983, at + Vec3::Y * 0.983, 1.044, ROOF);
            }
        }
    }
    s.solid((p + Vec3::Z * 10.79).into(), [10.23, 9.71, 1.3], paint);
    for z in [11.53, 12.41] {
        column(s, p + Vec3::Z * z, 4.59, 0.28, IRON);
    }
    pipe(s, p + Vec3::Z * 11.54, p + Vec3::Z * 12.61, 8.52, TEAL);

    let block = |s: &mut Scene, x, y, z, w, d, h, material| {
        s.obb(point(x, y, z), vec3(w, d, h), rotation, material);
    };
    block(s, -2.62, 0., 13.18, 19.86, 9.63, 1.41, paint);
    block(s, -7.03, 0., 16.12, 8.64, 7.73, 4.71, CREAM);
    block(s, -7.03, 0., 18.52, 8.93, 8.12, 0.36, IRON);
    for i in 0..4_u16 {
        block(
            s,
            -12.,
            0.,
            14.35 + f32::from(i) * 0.88,
            2.37,
            8.71,
            0.839,
            CEMENT,
        );
    }
    for side in [-1., 1.] {
        handrail(
            s,
            point(-12.2, 4.62 * side, 13.89),
            point(7.16, 4.62 * side, 13.89),
            11,
            CREAM,
        );
        for j in -2..=2_i16 {
            let at = point(-7. + 1.47 * f32::from(j), side * 3.869, 16.79);
            s.batch
                .oriented(at, vec3(1.29, 0.154, 1.82), rotation, GLASS);
        }
        let apex = point(-3.33, side * 1.64, 36.57);
        let front = point(3., side * 3.11, 14.);
        let aft = point(-10.68, side * 2.94, 18.3);
        girder(s, front, apex, 1.01, paint);
        girder(s, aft, apex, 0.79, paint);
        for j in 0..5_u16 {
            let t = 0.16 * f32::from(j);
            girder(
                s,
                front.lerp(apex, t + 0.17),
                aft.lerp(apex, t),
                0.31,
                paint,
            );
            girder(
                s,
                front.lerp(apex, t + 0.17),
                aft.lerp(apex, t + 0.16),
                0.31,
                paint,
            );
        }
    }
    let pivot = point(-3.33, 0., 36.57);
    pipe(s, pivot - across * 2.14, pivot + across * 2.14, 1.72, IRON);
    s.batch
        .block(pivot + Vec3::Z * 1.1, vec3(0.31, 0.31, 0.55), BEACON);

    block(s, 4.52, 3.09, 15.92, 4.34, 3.37, 4.14, paint);
    block(s, 4.52, 3.09, 16.45, 4.43, 3.51, 2.07, GLASS);
    block(s, 4.52, 3.09, 18.11, 4.59, 3.61, 0.389, CREAM);
    for xx in [2.41, 4.52, 6.63] {
        for yy in [1.41, 4.77] {
            s.batch.oriented(
                point(xx, yy, 16.3),
                vec3(0.181, 0.161, 2.66),
                rotation,
                TEAL,
            );
        }
    }

    let heel = point(5., -1.11, 15.2);
    let axis = radial * elevation.cos() + Vec3::Z * elevation.sin();
    let up = axis.cross(across);
    let head = heel + axis * 49.;
    let node = |i: u16, y: f32, z: f32| {
        let f = f32::from(i) / 12.;
        let radius = 1.1 + 0.96 * (f * PI).sin();
        heel.lerp(head, f) + radius * (up * z + across * y)
    };
    for side in [-1., 1.] {
        for j in 0..12_u16 {
            for sign in [-1., 1.] {
                girder(s, node(j, side, sign), node(j + 1, side, sign), 0.27, paint);
            }
            let d = if j % 2 == 0 { 1. } else { -1. };
            girder(s, node(j, side, d), node(j + 1, side, -d), 0.16, paint);
            girder(s, node(j, d, side), node(j + 1, -d, side), 0.16, paint);
            girder(s, node(j, side, -1.), node(j, side, 1.), 0.159, paint);
            if j % 2 == 0 {
                girder(s, node(j, -1., side), node(j, 1., side), 0.139, paint);
            }
        }
        let top = pivot + across * side * 1.21;
        wire(s, top, node(10, side, 1.), 0.113, IRON);
        wire(s, top, node(12, side, 1.), 0.096, IRON);
        wire(s, point(-11., 2.8 * side, 16.97), top, 0.139, IRON);
    }
    pipe(s, head - across * 1.42, head + across * 1.42, 2.56, IRON);
    column(s, head + Vec3::Z * 1.48, 0.131, 0.422, BEACON);
    pulley(s, head, head.z - 18., rotation, rotation, 1.19);
}
