//! The heavy lift gantry follows the two dockside rails. The two
//! slewing cranes face different ways and carry different boom angles.
use super::*;
use crate::world::mesh::asset;

pub(super) fn build(s: &mut Scene) {
    gantry(s, 6.);
    for sign in [-1., 1.] {
        let y = QUAY + sign * GAUGE;
        // Flush crane roads cross the loading apron. Short fishplates
        // leave the steel running surface clear of the asphalt joints.
        s.trim([1., y, 7.008], [274., 0.593, 0.018], IRON);
        s.trim([1., y, 7.023], [274., 0.162, 0.021], ZINC);
        for i in -10i16..=10 {
            let x = f32::from(i) * 12.9 + sign * 2.35;
            s.trim([x, y + sign * 0.158, 7.018], [0.728, 0.141, 0.018], RUST);
        }
    }
    luffing_crane(s, vec3(-89., QUAY, 7.), 0.86, 0.51, OXIDE);
    luffing_crane(s, vec3(106., QUAY, 7.), 3.92, 0.87, CRANE);
}

const QUAY: f32 = -65.;
const GAUGE: f32 = 4.46;

// A pair of these beams carries the hook trolley. Each nine-metre
// fabrication comes with four true openings and separately shaped contacts.
pub(super) fn span(s: &mut Scene, center: Vec3, size: Vec3, n: u16) {
    let pitch = size.x / f32::from(n);
    let extent = vec3(pitch, size.y, size.z);
    let orient = Quat::from_rotation_z(PI * 0.5);
    for j in 0..n {
        let y = (f32::from(j) + 0.5) * pitch - size.x * 0.5;
        let tint = weathered([0.882, 0.489, 0.119, 4.], 0.961 + (y * 2.35).cos() * 0.066);
        asset::variant(
            s,
            asset::GIRDER_ID,
            center + Vec3::Y * y,
            extent,
            orient,
            Some(tint),
        );
    }
}

fn gantry(s: &mut Scene, x: f32) {
    for sign in [-1., 1.] {
        let y = -33. + 21.35 * sign;
        let base = vec3(x, y, 7.);
        for face in [-1., 1.] {
            let at = base + Vec3::X * 7.9 * face;
            asset::on_base(s, asset::BOGIE_ID, at, Vec3::ONE, Quat::IDENTITY);
            let low = at + Vec3::Z * 2.19;
            let high = vec3(x + face * 2.21, y, 51.58);
            let incline = high - low;
            let size = Vec3::from_array(asset::STANCHION.pack.size);
            asset::place(
                s,
                asset::STANCHION_ID,
                (low + high) * 0.5,
                vec3(size.x, size.y, incline.length()),
                Quat::from_rotation_arc(Vec3::Z, incline.normalize()),
            );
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
        span(s, vec3(girder_x, -33., 53.7), vec3(59., 2.12, 4.7), 6);
        for i in -5..=5_i16 {
            let y = -33. + f32::from(i) * 4.912;
            s.trim([girder_x, y, 51.29], [0.61, 1.61, 0.17], IRON);
            s.trim([girder_x, y, 51.19], [0.413, 1.26, 0.072], WARM);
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
        let letter = vec3(girder_x + side * 1.049, -33., 55.483);
        s.batch.block(letter, vec3(0.19, 9.75, 0.928), OXIDE);
        // Faded chevrons, visible from both ends of the dock.
        for i in -2..=2_i16 {
            let p = letter + vec3(side * 0.108, f32::from(i) * 1.68, 0.);
            for sign in [-1., 1.] {
                s.batch.oriented(
                    p + Vec3::Z * 0.174 * sign,
                    vec3(0.077, 0.261, 0.463),
                    Quat::from_rotation_x(sign * 0.64 * side),
                    CREAM,
                );
            }
        }
    }
    let y = -40.;
    s.solid([x, y, 56.61], [7.13, 7.24, 1.06], IRON);
    asset::on_base(
        s,
        asset::MACHINERY_ID,
        vec3(x, y, 57.14),
        Vec3::splat(0.691),
        Quat::IDENTITY,
    );
    asset::on_base(
        s,
        asset::CABIN_ID,
        vec3(x - 3.98, y, 47.33),
        Vec3::splat(1.093),
        Quat::from_rotation_z(PI * 0.5),
    );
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

// The axle housings sit outboard of the portal. A short equalising beam
// links both journals and supports the trunnion under the inclined leg.
fn crane_truck(s: &mut Scene, foot: Vec3, face: f32, paint: Paint) {
    let up = Vec3::Z;
    let out = Vec3::Y * face;
    let spin = Quat::from_rotation_x(PI * 0.5);
    s.solid((foot + up * 0.825).into(), [3.42, 1.218, 0.81], IRON);
    s.batch
        .block(foot + up * 1.186, vec3(3.55, 1.381, 0.132), paint);
    s.batch
        .block(foot + up * 1.292, vec3(1.69, 1.471, 0.112), ZINC);
    for dx in [-1.079, 1.079] {
        let axle = foot + vec3(dx, 0., 0.55);
        s.pillar(axle, vec3(1.048, 1.048, 0.76), spin, ROOF);
        let hub = axle + out * 0.693;
        s.batch
            .cylinder(hub, vec3(0.949, 0.949, 0.234), spin, paint);
        s.batch
            .cylinder(hub + out * 0.128, vec3(0.691, 0.691, 0.074), spin, IRON);
        s.batch
            .hex(hub + out * 0.23, vec3(0.358, 0.358, 0.184), spin, ZINC);
        let stop = axle + Vec3::X * dx * 0.624 + up * 0.33;
        s.batch.block(stop, vec3(0.212, 1.15, 0.588), YELLOW);
        s.batch.block(
            stop + Vec3::X * dx * 0.161,
            vec3(0.168, 0.846, 0.418),
            RUBBER,
        );
    }
    // Folded returns catch the light even when the axle faces are in shade.
    for h in [0.62, 1.04] {
        s.batch
            .block(foot + out * 0.626 + up * h, vec3(1.34, 0.168, 0.079), paint);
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
            let foot = p + vec3(side * 4.88, end * GAUGE, 0.);
            let head = p + vec3(side * 2.99, end * 2.79, 10.26);
            crane_truck(s, foot, end, paint);
            let low = foot + Vec3::Z * 1.26;
            let axis = head - low;
            let angle = Quat::from_rotation_arc(Vec3::Z, axis.normalize());
            let mid = low.lerp(head, 0.5);
            girder(s, low, head, 1.379, paint);
            for f in [-1., 1.] {
                s.batch.oriented(
                    mid + angle * Vec3::Y * f * 0.691,
                    vec3(1.588, 0.116, axis.length()),
                    angle,
                    weathered(paint, 0.86),
                );
            }
            for (t, mat) in [(0.064, IRON), (0.413, paint), (0.928, RUST)] {
                s.batch
                    .oriented(low.lerp(head, t), vec3(1.694, 1.586, 0.192), angle, mat);
            }
            let knee = low.lerp(head, 0.413);
            girder(s, knee, head - Vec3::X * side * 3.41, 0.61, paint);
            girder(
                s,
                knee,
                head - Vec3::Y * end * 2.78,
                0.47,
                weathered(paint, 0.83),
            );
        }
    }
    s.solid((p + Vec3::Z * 10.79).into(), [10.23, 9.71, 1.3], paint);
    for sign in [-1., 1.] {
        for z in [10.2, 11.39] {
            s.trim(
                (p + vec3(0., sign * 4.86, z)).into(),
                [10.25, 0.238, 0.137],
                IRON,
            );
            s.trim(
                (p + vec3(sign * 5.12, 0., z)).into(),
                [0.232, 9.92, 0.137],
                IRON,
            );
        }
        for i in -3i16..=3 {
            let offset = f32::from(i) * 1.45;
            s.trim(
                (p + vec3(offset, sign * 4.91, 10.79)).into(),
                [0.138, 0.132, 1.09],
                paint,
            );
            s.trim(
                (p + vec3(sign * 5.17, offset, 10.79)).into(),
                [0.132, 0.138, 1.09],
                paint,
            );
        }
    }
    for z in [11.53, 12.41] {
        column(s, p + Vec3::Z * z, 4.59, 0.28, IRON);
    }
    pipe(s, p + Vec3::Z * 11.54, p + Vec3::Z * 12.61, 8.52, TEAL);

    let block = |s: &mut Scene, x, y, z, w, d, h, material| {
        s.obb(point(x, y, z), vec3(w, d, h), rotation, material);
    };
    block(s, -2.62, 0., 13.18, 19.86, 9.63, 1.41, paint);
    for side in [-1., 1.] {
        for z in [12.56, 13.82] {
            s.batch.oriented(
                point(-2.62, 4.85 * side, z),
                vec3(19.95, 0.23, 0.157),
                rotation,
                IRON,
            );
        }
        for j in -5i16..=2 {
            let x = f32::from(j) * 2.33;
            s.batch.oriented(
                point(x, 4.873 * side, 13.19),
                vec3(0.184, 0.194, 1.174),
                rotation,
                weathered(paint, 0.812),
            );
        }
        for x in [-12.76, -11.31] {
            s.batch.oriented(
                point(x, 4.413 * side, 15.6),
                vec3(0.239, 0.184, 3.786),
                rotation,
                IRON,
            );
            s.batch.oriented(
                point(x, 4.454 * side, 17.45),
                vec3(0.428, 0.31, 0.223),
                rotation,
                ZINC,
            );
        }
    }
    asset::on_base(
        s,
        asset::MACHINERY_ID,
        point(-6.71, 0., 13.885),
        vec3(0.919, 0.934, 1.017),
        rotation,
    );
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

    let scale = Vec3::from_array(asset::CABIN.pack.size) * 1.21;
    asset::variant(
        s,
        asset::CABIN_ID,
        point(4.52, 3.09, 13.89 + scale.z * 0.5),
        scale,
        rotation,
        Some(paint),
    );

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blueprint::Site;

    #[test]
    fn both_slewing_cranes_stand_on_the_rails_with_room_for_a_crossing() {
        let mut scene = Scene::default();
        build(&mut scene);
        let site = Site::build(&scene);
        let course = site.course(&scene.obstacles);
        for x in [-89., 106.] {
            assert_eq!(
                course.clearance([x - 9., QUAY, 10.], [x + 9., QUAY, 10.], 0.46),
                1.
            );
            assert_eq!(
                course.clearance([x, QUAY - 8., 10.], [x, QUAY + 8., 10.], 0.46),
                1.
            );
            for y in [QUAY - GAUGE, QUAY + GAUGE] {
                // Below the equalising beam the first wheel, not a solid
                // block underneath the truck, must stop a low pass.
                let hit = course.clearance([x - 10., y, 7.26], [x, y, 7.26], 0.1);
                assert!((0.31..0.39).contains(&hit), "wheel contact at {hit}");
                let hub = x - 4.88;
                assert_eq!(
                    course.clearance([hub, y - 2., 7.24], [hub, y + 2., 7.24], 0.1),
                    1.
                );
            }
        }
    }

    #[test]
    fn all_twenty_four_openings_cross_both_gantry_webs() {
        let mut scene = Scene::default();
        for x in [-2.21, 2.21] {
            span(&mut scene, vec3(x, -33., 53.7), vec3(59., 2.12, 4.7), 6);
        }
        let site = Site::build(&scene);
        let course = site.course(&scene.obstacles);
        let pitch = 59. / 24.;
        for slot in 0..24_u16 {
            let at = -62.5 + pitch * f32::from(slot);
            let across = |y, z| course.clearance([-5., y, z], [5., y, z], 0.17);
            assert_eq!(across(at + 0.5 * pitch, 53.7), 1.);
            assert!(across(at, 53.7) < 1.);
            assert!(across(at + 0.5 * pitch, 55.74) < 1.);
        }
    }
}
