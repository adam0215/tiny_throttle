//! Bridge-crane equipment. The same bronze sheave centres drive the four
//! rope tangencies and the lower hook block at every lifting height.
use super::*;
use crate::world::mesh::asset;

pub(super) fn trolley(s: &mut Scene, x: f32, y: f32, bottom: f32) {
    // Open trolley frame. The rope falls run through the centre to the drum.
    for side in [-1., 1.] {
        let xx = x + side * 1.34;
        s.solid([xx, y, 24.03], [0.52, 4.12, 0.63], TEAL);
        s.batch.oriented(
            vec3(xx + side * 0.283, y, 24.045),
            vec3(2.046, 0.064, 0.363),
            Quat::from_rotation_z(side * PI * 0.5),
            LOAD,
        );
        s.trim([xx, y, 23.79], [0.71, 4.15, 0.12], IRON);
        s.trim([xx, y, 24.34], [0.74, 4.23, 0.125], SEA_GREEN);
        for dy in [-1.57, 1.57] {
            let at = vec3(xx, y + dy, 24.01);
            wire(s, at - Vec3::X * 0.39, at + Vec3::X * 0.39, 0.74, IRON);
            wire(s, at - Vec3::X * 0.45, at + Vec3::X * 0.45, 0.47, ZINC);
            s.trim([xx, y + dy, 24.32], [0.951, 0.93, 0.31], CRANE);
        }
        let yy = y + side * 1.504;
        s.solid([x, yy, 24.11], [2.26, 0.36, 0.48], SEA_GREEN);
        s.trim([x, yy, 24.37], [2.26, 0.547, 0.097], IRON);
    }

    let drum = vec3(x, y, 24.657);
    pipe(s, drum - Vec3::X, drum + Vec3::X, 1.06, IRON);
    for sign in [-1., 1.] {
        let end = drum + Vec3::X * (0.945 * sign);
        wire(s, end - Vec3::X * 0.062, end + Vec3::X * 0.062, 1.42, CRANE);
        let motor = end + Vec3::X * (0.58 * sign);
        wire(
            s,
            motor - Vec3::X * 0.51,
            motor + Vec3::X * 0.51,
            0.89,
            SEA_GREEN,
        );
        for j in -2..=2_i16 {
            let p = motor + Vec3::X * (f32::from(j) * 0.118);
            wire(s, p - Vec3::X * 0.023, p + Vec3::X * 0.023, 0.958, TEAL);
        }
    }
    for i in -12..=12_i16 {
        let p = drum + Vec3::X * (f32::from(i) * 0.069);
        wire(
            s,
            p - Vec3::X * 0.026,
            p + Vec3::X * 0.026,
            1.114,
            [0.352, 0.361, 0.375, 3.],
        );
    }

    // Festoon cable loops follow the trolley. Most carriers nest at the
    // service end when the travelling winch is at the near end of the bay.
    let support = x + 1.954;
    s.trim([support, 20., 23.448], [0.113, 36., 0.157], IRON);
    let at = |yy| vec3(support, yy, 23.31);
    let mut last = at(37.51);
    for j in 1..=12_u16 {
        let t = f32::from(j) / 12.;
        let end = at(37.51 + (y - 37.51) * t.powf(1.11));
        let drop = 1.52 - (end.y - last.y).abs() * 0.293;
        s.batch.block(last, vec3(0.236, 0.265, 0.207), CRANE);
        catenary(s, last, end, drop, 0.062, RUBBER);
        last = end;
    }
    s.solid([support, y, 24.02], [0.472, 1.51, 0.962], SEA_GREEN);
    for k in -3..=3_i16 {
        s.trim(
            [support + 0.24, y, 24.02 + f32::from(k) * 0.084],
            [0.037, 1.16, 0.046],
            IRON,
        );
    }

    let base = vec3(x, y, bottom);
    let yaw = Quat::from_rotation_z(if y > 20. { 0.182 } else { -0.212 });
    cranes::pulley(s, drum, bottom, Quat::IDENTITY, yaw, 1.);
    if y > 20. {
        // The red master link sits across the throat of the forged hook.
        let hang = base + Vec3::Z * (0.418 - asset::SLING.pack.size[2]);
        asset::on_base(
            s,
            asset::SLING_ID,
            hang,
            Vec3::ONE,
            yaw * Quat::from_rotation_z(-0.351),
        );
    }
}

// Profiles from the rolling mill kept on separate bearers. The open webs
// distinguish these sections from the flat plate blanks beside them.
fn rolled_beams(s: &mut Scene, x: f32, y: f32, yaw: f32, height: u16) {
    s.group(Vec3::ZERO, vec3(x, y, 7.), yaw, |s| {
        for level in 0..height {
            let n = f32::from(level);
            let width = 3. / (1. + 0.41 * n);
            let base = n * 0.57;
            for dx in [-3.61, -1.02, 2.92] {
                s.solid([dx, 0., base + 0.069], [0.213, width, 0.138], OAK);
            }
            for i in 0..(5 - level) {
                let v = f32::from(i);
                let centre = vec3(
                    0.394 * (v * 8.105 + x).sin(),
                    0.466 * (v - 2. + n * 0.5),
                    base + 0.354,
                );
                let length = 9.289 + 0.528 * (v * 4.6 + y).cos();
                let paint = match (level + i) % 4 {
                    0 => TEAL,
                    2 => RUST,
                    _ => IRON,
                };
                s.batch.block(centre, vec3(length, 0.041, 0.383), paint);
                for edge in [-1., 1.] {
                    let p = centre + Vec3::Z * edge * 0.192;
                    s.batch.block(p, vec3(length, 0.356, 0.048), paint);
                    s.batch
                        .block(p - Vec3::Y * 0.177, vec3(length, 0.008, 0.029), SLIP);
                    for side in [-1., 1.] {
                        s.batch.block(
                            p + Vec3::X * (length * 0.5 * side),
                            vec3(0.019, 0.357, 0.047),
                            if i % 2 == 0 { OXIDE } else { SLIP },
                        );
                    }
                }
                s.collider(centre, vec3(length, 0.349, 0.429));
            }
        }
    });
}

// The rear office is carried on two rows of columns. Drop the strips
// between the joists, below the tray, with a clear approach on both sides.
pub(super) fn underfloor(s: &mut Scene) {
    for y in [33.7, 39.] {
        s.trim([1., y, 12.924], [16.84, 0.178, 0.146], TEAL);
        s.trim([1., y, 12.856], [16.84, 0.331, 0.036], IRON);
    }
    for x in [-7., -3., 1., 5., 9.] {
        s.trim([x, 36.35, 12.89], [0.112, 5.41, 0.213], TEAL);
        s.trim([x, 36.35, 12.79], [0.202, 5.41, 0.04], IRON);
        let p = vec3(x, 35.293, 12.686);
        s.trim(p.into(), [0.074, 0.646, 0.056], ZINC);
        wire(s, p, p + Vec3::Z * 0.14, 0.032, ZINC);
    }
    for i in 0..4_u16 {
        let p = vec3(-7. + f32::from(i) * 4., 35.3, 12.711);
        for offset in [-0.206, -0.079, 0.046, 0.189] {
            let a = p + Vec3::Y * offset;
            catenary(
                s,
                a,
                a + 4. * Vec3::X,
                0.142 + offset * 0.491,
                0.049,
                RUBBER,
            );
        }
    }
    for x in [-5., -1., 3., 7.] {
        for shift in [-0.66, 0.66] {
            let a = vec3(x + shift, 36.498, 12.989);
            wire(s, a, a - Vec3::Z * 0.481, 0.021, IRON);
        }
        let fit = vec3(x, 36.498, 12.449);
        s.trim(fit.into(), [1.961, 0.428, 0.12], TEAL);
        s.trim((fit - Vec3::Z * 0.063).into(), [2.023, 0.484, 0.042], ZINC);
        let diffuser = if x == 3. {
            SLIP
        } else {
            [0.85, 0.91, 0.86, 16.]
        };
        s.trim(
            (fit - Vec3::Z * 0.139).into(),
            [1.878, 0.352, 0.121],
            diffuser,
        );
        for dx in [-0.83, -0.41, 0., 0.41, 0.83] {
            s.trim([x + dx, 36.498, 12.314], [0.023, 0.387, 0.151], IRON);
        }
    }
}

pub(super) fn stock(s: &mut Scene) {
    asset::on_base(
        s,
        asset::FITTERS_ID,
        vec3(-9.56, 1.38, 7.),
        Vec3::ONE,
        Quat::from_rotation_z(PI),
    );
    for (x, y, yaw, scale) in [
        (-10.73, 35.98, 0.063, vec3(1., 1., 1.)),
        (-34.29, 6.01, -0.17, vec3(0.82, 0.94, 0.88)),
        (25.31, 31.71, 2.836, vec3(1.13, 1., 0.74)),
    ] {
        asset::on_base(
            s,
            asset::PLATES_ID,
            vec3(x, y, 7.),
            scale,
            Quat::from_rotation_z(yaw),
        );
    }
    rolled_beams(s, 1.7, 5.54, 0.051, 2);
    rolled_beams(s, 47.83, 7.61, -0.135, 3);
    for (x, y, yaw) in [(-14.73, 32.61, -1.865), (-29., 4.2, -0.114)] {
        asset::on_base(
            s,
            asset::WELDER_ID,
            vec3(x, y, 7.),
            Vec3::ONE,
            Quat::from_rotation_z(yaw),
        );
    }
}
