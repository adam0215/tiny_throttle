//! A 96 × 40 m plate shop. The workshop uses 12 m bays. The portals in
//! opposite walls, the gap in the monitors and the split crane rails all
//! stay open even when viewed along a line through several bays.
use super::*;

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

fn long_wall(s: &mut Scene, y: f32) {
    let outer = if y == 0. { -1. } else { 1. };
    for bay in 0..8_u16 {
        let x = -34. + 12. * f32::from(bay);
        let frame = [0.265, 0.31, 0.293, 3.];
        if matches!(bay, 1 | 4 | 6) {
            // Rolled shutter, housing, runners and yellow protective uprights.
            s.solid([x, y, 17.55], [12., 0.46, 1.9], BRICK);
            s.trim([x, y + 0.28 * outer, 16.97], [11.45, 0.42, 0.68], ROOF);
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
            mullions(s, vec3(x, y, 13.41), 11.6, 4.7, true, 10, frame);
            s.trim([x, y, 11.06], [11.5, 0.7, 0.19], SLIP);
            for z in [8.78, 15.87, 17.89] {
                s.trim([x, y, z], [12., 0.493, 0.11], LIGHT_BRICK);
            }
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
                mullions(s, vec3(x + dx, y, 24.), 2.3, 6.4, true, 2, frame);
            }
        } else {
            mullions(s, vec3(x, y, 24.), 11.6, 6.4, true, 10, frame);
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

fn end_wall(s: &mut Scene, x: f32) {
    let outer = if x < 0. { -1. } else { 1. };
    for side in [-1., 1.] {
        let y = 20. + side * 14.75;
        s.solid([x, y, 14.4], [0.48, 10.5, 14.8], BRICK);
        s.solid([x, y, 8.], [0.61, 10.5, 2.], SLIP);
        let door = vec3(x + outer * 0.47, 20. + side * 12.98, 14.23);
        s.solid(door.into(), [0.36, 8.85, 14.46], SEA_GREEN);
        for j in -5..=5_i16 {
            s.batch.block(
                door + vec3(outer * 0.205, f32::from(j) * 0.851, 0.),
                vec3(0.07, 0.097, 14.4),
                TEAL,
            );
        }
        for dz in [-7.1, -3.2, 0., 3.2, 7.1] {
            s.batch.block(
                door + vec3(outer * 0.22, 0., dz),
                vec3(0.112, 8.8, 0.136),
                TEAL,
            );
        }
        for dz in [-5.2, 5.2] {
            let at = door + vec3(0.27 * outer, 0., dz);
            wire(
                s,
                at + vec3(0., -4.3 * side, -1.85),
                at + vec3(0., 4.3 * side, 1.85),
                0.097,
                IRON,
            );
        }
        s.batch.block(
            door + vec3(0., -4.35 * side, 0.),
            vec3(0.381, 0.18, 14.46),
            CRANE,
        );
        for dy in [-1., 1.] {
            s.batch.block(
                door + vec3(0.271 * outer, dy * 2., -3.32),
                vec3(0.071, 2.24, 0.72),
                GLASS,
            );
        }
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
    s.trim([x + outer * 0.64, 20., 21.92], [0.36, 39.6, 0.39], IRON);
    for dy in [-15., -5., 5., 15.] {
        mullions(s, vec3(x, 20. + dy, 26.42), 10., 5., false, 8, TEAL);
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
    // Enamel lettering on a weathered timber sign above the rolling doors.
    for sign in [-1., 1.] {
        let center = vec3(x + outer * 0.286, 20. + sign * 6., 22.94);
        for i in 0..=8_u16 {
            s.batch.block(
                center + vec3(0., (f32::from(i) - 4.) * 0.89, 0.),
                vec3(0.12, 0.31, 0.204),
                CREAM,
            );
        }
    }
    let center = vec3(x + outer * 0.305, 20., 22.89);
    s.batch.block(center, vec3(0.12, 2.8, 1.8), IRON);
    // Stencil 02 is visible from both ends of the building.
    for digit in [0_u16, 2] {
        for j in 0..7 {
            let segment = if digit == 0 { 0b1110111 } else { 0b1011101 };
            if segment & (1 << j) == 0 {
                continue;
            }
            let dx = if digit == 0 { -0.61 } else { 0.61 };
            let (y, z, w, h) = match j {
                0 => (0., 0.64, 0.94, 0.164),
                1 => (-0.39, 0.32, 0.16, 0.64),
                2 => (0.39, 0.32, 0.16, 0.64),
                3 => (0., 0., 0.94, 0.164),
                4 => (-0.39, -0.32, 0.16, 0.64),
                5 => (0.39, -0.32, 0.16, 0.64),
                _ => (0., -0.64, 0.94, 0.164),
            };
            s.batch.block(
                center + vec3(outer * 0.071, (dx + y) * outer, z),
                vec3(0.035, w, h),
                CREAM,
            );
        }
    }
}

fn roof_frame(s: &mut Scene, x: f32) {
    s.solid([x, 20., 28.72], [0.37, 40., 0.35], TEAL);
    for sign in [-1., 1.] {
        let a = vec3(x, 20., 34.89);
        let b = vec3(x, 20. + 20. * sign, 28.89);
        girder(s, a, b, 0.33, SEA_GREEN);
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
        s.solid([xx, 20., 22.69], [0.81, 37.25, 1.96], CRANE);
        for z in [21.79, 23.61] {
            s.trim([xx, 20., z], [1.08, 37.35, 0.185], YELLOW);
        }
        for k in -7..=7_i16 {
            s.trim(
                [xx, 20. + f32::from(k) * 2.29, 22.7],
                [0.931, 0.088, 1.67],
                OXIDE,
            );
        }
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
    s.solid([x, y, 23.96], [4.12, 4., 0.56], IRON);
    s.solid([x, y, 24.69], [2.5, 2.34, 0.92], SEA_GREEN);
    s.solid([x, 4.08, 20.45], [2.36, 2.61, 2.33], CRANE);
    for dx in [-1.12, 1.12] {
        s.trim([x + dx, 4.08, 20.68], [0.16, 2.11, 1.49], GLASS);
    }
    s.trim([x, 5.32, 20.68], [2.08, 0.19, 1.49], GLASS);
    for side in [-1., 1.] {
        for dy in [-0.34, 0.34] {
            wire(
                s,
                vec3(x + side * 0.61, y + dy, 23.69),
                vec3(x + side * 0.225, y + dy, bottom + 1.12),
                0.055,
                IRON,
            );
        }
    }
    s.solid([x, y, bottom + 1.06], [0.63, 1.15, 0.77], YELLOW);
    for sign in [-1., 1.] {
        let p = vec3(x + sign * 0.35, y, bottom + 1.09);
        wire(s, p - Vec3::X * 0.05, p + Vec3::X * 0.05, 0.43, IRON);
    }
    column(s, vec3(x, y, bottom + 0.53), 0.151, 0.4, IRON);
    for i in 0..7_u16 {
        let p = |a: f32| {
            vec3(
                x,
                y + 0.27 + 0.27 * a.cos(),
                bottom + 0.302 + 0.27 * a.sin(),
            )
        };
        let t = f32::from(i) * 0.47;
        wire(s, p(PI + t), p(PI + t + 0.47), 0.117, IRON);
    }
}

fn floor(s: &mut Scene) {
    for side in [-1., 1.] {
        let track = 20. + side * 5.;
        s.trim([8., track, 7.004], [134., 0.25, 0.009], IRON);
        s.trim([8., track, 7.012], [134., 0.104, 0.012], ZINC);
        s.trim(
            [8., track + 0.43 * side, 7.004],
            [105., 0.13, 0.009],
            YELLOW,
        );
        for j in -13..=13_i16 {
            let x = 8. + f32::from(j) * 3.58;
            s.trim([x, track, 7.01], [0.4, 0.52, 0.012], IRON);
            s.trim([x, track + side * 0.97, 7.006], [1.12, 0.14, 0.013], CREAM);
        }
    }
    // Plate stock on wooden dunnage, high enough for a low skim.
    for (x, y, n) in [
        (-34., 6., 6_u16),
        (-9., 36., 12),
        (3., 6., 7),
        (26., 32., 4),
        (48., 7., 9),
    ] {
        for dx in [-3., 0., 3.] {
            s.trim([x + dx, y, 7.12], [0.35, 3.8, 0.24], OAK);
        }
        for i in 0..n {
            s.trim(
                [x + f32::from(i % 3) * 0.15, y, 7.306 + f32::from(i) * 0.14],
                [8.53, 3.74, 0.132],
                if i % 3 == 0 { RUST } else { IRON },
            );
        }
        let h = 0.24 + f32::from(n) * 0.14;
        s.collider(vec3(x + 0.12, y, 7. + h * 0.5), vec3(8.76, 3.74, h));
    }
}

fn mezzanine(s: &mut Scene) {
    // Suspended inspection office. A passage runs under and around it.
    s.solid([1., 36.3, 13.22], [17., 6.6, 0.45], TEAL);
    for x in [-7., 1., 9.] {
        for y in [33.7, 39.] {
            s.solid([x, y, 10.15], [0.28, 0.28, 6.3], IRON);
            s.trim([x, y, 7.36], [0.58, 0.58, 0.72], CEMENT);
        }
    }
    s.solid([1., 37.48, 14.23], [14., 3.84, 1.6], CREAM);
    s.solid([1., 37.48, 17.89], [14.5, 4.19, 0.416], ROOF);
    mullions(s, vec3(1., 35.56, 16.35), 14., 2.65, true, 11, TEAL);
    for x in [-6., 8.] {
        mullions(s, vec3(x, 37.46, 16.35), 3.81, 2.65, false, 3, TEAL);
    }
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
