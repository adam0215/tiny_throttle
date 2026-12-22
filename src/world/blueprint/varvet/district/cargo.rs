use super::*;

pub(super) fn build(s: &mut Scene) {
    for (x, y, n) in [
        (-155., -62., 2_u16),
        (-172., -62., 1),
        (-158., -42., 3),
        (-144., -42., 2),
        (-131., -42., 1),
        (-165., -37., 1),
        (-137., -27., 2),
        (-149.4, -27., 2),
        (-153., -18., 1),
        (-119., -18., 1),
        (126., -47., 2),
        (139., -47., 1),
        (150., -63., 2),
        (140., -42., 2),
        (126., -42., 1),
        (151., -42., 1),
        (-85., 6., 1),
        (-72.5, 6., 2),
        (-74., 9., 1),
        (-65., 39., 2),
        (-50.5, 39., 1),
        (95., 8., 1),
        (95., 12., 2),
        (108., 12., 1),
        (87., 27., 2),
        (75., 32., 1),
        (-130., 111., 2),
        (-90., 111., 2),
        (-78., 111., 1),
        (-84., 116., 1),
        (-14., 104., 1),
        (55., 111., 1),
        (68., 111., 2),
        (71., 115., 2),
    ] {
        for tier in 0..n {
            let paint = match ((x + y) + f32::from(tier) * 17.5_f32).rem_euclid(5.) {
                a if a < 1. => SEA_GREEN,
                a if a < 2. => OXIDE,
                a if a < 3. => [0.125, 0.27, 0.439, 19.],
                a if a < 4. => RUST,
                _ => [0.741, 0.699, 0.529, 19.],
            };
            container(s, vec3(x, y, 7. + 2.59 * f32::from(tier)), paint);
        }
    }
    for i in 0..3_u16 {
        let x = -117. - f32::from(i) * 12.19;
        // A partly unstuffed, end-opening container. No collision box
        // or other detail may close this 2.25 m through passage.
        for sign in [-1., 1.] {
            s.solid([x, 35. + 1.174 * sign, 8.295], [12.19, 0.092, 2.59], OXIDE);
            s.solid([x, 35., 8.295 + 1.24 * sign], [12.19, 2.43, 0.109], RUST);
            for k in -11..=11_i16 {
                s.trim(
                    [x + f32::from(k) * 0.51, 35. + 1.175 * sign, 8.295],
                    [0.173, 0.125, 2.51],
                    OXIDE,
                );
            }
            s.trim(
                [x + 6.01, 35. + sign * 1.17, 8.295],
                [0.121, 0.157, 2.59],
                CRANE,
            );
        }
    }
    for (x, y) in [(-54., 4.7), (38., -62.4), (62., 35.), (-33., 62.)] {
        forklift(s, vec3(x, y, 7.));
    }
    for (x, y, n) in [
        (-79., -10.14, 3_u16),
        (-113., 24., 3),
        (-81., 40., 1),
        (27., -70., 4),
        (152., -51., 2),
        (91., 15., 2),
    ] {
        for i in 0..n {
            let p = vec3(x + f32::from(i) * 2.11, y, 7.96);
            pipe(s, p - Vec3::Y * 0.67, p + Vec3::Y * 0.67, 1.14, IRON);
            for j in -5..=5_i16 {
                let v = p + Vec3::Y * 0.106 * f32::from(j);
                wire(s, v - Vec3::Y * 0.06, v + Vec3::Y * 0.06, 1.22, RUST);
            }
            for side in [-1., 1.] {
                let at = p + Vec3::Y * side * 0.68;
                wire(s, at - Vec3::Y * 0.064, at + Vec3::Y * 0.064, 1.92, OAK);
                wire(s, at - Vec3::Y * 0.073, at + Vec3::Y * 0.073, 0.29, IRON);
            }
        }
    }
}

fn container(s: &mut Scene, p: Vec3, paint: Paint) {
    let center = p + Vec3::Z * 1.295;
    s.solid(center.into(), [12.19, 2.44, 2.59], paint);
    for sign in [-1., 1.] {
        let edge = center + Vec3::Y * 1.222 * sign;
        for j in -10..=10_i16 {
            s.batch.block(
                edge + Vec3::X * 0.553 * f32::from(j),
                vec3(0.231, 0.078, 2.39),
                paint,
            );
        }
        let end = center + Vec3::X * sign * 6.11;
        for side in [-1., 1.] {
            s.batch.block(
                edge + Vec3::Z * side * 1.224,
                vec3(12.23, 0.147, 0.143),
                paint,
            );
            s.batch
                .block(end + Vec3::Y * side * 1.155, vec3(0.15, 0.209, 2.58), paint);
            let rod = end + vec3(sign * 0.051, 0.48 * side, 0.);
            s.batch.block(rod, vec3(0.078, 0.074, 2.41), ZINC);
            s.batch.block(
                rod + vec3(0., 0.17 * side, -0.519),
                vec3(0.108, 0.41, 0.09),
                ZINC,
            );
        }
        s.batch.block(end, vec3(0.032, 0.032, 2.49), IRON);
        // Faded labels and the white ISO inspection block.
        let label = edge + vec3(4.971, sign * 0.039, 0.64);
        s.batch.block(label, vec3(1.47, 0.035, 0.56), CREAM);
        s.batch.block(
            label + vec3(0.12, 0., -0.44),
            vec3(1.23, 0.037, 0.108),
            CREAM,
        );
    }
}

fn forklift(s: &mut Scene, p: Vec3) {
    let block =
        |s: &mut Scene, at: Vec3, size: Vec3, paint: Paint| s.batch.block(p + at, size, paint);
    s.collider(p + vec3(0., 0., 1.21), vec3(2.94, 1.61, 2.42));
    block(s, vec3(-0.15, 0., 0.562), vec3(2.68, 1.31, 0.72), CRANE);
    block(s, vec3(-0.99, 0., 1.043), vec3(0.99, 1.41, 0.562), CRANE);
    block(s, vec3(-1.48, 0., 0.478), vec3(0.18, 1.48, 0.339), IRON);
    block(s, vec3(0., 0., 2.419), vec3(1.744, 1.439, 0.101), IRON);
    for side in [-1., 1.] {
        for dx in [-0.984, 0.806] {
            let radius = if dx > 0. { 0.459 } else { 0.353 };
            let axle = p + vec3(dx, side * 0.69, radius);
            wire(
                s,
                axle - Vec3::Y * 0.179,
                axle + Vec3::Y * 0.179,
                radius * 2.,
                RUBBER,
            );
            wire(
                s,
                axle - Vec3::Y * 0.19,
                axle + Vec3::Y * 0.19,
                radius * 1.15,
                ROOF,
            );
            wire(
                s,
                axle - Vec3::Y * 0.214,
                axle + Vec3::Y * 0.214,
                radius * 0.64,
                IRON,
            );
        }
        for dx in [-0.756, 0.669] {
            block(
                s,
                vec3(dx, side * 0.619, 1.62),
                vec3(0.095, 0.091, 1.59),
                IRON,
            );
        }
        block(
            s,
            vec3(1.426, side * 0.495, 1.45),
            vec3(0.196, 0.175, 2.9),
            IRON,
        );
        block(
            s,
            vec3(2.287, side * 0.393, 0.136),
            vec3(1.63, 0.153, 0.079),
            IRON,
        );
        block(
            s,
            vec3(1.538, side * 0.393, 0.594),
            vec3(0.088, 0.153, 1.),
            IRON,
        );
        block(
            s,
            vec3(-1.502, side * 0.492, 1.),
            vec3(0.041, 0.17, 0.108),
            RED,
        );
    }
    block(s, vec3(1.426, 0., 2.824), vec3(0.207, 1.332, 0.151), IRON);
    column(s, p + vec3(-0.473, 0., 2.583), 0.103, 0.262, YELLOW);
    block(s, vec3(-0.16, 0., 1.16), vec3(0.61, 0.576, 0.086), RUBBER);
    block(s, vec3(-0.46, 0., 1.411), vec3(0.113, 0.574, 0.57), RUBBER);
    wire(
        s,
        p + vec3(0.46, 0., 0.91),
        p + vec3(0.34, 0., 1.43),
        0.092,
        IRON,
    );
    column(s, p + vec3(0.34, 0., 1.43), 0.2, 0.052, RUBBER);
}
