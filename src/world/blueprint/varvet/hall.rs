//! A 96 × 40 m plate shop. The workshop uses 12 m bays. The portals in
//! opposite walls, the gap in the monitors and the split crane rails all
//! stay open even when viewed along a line through several bays.
mod entry;
mod rigging;
use super::*;
use crate::world::mesh::asset;

// Varvet uses the four numbered plate finishes for enamel signs.
// See surfaces/enamel.rs for the masks. Keep each plate's X axis horizontal.
const NAMEPLATE: Paint = [0.104, 0.242, 0.235, 11.];
const LOAD: Paint = [0.958, 0.664, 0.126, 12.];
const BAY: Paint = [0.488, 0.144, 0.089, 13.];
const VOLTAGE: Paint = [0.886, 0.854, 0.73, 14.];

pub(super) fn build(s: &mut Scene) {
    for wall in [0., 40.] {
        long_wall(s, wall);
    }
    for end in [-40., 56.] {
        end_wall(s, end);
    }
    for index in 0..=8_u16 {
        let x = -40. + 12. * f32::from(index);
        roof_frame(s, x);
        if index < 8 {
            roof_bay(s, x + 6., index);
        }
    }
    crane(s, -17., 30., 10.4);
    crane(s, 32., 9., 15.7);
    floor(s);
    mezzanine(s);
}

fn fanlight(s: &mut Scene, center: Vec3, extent: Vec3, yaw: f32) {
    // The full sill and the outward opening hopper lights face away from
    // the crane rails. Vary only the enamel on the load-bearing stiles.
    let finish = weathered(
        [0.212, 0.371, 0.339, 19.],
        1. + 0.119 * (center.x + center.y * 2.35).sin(),
    );
    asset::variant(
        s,
        asset::FANLIGHT_ID,
        center,
        extent,
        Quat::from_rotation_z(yaw),
        Some(finish),
    );
}

fn long_wall(s: &mut Scene, y: f32) {
    let outer = if y == 0. { -1. } else { 1. };
    let yaw = if outer < 0. { 0. } else { PI };
    for bay in 0..8_u16 {
        let x = -34. + 12. * f32::from(bay);
        let frame = [0.265, 0.31, 0.293, 3.];
        if matches!(bay, 1 | 4 | 6) {
            // Rolled shutter, housing, runners and yellow protective uprights.
            s.solid([x, y, 17.55], [12., 0.46, 1.9], BRICK);
            s.trim([x, y + 0.28 * outer, 16.97], [11.45, 0.42, 0.68], ROOF);
            shutter(s, x, y, outer, bay);
            for sign in [-1., 1.] {
                let xx = x + sign * 5.45;
                s.solid([xx, y, 11.8], [0.59, 0.57, 9.6], frame);
                s.trim([xx, y, 8.17], [0.64, 0.62, 2.34], CRANE);
                for i in 0..3_u16 {
                    s.trim(
                        [xx, y, 7.56 + f32::from(i) * 0.45],
                        [0.656, 0.634, 0.16],
                        IRON,
                    );
                }
            }
        } else {
            s.solid([x, y, 7.9], [12., 0.55, 1.8], CEMENT);
            s.solid([x, y, 9.93], [12., 0.43, 2.26], BRICK);
            s.solid([x, y, 17.13], [12., 0.43, 2.74], BRICK);
            fanlight(s, vec3(x, y, 13.41), vec3(11.6, 0.678, 4.7), yaw);
            s.trim([x, y, 11.06], [11.5, 0.7, 0.19], SLIP);
            for z in [8.78, 15.87, 17.89] {
                s.trim([x, y, z], [12., 0.493, 0.11], LIGHT_BRICK);
            }
            services(s, x, y, outer, bay);
            // Oversized riveted rainwater hoppers and pipes.
            let p = vec3(x - 5.26, y + outer * 0.52, 0.);
            wire(s, p + Vec3::Z * 7.32, p + Vec3::Z * 28.3, 0.209, ZINC);
            for z in [8.7, 11.1, 16.2, 21.1, 27.] {
                column(s, p + Vec3::Z * z, 0.14, 0.104, IRON);
            }
            s.batch
                .block(p + Vec3::Z * 28.55, vec3(0.48, 0.47, 0.52), ZINC);
            wire(
                s,
                p + Vec3::Z * 7.34,
                p + vec3(0., 0.43 * outer, 7.08),
                0.212,
                ZINC,
            );
        }
        // Some panes have been removed from the high monitor.
        s.solid([x, y, 19.65], [12., 0.392, 2.3], TEAL);
        if (bay == 2 || bay == 5) && y == 0. {
            for dx in [-4.7, 4.7] {
                window(s, vec3(x + dx, y, 24.), [2.3, 6.4], true, 2, frame, PANE);
            }
        } else {
            fanlight(s, vec3(x, y, 24.), vec3(11.6, 0.731, 6.4), yaw);
        }
        s.solid([x, y, 28.09], [12., 0.43, 1.78], SEA_GREEN);
        for z in [18.6, 20.7, 27.28, 28.88] {
            s.trim([x, y, z], [12., 0.66, 0.18], frame);
        }
    }
    for j in 0..=8_u16 {
        let x = -40. + f32::from(j) * 12.;
        let p = vec3(x, y - outer * 0.72, 7.);
        s.solid([x, y, 18.], [0.68, 0.79, 22.], BRICK);
        s.collider(p + Vec3::Z * 10.86, vec3(0.66, 0.81, 21.72));
        s.batch
            .block(p + Vec3::Z * 10.86, vec3(0.115, 0.7, 21.72), IRON);
        for dy in [-0.35, 0.35] {
            s.batch
                .block(p + vec3(0., dy, 10.86), vec3(0.66, 0.085, 21.72), SEA_GREEN);
        }
        s.batch
            .block(p + Vec3::Z * 0.42, vec3(0.86, 1., 0.84), SLIP);
        girder(
            s,
            p + Vec3::Z * 10.9,
            p + vec3(0., -outer * 2., 13.41),
            0.24,
            IRON,
        );
        s.batch
            .block(p + vec3(0., -outer, 13.43), vec3(0.7, 2.5, 0.35), TEAL);
        for dz in [0.92, 1.76, 13.16, 18.2, 21.27] {
            s.batch
                .block(p + Vec3::Z * dz, vec3(0.706, 0.855, 0.139), ZINC);
        }
    }
    // Longitudinal crane track.
    let inside = y - outer * 2.35;
    s.solid([8., inside, 21.], [96., 0.59, 0.86], TEAL);
    for z in [20.58, 21.42] {
        s.trim([8., inside, z], [96., 0.86, 0.1], SEA_GREEN);
    }
    s.trim([8., inside, 21.56], [96., 0.148, 0.18], ZINC);
    // Keep skylights open. The gutter projects just beyond its last post.
    s.trim([8., y + outer * 0.51, 28.88], [97., 0.48, 0.22], IRON);
}

// The three active bays stop their shutters at different heights. A
// counterweight chain runs behind the guides and meets the drive sprocket.
fn shutter(s: &mut Scene, x: f32, y: f32, outer: f32, bay: u16) {
    for side in [-1., 1.] {
        s.trim([x, y + 0.229 * side, 19.541], [1.579, 0.072, 1.047], BAY);
    }
    let inside = y - outer * 0.491;
    let drum = vec3(x, inside, 16.949);
    pipe(s, drum - Vec3::X * 5.41, drum + Vec3::X * 5.41, 0.846, IRON);
    let height = match bay {
        1 => 0.621,
        4 => 1.497,
        _ => 0.184,
    };
    let lip = vec3(x, inside - outer * 0.358, 16.834 - height);
    s.solid(
        (lip + Vec3::Z * height * 0.5).into(),
        [10.47, 0.098, height],
        TEAL,
    );
    s.trim(lip.into(), [10.58, 0.178, 0.111], YELLOW);
    for i in 1..11_u16 {
        let dz = f32::from(i) * 0.128;
        if dz < height {
            s.trim(
                (lip + Vec3::Z * dz).into(),
                [10.464, 0.156, 0.043],
                SEA_GREEN,
            );
        }
    }
    for side in [-1., 1.] {
        let p = drum + Vec3::X * side * 5.301;
        wire(
            s,
            p - Vec3::X * 0.091,
            p + Vec3::X * 0.091,
            1.022,
            SEA_GREEN,
        );
        s.trim([p.x, lip.y, 12.002], [0.151, 0.142, 9.883], IRON);
        for z in [8.92, 12.579, 15.531] {
            s.trim([p.x, inside, z], [0.207, 0.908, 0.076], TEAL);
            wire(
                s,
                vec3(p.x, lip.y, z),
                vec3(p.x, lip.y - outer * 0.171, z),
                0.097,
                ZINC,
            );
        }
        let foot = vec3(p.x + 0.32 * side, inside - 0.717 * outer, 7.);
        pipe(s, foot, foot + Vec3::Z * 1.07, 0.224, CRANE);
        column(s, foot + Vec3::Z * 0.073, 0.194, 0.145, IRON);
        column(s, foot + Vec3::Z * 0.887, 0.117, 0.133, RUBBER);
        column(s, foot + Vec3::Z * 1.08, 0.128, 0.052, CREAM);
    }
    let drive = drum + Vec3::X * outer * 4.913;
    wire(
        s,
        drive - Vec3::X * 0.093,
        drive + Vec3::X * 0.093,
        1.167,
        RUST,
    );
    let box_at = vec3(x + outer * 5.566, inside, 8.43);
    s.trim(box_at.into(), [0.247, 0.371, 0.753], SEA_GREEN);
    for sign in [-1., 1.] {
        let stem = box_at + Vec3::X * 0.087 * sign;
        let guide = vec3(stem.x, stem.y, 16.2);
        wire(s, stem, guide, 0.043, RUBBER);
        wire(s, guide, drive + Vec3::Y * sign * 0.529, 0.043, RUBBER);
        let lamp = box_at + Vec3::Z * sign * 0.126;
        wire(
            s,
            lamp,
            lamp - Vec3::Y * outer * 0.212,
            0.097,
            if sign > 0. { CRANE } else { RED },
        );
    }
}

fn services(s: &mut Scene, x: f32, y: f32, outer: f32, bay: u16) {
    let inward = -Vec3::Y * outer;
    let point = |dx, h| vec3(x + dx, y - outer * 0.387, h);
    for (z, diameter, paint) in [(9.018, 0.18, IRON), (9.286, 0.111, RUST)] {
        let a = point(-5.641, z);
        let b = point(5.641, z);
        wire(s, a, b, diameter, paint);
        for dx in [-4.71, 0.288, 4.622] {
            let p = point(dx, z);
            wire(
                s,
                p - Vec3::X * 0.072,
                p + Vec3::X * 0.068,
                diameter + 0.057,
                ZINC,
            );
            s.trim((p - inward * 0.103).into(), [0.088, 0.22, 0.09], IRON);
        }
    }
    if bay == 3 || (bay == 0 && outer > 0.) || (bay == 5 && outer < 0.) {
        return;
    }
    let end = if outer < 0. { 3.386 } else { -3.272 };
    let tap = point(end, 9.27);
    let base = point(end, 8.159);
    wire(s, tap, base, 0.114, RUST);
    wire(s, base - inward * 0.192, base + inward * 0.387, 0.211, IRON);
    let centre = base + inward * 0.35;
    let loop_at = |i: u16| {
        let (sn, cs) = (TAU * f32::from(i) / 12.).sin_cos();
        centre + vec3(sn * 0.312, 0., cs * 0.312)
    };
    for i in 0..12 {
        let a = loop_at(i);
        let b = loop_at(i + 1);
        wire(s, a.lerp(b, -0.07), a.lerp(b, 1.07), 0.058, RED);
        if i % 3 == 0 {
            wire(s, a, centre, 0.048, RED);
        }
    }
    let cabinet = point(end + outer * 0.964, 8.223);
    s.solid(cabinet.into(), [0.871, 0.317, 1.54], SEA_GREEN);
    s.trim(
        (cabinet + inward * 0.156).into(),
        [0.741, 0.082, 1.382],
        TEAL,
    );
    s.trim(
        (cabinet + inward * 0.203 + Vec3::Z * 0.214).into(),
        [0.343, 0.018, 0.347],
        VOLTAGE,
    );
    for i in 0..6_u16 {
        let vent = cabinet + inward * 0.198 + Vec3::Z * (f32::from(i) * 0.065 - 0.529);
        s.trim(vent.into(), [0.643, 0.068, 0.037], IRON);
    }
    catenary(s, cabinet + Vec3::Z * 0.413, tap, 0.675, 0.06, RUBBER);
}

fn end_wall(s: &mut Scene, x: f32) {
    let outer = if x < 0. { -1. } else { 1. };
    for side in [-1., 1.] {
        let y = 20. + side * 14.75;
        s.solid([x, y, 14.4], [0.48, 10.5, 14.8], BRICK);
        s.solid([x, y, 8.], [0.61, 10.5, 2.], SLIP);
        let door = vec3(x + outer * 0.62, 20. + side * 12.98, 7.);
        asset::on_base(
            s,
            asset::PORTAL_ID,
            door,
            Vec3::ONE,
            Quat::from_rotation_z(outer * PI * 0.5),
        );
        entry::apron(s, x, outer, side);
        entry::inside(s, x, outer, side);
        // The small personnel door gives the hanging leaves human scale.
        let door_y = 20. + side * 18.6;
        s.trim([x + outer * 0.34, door_y, 8.2], [0.16, 1.28, 2.4], TEAL);
        s.trim([x + outer * 0.43, door_y, 8.73], [0.054, 0.8, 0.62], GLASS);
        s.trim(
            [x + outer * 0.45, door_y + 0.411, 8.07],
            [0.073, 0.231, 0.052],
            ZINC,
        );
        s.trim([x + outer * 0.47, door_y, 9.81], [0.52, 1.41, 0.18], IRON);
        s.trim([x + outer * 0.5, door_y, 9.71], [0.28, 0.85, 0.055], WARM);
    }
    s.solid([x, 20., 22.86], [0.52, 40., 2.12], TEAL);
    // Both lips of the rolled lintel sit above the full clear opening.
    for z in [21.91, 23.79] {
        s.trim([x - outer * 0.369, 20., z], [0.365, 39.51, 0.147], IRON);
    }
    s.trim([x + outer * 0.64, 20., 21.92], [0.36, 39.6, 0.39], IRON);
    for dy in [-15., -5., 5., 15.] {
        fanlight(
            s,
            vec3(x, 20. + dy, 26.42),
            vec3(10., 0.693, 5.),
            outer * PI * 0.5,
        );
    }
    // Vertical sheeting cut to the pitch of the roof.
    for i in -19..=19_i16 {
        let dy = f32::from(i) * 1.01;
        let h = (20. - dy.abs()) * 0.30;
        s.solid(
            [x, 20. + dy, 28.92 + 0.5 * h],
            [0.35, 1.01, h],
            if i % 7 == 0 { TEAL } else { SEA_GREEN },
        );
    }
    for side in [-1., 1.] {
        girder(
            s,
            vec3(x, 20., 35.),
            vec3(x, 20. + 20. * side, 29.),
            0.4,
            TEAL,
        );
    }
    entry::extractor(s, x, outer);
    // Pressed steel backing and the enamel nameplate above the head rail.
    let center = vec3(x + outer * 0.308, 20., 23.019);
    s.batch.block(center, vec3(0.145, 12.21, 1.68), IRON);
    s.batch.oriented(
        center + Vec3::X * (outer * 0.085),
        vec3(12., 0.056, 1.58),
        Quat::from_rotation_z(outer * PI * 0.5),
        NAMEPLATE,
    );
}

fn roof_frame(s: &mut Scene, x: f32) {
    s.solid([x, 20., 28.72], [0.37, 40., 0.35], TEAL);
    for sign in [-1., 1.] {
        let a = vec3(x, 20., 34.89);
        let b = vec3(x, 20. + 20. * sign, 28.89);
        girder(s, a, b, 0.33, SEA_GREEN);
        // A glazing bar seats the monitor on the upper chord. Without its
        // return, the underside of a closed pane shows a sliver of sky.
        let slope = Quat::from_rotation_x(-sign * 0.3_f32.atan());
        let seat = a.lerp(b, 0.35) + Vec3::Z * 0.209;
        s.batch
            .oriented(seat, vec3(0.158, 6. * 1.09_f32.sqrt(), 0.218), slope, IRON);
        s.batch.oriented(
            seat + Vec3::Z * 0.142,
            vec3(0.256, 6. * 1.09_f32.sqrt(), 0.091),
            slope,
            ZINC,
        );
        for i in 0..5_u16 {
            let u = f32::from(i) / 5.;
            let p = a.lerp(b, u);
            let q = a.lerp(b, u + 0.2);
            let foot = vec3(x, p.y, 28.79);
            if i > 0 || sign > 0. {
                girder(s, foot, p, 0.203, TEAL);
            }
            girder(s, p, vec3(x, q.y, 28.79), 0.165, TEAL);
            s.batch.block(foot, vec3(0.42, 0.71, 0.57), SEA_GREEN);
            for side in [-1., 1.] {
                s.batch
                    .block(foot + Vec3::X * side * 0.223, vec3(0.052, 0.5, 0.369), IRON);
            }
        }
        let lamp = vec3(x, 20. + sign * 10., 27.04);
        wire(s, lamp, lamp + Vec3::Z * 1.6, 0.055, IRON);
        column(s, lamp, 0.267, 0.16, IRON);
        column(s, lamp - Vec3::Z * 0.18, 0.47, 0.22, SEA_GREEN);
        column(s, lamp - Vec3::Z * 0.274, 0.498, 0.048, ZINC);
        column(s, lamp - Vec3::Z * 0.31, 0.384, 0.062, WARM);
    }
}

fn roof_bay(s: &mut Scene, x: f32, bay: u16) {
    for side in [-1., 1.] {
        let slope = Quat::from_rotation_x(-side * 0.3_f32.atan());
        let stretch = 1.09_f32.sqrt();
        let p = |y: f32| vec3(x, 20. + side * y, 35.18 - 0.3 * y);
        let length = if bay == 0 || bay == 7 { 12.65 } else { 12. };
        let offset = if bay == 0 {
            -0.325
        } else if bay == 7 {
            0.325
        } else {
            0.
        };
        for (start, end) in [(0., 4.), (10., 20.58)] {
            let y = (start + end) * 0.5;
            s.obb(
                p(y) + Vec3::X * offset,
                vec3(length, (end - start) * stretch, 0.235),
                slope,
                ROOF,
            );
            for j in -4..=4_i16 {
                let at = p(y) + vec3(f32::from(j) * 1.32, 0., 0.132);
                s.batch
                    .oriented(at, vec3(0.083, (end - start) * stretch, 0.082), slope, ZINC);
            }
        }
        if !matches!(bay, 1 | 4 | 6) {
            s.obb(p(7.), vec3(length, 6. * stretch, 0.085), slope, GLASS);
            for j in -4..=4_i16 {
                s.batch.oriented(
                    p(7.) + Vec3::X * 1.33 * f32::from(j),
                    vec3(0.098, 6. * stretch, 0.178),
                    slope,
                    TEAL,
                );
            }
        }
        for y in [4., 10.] {
            s.batch.oriented(p(y), vec3(12., 0.235, 0.41), slope, IRON);
        }
        // Purlins sit below the weather skin. The upper catwalk line can
        // rise through the full width of each missing skylight.
        for y in [2., 13., 16., 19.] {
            s.batch
                .oriented(p(y) - Vec3::Z * 0.224, vec3(12., 0.144, 0.236), slope, IRON);
        }
    }
}

fn crane(s: &mut Scene, x: f32, y: f32, bottom: f32) {
    for side in [-1., 1.] {
        let xx = x + side * 1.34;
        cranes::span(s, vec3(xx, 20., 22.69), vec3(37.25, 1.08, 1.96), 4);
        for yy in [2.35, 37.65] {
            let axle = vec3(xx, yy, 21.8);
            wire(
                s,
                axle - Vec3::X * 0.697,
                axle + Vec3::X * 0.697,
                0.65,
                IRON,
            );
            s.trim([xx, yy, 22.11], [1.1, 1.58, 0.86], CRANE);
        }
    }
    rigging::trolley(s, x, y, bottom);
    asset::on_base(
        s,
        asset::CABIN_ID,
        vec3(x, 4.08, 19.22),
        Vec3::splat(0.742),
        Quat::from_rotation_z(PI * 0.5),
    );
}

fn floor(s: &mut Scene) {
    for side in [-1., 1.] {
        let track = 20. + side * 5.;
        s.trim([8., track, 7.004], [134., 0.25, 0.009], RUBBER);
        s.trim([8., track, 7.013], [134., 0.162, 0.013], IRON);
        s.trim([8., track, 7.021], [134., 0.102, 0.011], ZINC);
        s.trim(
            [8., track + 0.43 * side, 7.0005],
            [105., 0.13, 0.002],
            YELLOW,
        );
        for j in -13..=13_i16 {
            let x = 8. + f32::from(j) * 3.58;
            let oxide = weathered(RUST, 0.76 + 0.13 * (x * 1.24 + side).sin());
            s.trim([x, track, 7.008], [0.367, 0.525, 0.014], oxide);
            for sign in [-1., 1.] {
                let seat = vec3(x, track + sign * 0.128, 7.023);
                s.trim(seat.into(), [0.207, 0.134, 0.019], IRON);
                column(s, seat + vec3(0., sign * 0.027, 0.014), 0.034, 0.022, ZINC);
            }
            s.trim([x, track + side * 0.97, 7.0005], [1.12, 0.14, 0.002], CREAM);
        }
    }
    rigging::stock(s);
}

fn mezzanine(s: &mut Scene) {
    // Suspended inspection office. A passage runs under and around it.
    s.solid([1., 36.3, 13.22], [17., 6.6, 0.45], TEAL);
    for x in [-7., 1., 9.] {
        for y in [33.7, 39.] {
            s.solid([x, y, 10.15], [0.28, 0.28, 6.3], IRON);
            s.trim([x, y, 7.36], [0.58, 0.58, 0.72], CEMENT);
            s.trim([x, y, 7.745], [0.546, 0.546, 0.058], RUST);
            for side in [-1., 1.] {
                s.trim([x + side * 0.142, y, 10.355], [0.044, 0.426, 5.217], TEAL);
                for dy in [-0.202, 0.202] {
                    column(s, vec3(x + side * 0.207, y + dy, 7.79), 0.03, 0.051, ZINC);
                }
            }
            s.trim([x, y, 12.856], [0.468, 0.602, 0.282], TEAL);
        }
    }
    rigging::underfloor(s);
    s.solid([1., 37.48, 14.23], [14., 3.84, 1.6], CREAM);
    s.solid([1., 37.48, 17.89], [14.5, 4.19, 0.416], ROOF);
    window(s, vec3(1., 35.56, 16.35), [14., 2.65], true, 11, TEAL, PANE);
    for x in [-6., 8.] {
        window(s, vec3(x, 37.46, 16.35), [3.81, 2.65], false, 3, TEAL, PANE);
    }
    s.solid([1., 39.32, 16.35], [14., 0.124, 2.65], CREAM);
    for x in [-3.16, 1.218, 5.722] {
        s.trim([x, 36.663, 15.182], [2.667, 1.278, 0.324], OAK);
        let monitor = vec3(x + 0.155, 36.376, 15.772);
        s.trim(monitor.into(), [0.855, 0.125, 0.554], RUBBER);
        column(s, monitor - Vec3::Z * 0.342, 0.053, 0.237, ZINC);
        s.trim([x - 0.127, 37.544, 15.495], [0.614, 0.128, 0.891], TEAL);
        for dx in [-0.231, 0.231] {
            let p = vec3(x - 0.127 + dx, 37.544, 15.949);
            wire(s, p, p + Vec3::Z * 0.179, 0.045, ZINC);
        }
        s.trim([x - 0.127, 37.544, 16.184], [0.523, 0.157, 0.177], TEAL);
        s.trim([x, 37.42, 17.521], [2.074, 0.237, 0.342], IRON);
        s.trim([x, 37.42, 17.336], [1.971, 0.214, 0.048], WARM);
    }
    s.trim([6.901, 35.485, 14.772], [1.218, 0.132, 2.647], TEAL);
    s.trim([6.901, 35.41, 15.399], [0.879, 0.059, 0.829], GLASS);
    s.trim([6.537, 35.389, 14.529], [0.231, 0.145, 0.069], ZINC);
    handrail(
        s,
        vec3(-7.5, 33.13, 13.45),
        vec3(9.43, 33.13, 13.45),
        8,
        CRANE,
    );
    let at = vec3(13.45, 34., 10.21);
    s.obb(
        at,
        vec3(10.21, 1.53, 0.218),
        Quat::from_rotation_y(0.677),
        IRON,
    );
    for n in 0..31_u16 {
        let t = f32::from(n) / 31.;
        s.trim(
            [9.44 + t * 8., 34., 13.394 - t * 6.37],
            [0.31, 1.5, 0.139],
            ZINC,
        );
    }
    for y in [33.29, 34.71] {
        handrail(s, vec3(9.44, y, 13.43), vec3(17.44, y, 7.), 5, CRANE);
    }
}
