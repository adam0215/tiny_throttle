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
        (123., -56., 2),
        (136., -56., 1),
        (150., -69., 2),
        (141., -62., 2),
        (125., -63., 1),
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
    for (x, y, yaw) in [
        (-53.92, 4.217, -0.695),
        (37.21, -62.08, 2.346),
        (62.71, 34.58, -1.773),
        (-33.51, 62.36, 0.346),
        (-19.51, 33.231, 0.121),
    ] {
        use crate::world::mesh::asset;
        asset::on_base(
            s,
            asset::FORKLIFT_ID,
            vec3(x, y, 7.),
            Vec3::ONE,
            Quat::from_rotation_z(yaw),
        );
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
