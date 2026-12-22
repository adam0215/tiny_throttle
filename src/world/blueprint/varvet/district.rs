//! Shared steam and electrical services tie the old brick workshops into
//! the active quay. The north side follows the original mill boundaries.
mod cargo;
mod utility;
use super::*;

pub(super) fn build(s: &mut Scene) {
    for (x, y, n, paint) in [
        (-125., 78., 6, BRICK),
        (-33., 89., 4, LIGHT_BRICK),
        (74., 87., 5, BRICK),
    ] {
        works(s, x, y, n, paint);
    }
    offices(s);
    footbridge(s);
    utility::build(s);
    cargo::build(s);
    verge(s);
}

// Each workshop has open ends under a row of northlight roofs. The
// width follows the module count so the interior is continuous.
fn works(s: &mut Scene, x: f32, y: f32, n: u16, paint: Paint) {
    let width = f32::from(n) * 9.;
    let west = x - width * 0.5;
    let pitch = 0.5_f32.atan();
    let w = 9. * 1.25_f32.sqrt();
    for bay in 0..n {
        let xx = west + f32::from(bay) * 9. + 4.5;
        let roof = vec3(xx, y, 19.41);
        let q = Quat::from_rotation_y(pitch);
        s.obb(roof, vec3(w + 0.12, 26., 0.21), q, ROOF);
        for j in -5..=5_i16 {
            s.batch.oriented(
                roof + vec3(0., 2.34 * f32::from(j), 0.127),
                vec3(w, 0.071, 0.078),
                q,
                ZINC,
            );
        }
        if bay % 3 != 1 {
            mullions(s, vec3(xx - 4.5, y, 19.37), 25., 4.51, false, 16, SEA_GREEN);
        }
        s.solid([xx - 4.5, y, 17.15], [0.236, 25.9, 0.26], TEAL);
        for sign in [-1., 1.] {
            let wall = y + 12.5 * sign;
            let footing = vec3(xx - 4.5, wall, 7.);
            s.solid([xx, wall, 7.83], [9., 0.52, 1.66], CEMENT);
            s.solid([xx, wall, 9.98], [9., 0.391, 2.64], paint);
            mullions(s, vec3(xx, wall, 13.43), 9., 4.26, true, 7, TEAL);
            s.solid([xx, wall, 16.35], [9., 0.39, 1.58], paint);
            s.solid((footing + Vec3::Z * 5.25).into(), [0.54, 0.61, 10.5], paint);
            for h in [8.6, 11.31, 15.59, 17.] {
                s.trim(
                    [xx, wall, h],
                    [9., 0.56, 0.17],
                    if h == 17. { IRON } else { LIGHT_BRICK },
                );
            }
            // Infill follows the sawtooth instead of blocking the roof exit.
            for j in 0..9_u16 {
                let height = (8.5 - f32::from(j)) * 0.5;
                s.solid(
                    [xx - 4. + f32::from(j), wall, 17.14 + height * 0.5],
                    [1., 0.29, height],
                    SEA_GREEN,
                );
            }
            let top = footing + Vec3::Z * 14.64;
            girder(s, top, vec3(xx + 4.5, wall, 17.14), 0.176, TEAL);
            let rail = footing + vec3(0.52, 0.44 * sign, 0.);
            wire(s, rail, rail + Vec3::Z * 10.19, 0.169, ZINC);
            s.trim([xx, wall + sign * 0.43, 17.13], [9., 0.36, 0.23], IRON);
        }
        s.solid([xx - 4.5, y, 16.64], [0.278, 25.51, 0.4], SEA_GREEN);
        for dir in [-1., 1.] {
            girder(
                s,
                vec3(xx - 4.5, y + dir * 11.97, 13.2),
                vec3(xx - 4.5, y + dir * 8.9, 16.59),
                0.25,
                SEA_GREEN,
            );
        }
        let lamp = vec3(xx - 4.5, y, 16.21);
        s.batch.block(lamp, vec3(0.483, 2.34, 0.23), IRON);
        s.batch
            .block(lamp - Vec3::Z * 0.143, vec3(0.307, 2.245, 0.078), WARM);
    }
    for end in [-1., 1.] {
        let xx = x + end * width * 0.5;
        s.solid([xx, y, 16.13], [0.46, 25., 2.02], paint);
        for sign in [-1., 1.] {
            let yy = y + 8.61 * sign;
            s.solid([xx, yy, 11.06], [0.46, 7.81, 8.12], paint);
            s.solid(
                [xx + end * 0.34, yy - 1.09 * sign, 11.08],
                [0.24, 5.64, 8.16],
                TEAL,
            );
            for delta in -3..=3_i16 {
                s.trim(
                    [
                        xx + end * 0.497,
                        yy - 1.09 * sign + f32::from(delta) * 0.822,
                        11.08,
                    ],
                    [0.071, 0.156, 8.06],
                    SEA_GREEN,
                );
            }
            s.trim(
                [xx + end * 0.427, yy + 1.94 * sign, 13.6],
                [0.479, 0.824, 0.52],
                IRON,
            );
            s.trim(
                [xx + end * 0.671, yy + 1.94 * sign, 13.57],
                [0.058, 0.676, 0.34],
                WARM,
            );
        }
        s.trim([xx + end * 0.41, y, 15.34], [0.38, 23.12, 0.31], IRON);
    }
    // Clear centre aisle between the two rack lines.
    for side in [-1., 1.] {
        for j in 0..n {
            let x0 = west + 4.5 + f32::from(j) * 9.;
            let y0 = y + side * 9.36;
            s.solid([x0, y0, 7.49], [7.83, 2.98, 0.98], IRON);
            if j % 3 == 0 {
                for k in -2..=2_i16 {
                    let p = vec3(x0, y0 + 0.55 * f32::from(k), 8.248);
                    pipe(s, p - Vec3::X * 3.79, p + Vec3::X * 3.79, 0.53, RUST);
                }
            } else {
                s.solid([x0, y0, 8.59], [7.11, 2.85, 1.22], OAK);
                for dx in [-2.7, -1., 1., 2.7] {
                    s.trim([x0 + dx, y0, 8.59], [0.114, 2.87, 1.24], IRON);
                }
            }
        }
        s.trim(
            [x, y + side * 4.12, 7.005],
            [width - 0.1, 0.131, 0.011],
            YELLOW,
        );
    }
}

fn offices(s: &mut Scene) {
    // A newer three-storey brick administration block on columns.
    let x = 11.;
    let y = 87.;
    for i in -3..=3_i16 {
        for dy in [-5.64, 5.64] {
            let p = vec3(x + f32::from(i) * 5.82, y + dy, 7.);
            s.solid((p + Vec3::Z * 2.39).into(), [0.62, 0.62, 4.78], CEMENT);
            s.trim((p + Vec3::Z * 0.53).into(), [0.654, 0.654, 1.06], TEAL);
        }
    }
    for i in 0..3_i16 {
        let z = 11.47 + f32::from(i) * 3.54;
        s.solid([x, y, z + 1.77], [38., 13.75, 3.54], BRICK);
        s.trim([x, y, z + 0.18], [38.44, 14.01, 0.36], CEMENT);
        for sign in [-1., 1.] {
            let delta = sign * 6.92;
            for j in -5..=5_i16 {
                let center = vec3(x + f32::from(j) * 3.33, y + delta, z + 2.01);
                let tint = if (j + i) % 5 == 1 && sign < 0. {
                    [0.78, 0.61, 0.33, 15.]
                } else {
                    GLASS
                };
                s.batch.block(center, vec3(2.64, 0.16, 1.73), tint);
                s.batch.block(
                    center + Vec3::Y * sign * 0.073,
                    vec3(0.097, 0.147, 1.84),
                    CREAM,
                );
                s.batch
                    .block(center - Vec3::Z * 0.913, vec3(2.82, 0.37, 0.105), CREAM);
                for dx in [-1.34, 1.34] {
                    s.batch
                        .block(center + Vec3::X * dx, vec3(0.085, 0.196, 1.84), CREAM);
                }
            }
        }
    }
    s.solid([x, y, 22.26], [38.96, 14.61, 0.37], ROOF);
    for dx in [-11., 4., 11.] {
        s.solid([x + dx, y, 23.43], [3.57, 3.51, 2.], ZINC);
        for d in [-0.93, 0., 0.93] {
            s.vent(vec3(x + dx + d, y - 1.77, 23.73));
            s.vent(vec3(x + dx + d, y - 1.77, 23.03));
        }
    }
    let core = vec3(28., 87., 9.2);
    s.solid(core.into(), [4., 9., 4.4], TEAL);
    mullions(s, core - Vec3::Y * 4.56, 4., 4.35, true, 4, IRON);
}

fn footbridge(s: &mut Scene) {
    // Factory walkway from the long wall to the machine shop.
    let x = -34.;
    let y = 58.25;
    s.solid([x, y, 14.79], [4., 36.5, 0.36], TEAL);
    s.solid([x, y, 18.42], [4.32, 36.64, 0.17], ROOF);
    for sign in [-1., 1.] {
        let xx = x + sign * 1.89;
        s.solid([xx, y, 15.45], [0.229, 36.5, 1.04], SEA_GREEN);
        s.solid([xx, y, 18.19], [0.24, 36.5, 0.36], SEA_GREEN);
        for j in 0..6_u16 {
            let yy = 40.19 + f32::from(j) * 6.;
            s.solid([xx, yy, 16.68], [0.257, 0.257, 3.58], TEAL);
            if matches!(j, 0 | 3 | 5) {
                mullions(s, vec3(xx, yy + 3., 16.988), 5.91, 2.066, false, 5, TEAL);
            }
            if matches!(j, 0 | 2 | 5) {
                s.solid([xx, yy + 0.69, 10.91], [0.37, 0.52, 7.82], TEAL);
                girder(
                    s,
                    vec3(xx, yy + 0.69, 12.41),
                    vec3(xx, yy + 3., 14.63),
                    0.237,
                    TEAL,
                );
            }
        }
    }
}

fn verge(s: &mut Scene) {
    // Grasses follow the abandoned track bed and the expansion joints.
    for (x, y, l) in [
        (-82., -0.13, 32.),
        (-158., 42., 58.),
        (-140., -52., 45.),
        (-32., 40.8, 82.),
        (79., 41.14, 52.),
        (35., -0.45, 17.),
        (-8., -0.45, 5.),
        (-141., 123., 277.),
    ] {
        let span: u16 = if l < 10. {
            12
        } else if l < 50. {
            38
        } else {
            75
        };
        for i in 0..span {
            let u = f32::from(i);
            let phase = u * 7.38 + x * 1.18;
            let dry = 0.5 + 0.5 * (phase * 2.538).cos();
            let p = vec3(
                x + l * (u + 0.42 * phase.sin()) / f32::from(span),
                y + 0.371 * phase.cos(),
                7.,
            );
            if (phase * 0.86).sin() > 0.66 {
                let size = vec3(0.23, 0.14, 0.16) * (0.32 + dry);
                s.batch.sphere(
                    p + Vec3::Z * size.z * 0.29,
                    size,
                    weathered(SLIP, 0.6 + dry),
                );
                continue;
            }
            let color = [
                0.255 + 0.32 * dry,
                0.341 + 0.159 * dry,
                0.138 + 0.103 * dry,
                27.,
            ];
            for j in 0..if phase.sin() < 0.32 { 2_u16 } else { 1 } {
                let angle = phase + 1.62 * f32::from(j);
                let q = Quat::from_rotation_z(angle) * Quat::from_rotation_y(0.22 * angle.sin());
                let base = p + vec3(0.24 * angle.sin(), 0.173 * angle.cos(), 0.);
                let height = 0.349 + 0.16 * (angle * 8.53).sin();
                s.batch.tuft(
                    base + q * Vec3::Z * (height * 0.5),
                    vec3(0.489 + 0.14 * angle.cos(), 0.394, height),
                    q,
                    color,
                );
            }
        }
    }
    for i in -9..=9_i16 {
        let n = f32::from(i);
        let h = 4. + (n * 8.39).sin();
        let p = vec3(n * 16. + 3.6 * n.sin(), 130. + 5.44 * (n * 7.).sin(), 7.);
        pipe(s, p, p + Vec3::Z * h, 0.26, OAK);
        for j in 0..6_u16 {
            let phase = f32::from(j) * 2.399 + n;
            let offset = vec3(
                phase.cos() * 1.4,
                phase.sin() * 1.4,
                h + f32::from(j) * 0.35,
            );
            let size = vec3(3.21, 3.56, 2.78 + 0.34 * h);
            s.batch.crown(
                p + offset,
                size,
                if j % 3 == 0 {
                    MOSS
                } else {
                    [0.566, 0.412, 0.173, 22.]
                },
            );
        }
    }
}
