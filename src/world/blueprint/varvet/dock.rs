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
    for (x, side, height) in [
        (-45.8, 1., 2),
        (-24., -1., 4),
        (-22.2, 1., 3),
        (12., 1., 4),
        (17.7, 1., 3),
        (39., -1., 4),
        (56.6, -1., 2),
    ] {
        shoring(s, x, side, height);
    }
    fitting_out(s);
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
        if matches!((i, side), (-7..=-5, _) | (1 | 2 | 4, -1.)) {
            dogs(s, r, side, orientation);
        }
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

// Removable strongbacks and jack screws hold the open runs at the correct
// breadth until the next shell plate arrives. Seat both jaws on the web.
fn dogs(s: &mut Scene, p: Vec3, side: f32, q: Quat) {
    let up = q * Vec3::Z;
    let across = q * Vec3::X;
    let inside = -side * Vec3::Y;
    let root = p + inside * 0.227;
    let bracket = root + inside * 0.301;
    s.batch
        .oriented(bracket, vec3(0.113, 0.158, 1.543), q, OXIDE);
    for sign in [-1., 1.] {
        let takeup = bracket + up * (sign * 0.638);
        let shoe = takeup - inside * 0.371;
        s.batch
            .oriented(takeup - inside * 0.178, vec3(0.23, 0.526, 0.194), q, IRON);
        wire(
            s,
            shoe - inside * 0.19,
            takeup + inside * 0.208,
            0.113,
            ZINC,
        );
        let head = takeup + inside * 0.191;
        wire(s, head, head + inside * 0.068, 0.178, RUST);
        let handle = across * 0.316 + up * sign * 0.136;
        wire(s, head - handle, head + handle, 0.043, CRANE);
    }
}

fn work_lamp(s: &mut Scene, at: Vec3, drop: f32) {
    let lower = at - Vec3::Z * drop;
    column(s, at, 0.081, 0.211, IRON);
    wire(s, at, lower, 0.032, RUBBER);
    column(s, lower, 0.146, 0.158, CRANE);
    column(s, lower - Vec3::Z * 0.169, 0.102, 0.228, WARM);
    column(s, lower - Vec3::Z * 0.291, 0.126, 0.042, IRON);
    for dx in [-0.113, 0.113] {
        let a = lower + Vec3::X * dx;
        wire(s, a, a - Vec3::Z * 0.291, 0.023, IRON);
    }
}

fn panels(s: &mut Scene, i: i16) {
    for sign in [-1., 1.] {
        let a = station(i, sign);
        let b = station(i + 1, sign);
        for (level, (u, v)) in a.into_iter().zip(b).enumerate() {
            if sign > 0. && level == 0 {
                continue;
            }
            girder(s, u, v, 0.27, IRON);
            if level == 3 && ((-7..-3).contains(&i) || (2..4).contains(&i) && sign < 0.) {
                let offset = vec3(0., -sign * 0.163, 0.111);
                let a = u + offset;
                let b = v + offset;
                let sag = 0.449 + 0.157 * (f32::from(i) * 3.411 + sign).sin();
                catenary(s, a, b, sag, 0.049, RUBBER);
                if (i + i16::from(sign > 0.)) % 2 == 0 {
                    work_lamp(s, (a + b) * 0.5 - Vec3::Z * sag, 0.337 + 0.69 * sag);
                }
            }
            if level >= 2 {
                let edge = vec3(0., -sign * 0.154, 0.);
                // Unequal flange angle on the inside of the longitudinal.
                let along = v - u;
                s.batch.oriented(
                    (u + v) * 0.5 + edge,
                    vec3(along.length(), 0.089, 0.41),
                    Quat::from_rotation_arc(Vec3::X, along.normalize()),
                    if level == 4 {
                        TEAL
                    } else {
                        weathered(RUST, 0.85)
                    },
                );
            }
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
            let tint = if level == 3 {
                SEA_GREEN
            } else if (i - i16::from(sign > 0.)) % 3 == 0 {
                RUST
            } else {
                OXIDE
            };
            // Use narrower strakes near the stem where the frame pitch
            // changes rapidly. The former full rectangles left daylight
            // between steel runs as the ends of the hull curved in plan.
            let halves = if i.abs() > 3 { 3u16 } else { 2u16 };
            let edge = |j| {
                let t = f32::from(j) / f32::from(halves);
                [a0.lerp(*b0, t), a1.lerp(*b1, t)]
            };
            for j in 0..halves {
                let [start, end] = edge(j);
                let [next, last] = edge(j + 1);
                let t = f32::from(i) * 3.713 + f32::from(j) * 2.87 + sign * 7.911;
                let paint = weathered(tint, 0.93 + 0.091 * t.sin());
                strake(s, [start, end, next, last], sign, paint, level == 0, t);
            }
        }
    }
}

fn strake(
    s: &mut Scene,
    [a, b, c, d]: [Vec3; 4],
    sign: f32,
    paint: Paint,
    bottom: bool,
    phase: f32,
) {
    let line = (c + d - a - b) * 0.5;
    let across = (b - a + d - c) * 0.5;
    let x = line.normalize();
    let z = x.cross(across).normalize();
    let y = z.cross(x);
    let frame = glam::Mat3::from_cols(x, y, z);
    let rot = Quat::from_mat3(&frame).normalize();
    let projected = |dir: Vec3| (a - d).dot(dir).abs().max((b - c).dot(dir).abs());
    let length = projected(x) + 0.029;
    let width = projected(y) + 0.022;
    let center = (a + b + c + d) * 0.25 - z * sign * 0.178;
    s.obb(center, vec3(length, width, 0.074), rot, paint);
    // Ground steel along a transverse seam and a darker narrow bead.
    let seam = center - x * (length * 0.5 - 0.053) + z * sign * 0.042;
    s.batch.oriented(seam, vec3(0.13, width, 0.016), rot, IRON);
    if bottom {
        let on_plate = |offset: f32| center + y * (width * offset) + z * sign * 0.061;
        for offset in [-0.245, 0.264] {
            let at = on_plate(offset);
            s.batch
                .oriented(at, vec3(length, 0.085, 0.069), rot, weathered(paint, 0.721));
            let upper = at + z * sign * 0.064;
            s.batch
                .oriented(upper, vec3(length, 0.133, 0.064), rot, paint);
        }
        // Thin chalk alignment marks, confined to alternate welds.
        if phase.cos() > 0.361 {
            let start = seam + y * (width * 0.371 * phase.sin()) + z * sign * 0.022;
            for k in 0..3_u16 {
                let p = start + x * (0.183 + f32::from(k) * 0.234);
                s.batch.oriented(p, vec3(0.113, 0.037, 0.009), rot, CREAM);
            }
        }
    }
}

fn fitting_out(s: &mut Scene) {
    // Temporary side platforms follow the open frames. One bank is at
    // rivet height, the other at the sheer. A pilot can enter between them.
    for (start, end, side, lower) in [
        (-5i16, -3i16, 1., true),
        (-2, 1, -1., false),
        (2, 5, 1., true),
    ] {
        let corner = |i| {
            let [_, _, _, r, t] = station(i, side);
            let splice = if lower { r } else { t };
            splice + vec3(0., -side * 0.897, -0.307)
        };
        for index in start..end {
            let a = corner(index);
            let b = corner(index + 1);
            let along = b - a;
            let turn = Quat::from_rotation_arc(Vec3::X, along.normalize());
            s.obb(
                (a + b) * 0.5,
                vec3(along.length() + 0.042, 1.091, 0.157),
                turn,
                OAK,
            );
            for j in [-1., 1.] {
                s.batch.oriented(
                    (a + b) * 0.5 + vec3(0., j * 0.184, 0.084),
                    vec3(along.length(), 0.043, 0.022),
                    turn,
                    IRON,
                );
            }
            let edge = vec3(0., -side * 0.511, 0.088);
            handrail(s, a + edge, b + edge, 4, weathered(YELLOW, 0.91));
            let brace = vec3(0., side * 0.864, -1.47);
            girder(s, a + edge, a + brace, 0.123, TEAL);
            if index == end - 1 {
                girder(s, b + edge, b + brace, 0.123, TEAL);
            }
            catenary(s, a + edge, b + edge, 1.51 + 0.377 * side, 0.038, RUBBER);
            if index == start {
                let p = a + edge + Vec3::Z * 1.056;
                let top = p + vec3(0., -side * 0.261, 1.498);
                pipe(s, p, top, 0.065, IRON);
                s.batch.block(top, vec3(0.68, 0.216, 0.331), TEAL);
                s.batch.block(
                    top - Vec3::Y * side * 0.114,
                    vec3(0.572, 0.057, 0.271),
                    WARM,
                );
                let anchor = a + vec3(0., -side * 0.718, 0.);
                let low = vec3(a.x, anchor.y, 2.781);
                wire(s, p, anchor, 0.056, RUBBER);
                wire(s, anchor, low, 0.056, RUBBER);
                // The worker's ladder stops short of the hot weld line.
                if lower {
                    let foot = vec3(anchor.x, -33. + side * 5.58, 2.582);
                    let head = anchor + Vec3::Z * 0.583;
                    for dx in [-0.391, 0.391] {
                        let shift = Vec3::X * dx;
                        pipe(s, foot + shift, head + shift, 0.079, ZINC);
                    }
                    for step in 1..=16_u16 {
                        let p = foot.lerp(head, f32::from(step) / 18.);
                        wire(s, p - Vec3::X * 0.389, p + Vec3::X * 0.389, 0.047, ZINC);
                    }
                }
            }
        }
    }
}

fn shoring(s: &mut Scene, x: f32, sign: f32, levels: u16) {
    let at = vec3(x, -33. + sign * 12.23, 0.35);
    for dx in [-2.64, 2.64] {
        for dy in [-0.64, 0.64] {
            let p = at + vec3(dx, dy, 0.);
            pipe(s, p, p + Vec3::Z * (3.54 * f32::from(levels)), 0.13, ZINC);
            s.batch
                .block(p + Vec3::Z * 0.169, vec3(0.42, 0.41, 0.33), IRON);
        }
    }
    for index in 0..levels {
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
