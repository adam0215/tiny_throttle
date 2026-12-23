//! A hull on keel blocks, laid out by stations. Every rib shares its
//! hard chines with the stringers and the first runs of shell plating.
use super::*;
use crate::world::mesh::asset;

pub(super) fn build(s: &mut Scene) {
    for sign in [-1., 1.] {
        ledges(s, sign);
        for x in [-93., -30., 43., 79.] {
            descent(s, x, sign);
        }
    }
    for i in -7..=7_i16 {
        let n = i + 7;
        section(s, i);
        if n > 0 {
            panels(s, i - 1);
        }
    }
    for x in [-24., 12., 39.] {
        shoring(s, x);
    }
    passage(s, 88.);
    caisson(s);
}

fn ledges(s: &mut Scene, sign: f32) {
    for j in 0..5_u16 {
        let step = f32::from(j);
        let y = -33. + sign * (14.5 + step);
        let h = 1.33 * (step + 1.);
        let paint = if j < 2 { SLIP } else { CEMENT };
        // Slight setbacks produce a row of dark wet reveals below the
        // worn stone coping. Only the step itself is solid.
        s.solid([4., y, 0.35 + 0.5 * h], [220., 1., h], paint);
        s.trim([4., y - 0.464 * sign, 0.19 + h], [220., 0.154, 0.281], SLIP);
        for n in -10..=10_i16 {
            s.trim(
                [4. + f32::from(n) * 10.4, y - 0.5 * sign, h - 0.44],
                [0.107, 0.024, 0.95],
                IRON,
            );
        }
    }
    // A continuous clear rail just outside each lip. The transfer cranes
    // sit on two pairs of these rails.
    for offset in [20.4, 22.3] {
        let y = -33. + sign * offset;
        s.trim([4., y, 7.004], [226., 0.39, 0.01], IRON);
        s.trim([4., y, 7.018], [226., 0.125, 0.023], ZINC);
        for j in -9..=9_i16 {
            s.trim(
                [4. + f32::from(j) * 11.5, y, 7.009],
                [0.287, 0.507, 0.014],
                ZINC,
            );
        }
    }
    s.trim(
        [4., -33. + sign * 19.35, 7.006],
        [220., 0.298, 0.013],
        YELLOW,
    );
    for j in -10..=10_i16 {
        let x = 4. + f32::from(j) * 10.33;
        let p = vec3(x, -33. + sign * 13.96, 1.12);
        wire(s, p, p - Vec3::Y * sign * 0.154, 0.83, RUST);
        wire(
            s,
            p - Vec3::Y * sign * 0.14,
            p - Vec3::Y * sign * 0.21,
            0.651,
            RUBBER,
        );
        for t in -2..=2_i16 {
            let at = p + vec3(f32::from(t) * 0.111, -0.22 * sign, 0.);
            let reach = Vec3::Z * (0.104 - 0.01235 * f32::from(t * t)).sqrt();
            wire(s, at - reach, at + reach, 0.032, IRON);
        }
        let light = vec3(x, -33. + sign * 17.82, 5.21);
        s.batch.block(light, vec3(1.81, 0.356, 0.379), IRON);
        s.batch.block(
            light - Vec3::Y * 0.196 * sign,
            vec3(1.63, 0.105, 0.192),
            WARM,
        );
    }
}

fn descent(s: &mut Scene, x: f32, sign: f32) {
    let a = vec3(x, -33. + 13. * sign, 0.45);
    let b = vec3(x, -33. + 19.3 * sign, 7.05);
    let rot = Quat::from_rotation_x(sign * 0.809);
    s.obb((a + b) * 0.5, vec3(1.62, a.distance(b), 0.263), rot, IRON);
    for n in 0..30_u16 {
        let p = a.lerp(b, (f32::from(n) + 0.4) / 30.) + Vec3::Z * 0.093;
        s.batch.block(p, vec3(1.61, 0.242, 0.078), ZINC);
    }
    for dx in [-0.791, 0.791] {
        handrail(s, a + Vec3::X * dx, b + Vec3::X * dx, 6, YELLOW);
    }
}

fn station(i: i16, sign: f32) -> [Vec3; 5] {
    let u = f32::from(i) / 7.;
    let flare = u * u * u * u;
    let x = f32::from(i) * 9.;
    let half = (10.68 - 5.8 * flare) * sign;
    let sheer = 2.24 * flare + 0.81 * u;
    let bow = u * flare;
    let at = |y: f32, z: f32| {
        vec3(
            x + (0.32 + 4.08 * (z - 2.52) / 12.94) * bow,
            -33. + half * y,
            z + (0.182 + 0.818 * (z - 2.52) / 12.94) * sheer,
        )
    };
    [
        vec3(x, -33., 2.21),
        at(0.56, 2.52),
        at(0.81, 4.36),
        at(0.96, 8.35),
        at(1., 15.46),
    ]
}

fn section(s: &mut Scene, i: i16) {
    let x = f32::from(i) * 9.;
    let at = vec3(x, -33., 0.35);
    // Wedges on the timber block are a common sight in a graving dock.
    s.solid((at + Vec3::Z * 0.65).into(), [1.82, 4.5, 1.3], CEMENT);
    for z in [1.435, 1.704] {
        s.trim((at + Vec3::Z * z).into(), [1.82, 4.08, 0.266], OAK);
    }
    s.collider(at + Vec3::Z * 1.568, vec3(1.82, 4.08, 0.536));
    let paint = if i % 4 == 0 {
        OXIDE
    } else if i % 2 == 0 {
        RUST
    } else {
        IRON
    };
    for side in [-1., 1.] {
        let points = station(i, side);
        let [keel, p, q, r, t] = points;
        girder(s, keel, p, 0.426, paint);
        // Keep both stringers tangent to the hand-lofted bilge. The hull
        // narrows toward the ends and the last frames rake toward the stem.
        let rake = vec3(t.x - p.x, 0., t.z - p.z);
        let slope = Quat::from_rotation_y(rake.x.atan2(rake.z));
        let turn = if side < 0. {
            Quat::from_rotation_z(PI)
        } else {
            Quat::IDENTITY
        };
        let orientation = slope * turn;
        let scale = vec3(1., (t.y + 33.).abs() / 10.68, rake.length() / 12.94);
        let center = p + orientation * (scale * vec3(0., 8.4441 - 5.981, 8.79486 - 2.52));
        asset::variant(
            s,
            asset::RIB_ID,
            center,
            scale * Vec3::from_array(asset::RIB.pack.size),
            orientation,
            Some(paint),
        );
        let bracket = vec3(x, p.y, 0.35);
        if i % 2 == 0 {
            s.solid((bracket + Vec3::Z * 0.46).into(), [1.26, 2.31, 0.92], SLIP);
            girder(s, bracket + Vec3::Z * 0.91, p, 0.74, OAK);
            let foot = vec3(x, r.y + side * 1.18, 0.38);
            girder(s, foot, q, 0.33, OXIDE);
            s.trim(foot.into(), [1.12, 1.12, 0.17], IRON);
        }
        if i % 3 == 0 {
            let p = vec3(t.x, -33., t.z);
            girder(s, p, t, 0.39, TEAL);
            girder(s, t - Vec3::Z * 2.4, t - Vec3::Y * side * 2., 0.174, TEAL);
        }
    }
}

fn panels(s: &mut Scene, i: i16) {
    for sign in [-1., 1.] {
        let a = station(i, sign);
        let b = station(i + 1, sign);
        for (u, v) in a.into_iter().zip(b).skip(usize::from(sign > 0.)) {
            girder(s, u, v, 0.27, IRON);
        }
        // Plate the bottom runs and selected side panels. Alternate open
        // stations break the long tunnel into short lateral exit lines.
        for (level, ([a0, a1], [b0, b1])) in a
            .array_windows::<2>()
            .zip(b.array_windows::<2>())
            .enumerate()
        {
            if level >= 2 && (i < -5 || i % 3 != 0 || sign > 0. && level == 3) {
                continue;
            }
            let a_mid = (*a0 + *a1) * 0.5;
            let b_mid = (*b0 + *b1) * 0.5;
            let x = (b_mid - a_mid).normalize();
            let span = (*a1 - *a0 + *b1 - *b0) * 0.5;
            let z = x.cross(span).normalize();
            let y = z.cross(x);
            let frame = glam::Mat3::from_cols(x, y, z);
            let orientation = Quat::from_mat3(&frame).normalize();
            let tint = if level == 3 {
                SEA_GREEN
            } else if i % 3 == 0 {
                RUST
            } else {
                OXIDE
            };
            s.obb(
                (a_mid + b_mid) * 0.5 - sign * z * 0.127,
                vec3(a_mid.distance(b_mid), span.length(), 0.064),
                orientation,
                tint,
            );
        }
    }
}

fn shoring(s: &mut Scene, x: f32) {
    for sign in [-1., 1.] {
        let at = vec3(x, -33. + sign * 12.23, 0.35);
        for dx in [-2.64, 2.64] {
            for dy in [-0.64, 0.64] {
                let p = at + vec3(dx, dy, 0.);
                pipe(s, p, p + Vec3::Z * 14.15, 0.13, ZINC);
                s.batch
                    .block(p + Vec3::Z * 0.169, vec3(0.42, 0.41, 0.33), IRON);
            }
        }
        for index in 0..4_u16 {
            let h = f32::from(index) * 3.54;
            let p = at + Vec3::Z * h;
            s.solid((p + Vec3::Z * 3.48).into(), [5.63, 1.51, 0.153], OAK);
            let edge = p + Vec3::Y * sign * 0.64;
            let dir = if index % 2 == 0 { 1. } else { -1. };
            wire(
                s,
                edge - Vec3::X * dir * 2.66,
                edge + vec3(dir * 2.66, 0., 3.54),
                0.095,
                ZINC,
            );
            handrail(
                s,
                edge + vec3(-2.66, 0., 3.54),
                edge + vec3(2.66, 0., 3.54),
                2,
                YELLOW,
            );
        }
    }
}

fn passage(s: &mut Scene, x: f32) {
    let mid = vec3(x, -33., 8.37);
    for sign in [-1., 1.] {
        s.solid(
            (mid + Vec3::X * sign * 1.23).into(),
            [0.26, 38.43, 0.556],
            SEA_GREEN,
        );
        handrail(
            s,
            mid + vec3(sign * 1.38, -19., 0.44),
            mid + vec3(sign * 1.38, 19., 0.44),
            17,
            CREAM,
        );
        let base = mid + Vec3::Y * sign * 19.;
        s.obb(
            base + vec3(0., sign * 2.5, -0.533),
            vec3(3., 5.46, 0.21),
            Quat::from_rotation_x(-sign * 0.325),
            OAK,
        );
        girder(
            s,
            mid + Vec3::Y * sign * 11.4,
            mid + vec3(0., sign * 16.95, -3.89),
            0.4,
            TEAL,
        );
    }
    s.solid((mid + Vec3::Z * 0.343).into(), [3., 38.29, 0.199], OAK);
}

fn caisson(s: &mut Scene) {
    // Retractable steel gate. The walkway is open above both ends.
    let x = 114.;
    s.solid([x, -33., 3.69], [1.84, 28., 6.71], TEAL);
    s.solid([x, -33., 7.14], [2.67, 37.93, 0.35], SEA_GREEN);
    handrail(
        s,
        vec3(x - 1.09, -51., 7.32),
        vec3(x - 1.09, -15., 7.32),
        15,
        YELLOW,
    );
    for i in -6..=6_i16 {
        let yy = -33. + f32::from(i) * 2.1;
        s.trim([x - 0.97, yy, 3.717], [0.31, 0.231, 6.52], IRON);
        if i % 3 == 0 {
            s.trim([x - 1.144, yy, 5.19], [0.114, 0.381, 1.81], CREAM);
        }
    }
}
