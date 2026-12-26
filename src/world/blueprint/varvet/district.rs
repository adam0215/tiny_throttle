//! Shared steam and electrical services tie the old brick workshops into
//! the active quay. The north side follows the original mill boundaries.
mod cargo;
mod utility;
use super::*;
use crate::world::foliage::Habit;
use crate::world::mesh::asset;

// The rail shop follows the original track, the foundry follows the newer
// chimney line. Service pipes and the flight harness use these same axes.
#[derive(Clone, Copy)]
pub(super) struct Shop {
    center: Vec3,
    yaw: f32,
}

impl Shop {
    fn build(self, s: &mut Scene, bays: u16, paint: Paint, foundry: bool) {
        s.group(Vec3::ZERO, self.center, self.yaw, |s| {
            works(s, bays, paint, foundry);
        });
    }

    fn south_wall(self, x: f32) -> f32 {
        self.center.y + ((x - self.center.x) * self.yaw.sin() - 12.5) / self.yaw.cos()
    }

    #[cfg(test)]
    pub(super) fn lane(self, length: f32) -> ([f32; 3], [f32; 3]) {
        let v = Quat::from_rotation_z(self.yaw) * Vec3::X * length;
        let mid = self.center + Vec3::Z * 9.84;
        ((mid - v).into(), (mid + v).into())
    }
}

pub(super) const RAIL: Shop = Shop {
    center: vec3(-125., 81.68, 0.),
    yaw: 0.146,
};
pub(super) const FOUNDRY: Shop = Shop {
    center: vec3(74., 89.31, 0.),
    yaw: -0.216,
};

pub(super) fn build(s: &mut Scene) {
    RAIL.build(s, 6, BRICK, false);
    works_link(s);
    FOUNDRY.build(s, 5, [0.488, 0.273, 0.203, 18.], true);
    offices(s);
    footbridge(s);
    utility::build(s);
    cargo::build(s);
    verge(s);
}

fn works_link(s: &mut Scene) {
    // The later machine shop attaches directly to the enclosed footbridge.
    s.group(Vec3::ZERO, vec3(-33., 89., 0.), 0., |s| {
        works(s, 4, LIGHT_BRICK, false)
    });
}

fn works(s: &mut Scene, n: u16, paint: Paint, foundry: bool) {
    let (x, y) = (0., 0.);
    let width = f32::from(n) * 9.;
    let west = x - width * 0.5;
    if foundry {
        foundry_roof(s, width);
    }
    let pitch = 0.5_f32.atan();
    let w = 9. * 1.25_f32.sqrt();
    for bay in 0..n {
        let xx = west + f32::from(bay) * 9. + 4.5;
        let patina = 0.907 + 0.145 * (xx * 2.834).sin();
        if !foundry {
            let roof = vec3(xx, y, 19.41);
            let q = Quat::from_rotation_y(pitch);
            s.obb(roof, vec3(w + 0.12, 26., 0.21), q, weathered(ROOF, patina));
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
            let gutter = vec3(xx - 4.5, y, 17.22);
            if bay % 3 == 1 {
                for sign in [-1., 1.] {
                    let frame = gutter + Vec3::Y * sign * 11.94;
                    girder(s, frame, frame + Vec3::Z * 4.44, 0.154, IRON);
                    for i in 1..=4_u16 {
                        let p =
                            frame - Vec3::Y * sign * (f32::from(i) - 0.5) * 1.07 + Vec3::Z * 2.15;
                        s.trim(
                            p.into(),
                            [0.144, 1.065, 4.29],
                            if i == 2 {
                                ZINC
                            } else {
                                weathered(SEA_GREEN, 0.9 + 0.095 * f32::from(i))
                            },
                        );
                    }
                }
            }
            pipe(
                s,
                gutter - Vec3::Y * 12.98,
                gutter + Vec3::Y * 12.98,
                0.286,
                IRON,
            );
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
            if (bay + u16::from(sign > 0.)) % 3 == 1 {
                let board = vec3(xx - 1.29, wall + sign * 0.17, 14.48);
                s.batch
                    .block(board, vec3(1.235, 0.077, 2.035), weathered(OAK, patina));
                for z in [-0.76, 0.77] {
                    s.batch.block(
                        board + vec3(0., sign * 0.06, z),
                        vec3(1.34, 0.072, 0.112),
                        OAK,
                    );
                }
            }
            if !foundry {
                // Infill follows the sawtooth instead of blocking the roof exit.
                for j in 0..9_u16 {
                    let height = (8.5 - f32::from(j)) * 0.5;
                    s.solid(
                        [xx - 4. + f32::from(j), wall, 17.14 + height * 0.5],
                        [1., 0.29, height],
                        weathered(SEA_GREEN, patina),
                    );
                }
                let top = footing + Vec3::Z * 14.64;
                girder(s, top, vec3(xx + 4.5, wall, 17.14), 0.176, TEAL);
                let down = footing + vec3(0., 0.193 * sign, 10.47);
                let low = footing + vec3(0.52, 0.44 * sign, 10.19);
                wire(s, down, low, 0.198, ZINC);
            }
            let rail = footing + vec3(0.52, 0.44 * sign, 0.);
            wire(s, rail, rail + Vec3::Z * 10.19, 0.169, ZINC);
            for h in [0.6, 3.8, 7.26, 9.78] {
                column(s, rail + Vec3::Z * h, 0.108, 0.124, IRON);
            }
            if sign < 0. {
                let mount = rail + vec3(0., -0.153, 8.978);
                let next = mount + Vec3::X * 9.;
                catenary(s, mount, next, 0.22 + 0.71 * patina, 0.042, RUBBER);
                let lamp = mount + vec3(0.144, -0.515, -0.124);
                wire(s, mount, lamp, 0.062, IRON);
                column(s, lamp, 0.307, 0.134, TEAL);
                column(s, lamp - Vec3::Z * 0.076, 0.218, 0.072, WARM);
            }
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
            let p = vec3(x0, y0, 7.);
            let angle = ((x0 + side * 7.61) * 3.1).cos() * 0.13;
            match (j + n + 3 * u16::from(side > 0.)) % 7 {
                0 | 4 => {
                    let rot = Quat::from_rotation_z(angle);
                    asset::on_base(s, asset::PLATES_ID, p, Vec3::splat(0.884), rot);
                }
                1 => {}
                2 | 5 => {
                    for dx in [-2.14, 0.11, 2.31] {
                        s.solid([x0 + dx, y0, 7.274], [0.267, 2.96, 0.548], OAK);
                    }
                    for k in -2..=2_i16 {
                        let p = vec3(x0, y0 + 0.55 * f32::from(k), 7.813);
                        let len = 3.447 + (f32::from(k) * 2.87 + x0).cos() * 0.355;
                        pipe(s, p - Vec3::X * len, p + Vec3::X * len, 0.53, RUST);
                        for d in [-1., 1.] {
                            let end = p + Vec3::X * d * len;
                            wire(s, end, end + Vec3::X * d * 0.013, 0.451, RUBBER);
                        }
                    }
                }
                _ => {
                    let scale = Vec3::splat(0.93);
                    asset::on_base(
                        s,
                        asset::REEL_ID,
                        p,
                        scale,
                        Quat::from_rotation_z(angle + 0.29),
                    );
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

fn foundry_roof(s: &mut Scene, width: f32) {
    let height = 5.2;
    let angle = (height / 12.5_f32).atan();
    for sign in [-1., 1.] {
        let roof = vec3(0., sign * 6.25, 17.14 + height * 0.5);
        let q = Quat::from_rotation_x(-sign * angle);
        let run = 13.012 / angle.cos();
        s.obb(
            roof,
            vec3(width + 1.79, run, 0.251),
            q,
            [0.468, 0.291, 0.19, 19.],
        );
        for i in -18..=18_i16 {
            let at = roof + vec3(f32::from(i) * 1.272, 0., 0.172);
            s.batch.oriented(at, vec3(0.059, run, 0.111), q, IRON);
        }
        let end = Vec3::X * sign * width * 0.5;
        s.batch.gable(
            end + Vec3::Z * 19.74,
            vec3(0.462, 25., height),
            Quat::IDENTITY,
            BRICK,
        );
        for j in 0..10_u16 {
            let t = (f32::from(j) + 0.5) * 0.1;
            s.collider(
                end + Vec3::Z * (17.14 + t * height),
                vec3(0.462, 25. * (1. - t), 0.52),
            );
        }
    }
    for (x, rise, extent) in [(-14.18, 3.12, 12.58), (2.43, 2.36, 9.57)] {
        let z = 22.26 + rise;
        s.solid(
            [x, 0., z - rise * 0.5 - 0.45],
            [extent, 4.33, rise + 0.9],
            TEAL,
        );
        s.solid([x, 0., z], [extent + 1.29, 5.34, 0.247], IRON);
        for sign in [-1., 1.] {
            for i in 1..7_u16 {
                let p = vec3(x, sign * 2.321, z - 0.286 * f32::from(i));
                s.batch.oriented(
                    p,
                    vec3(extent - 0.54, 0.411, 0.082),
                    Quat::from_rotation_x(-sign * 0.558),
                    ZINC,
                );
            }
        }
    }
    for (x, h) in [(12.45, 8.1), (16.71, 7.11), (19.16, 7.12)] {
        let foot = vec3(x, -3.69, 20.33);
        let top = foot + Vec3::Z * h;
        pipe(s, foot, top, 0.889, IRON);
        for dz in [0., 1.22, h - 0.71] {
            column(s, top - Vec3::Z * dz, 0.526, 0.189, ZINC);
        }
        column(s, top + Vec3::Z * 0.105, 0.381, 0.042, RUBBER);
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
    // Tidal exposure and the old truck crossings break this line into
    // pockets. Keep bare gaps at the access roads behind the workshops.
    for (x, y, width, depth, n, seed) in [
        (-155., 128., 42., 16., 9u16, 8.122),
        (-102., 134., 24., 16., 5, 7.931),
        (-41., 131., 53., 21., 10, 0.294),
        (16., 133., 17., 12., 4, 5.673),
        (54., 134., 31., 16., 7, 2.447),
        (132., 129., 53., 22., 11, 9.801),
    ] {
        let center = vec3(x, y, 7.);
        for i in 0..n {
            let t = f32::from(i) + seed;
            let turn = t * 2.399963;
            let spread = 0.473 * ((f32::from(i) + 0.311) / f32::from(n)).sqrt();
            let at = center + vec3(width * turn.cos() * spread, depth * turn.sin() * spread, 0.);
            let height = 4.12 + 1.243 * (t * 2.645).sin() + 0.838 * (t * 4.183).cos();
            windbreak(s, at, height, turn);
        }
    }
}

fn windbreak(s: &mut Scene, at: Vec3, h: f32, angle: f32) {
    let light = (angle * 2.31).cos();
    let ground = vec3(h * 2.44, h * 1.613, 0.413);
    let earth = weathered([0.316, 0.311, 0.229, 25.], 0.87 + 0.138 * light);
    s.batch.sphere(at - Vec3::Z * 0.153, ground, earth);
    for j in 0..6_u16 {
        let a = angle + f32::from(j) * 2.399;
        let p = at + vec3(h * a.cos() * 0.694, h * a.sin() * 0.415, 0.);
        let height = 0.397 + 0.161 * (a * 2.457).sin();
        s.batch.tuft(
            p + Vec3::Z * height * 0.5,
            vec3(1.069, 0.83, height),
            Quat::from_rotation_z(a),
            weathered([0.341, 0.402, 0.189, 27.], 1. + 0.277 * light),
        );
        if j == 0 {
            let size = vec3(1.871, 1.497, 1.164) * h * 0.331;
            s.batch.foliage(
                Habit::Shrub,
                p + Vec3::Z * size.z * 0.483,
                size,
                weathered(MOSS, 1.04 + 0.221 * light),
            );
        }
    }
    let top = at + vec3(-0.219 * h, 0.313 * light, h);
    let evergreen = angle.sin() > 0.445;
    let bark = if evergreen {
        OAK
    } else {
        [0.693, 0.651, 0.559, 17.]
    };
    pipe(s, at, top, 0.063 * h, bark);
    if evergreen {
        let up = top + Vec3::Z * (h * 0.811);
        pipe(s, top, up, 0.037 * h, OAK);
        for j in 0..4_u16 {
            let t = f32::from(j);
            let tint = weathered([0.208, 0.302, 0.183, 22.], 0.94 + 0.076 * t + 0.098 * light);
            let width = (1.089 - 0.127 * t) * h;
            s.batch.conifer(
                top + Vec3::Z * (h * (t * 0.291 - 0.069)),
                vec3(width, width * 0.838, h * 0.892),
                tint,
            );
        }
    } else {
        for j in 0..6_u16 {
            let phase = f32::from(j) * 2.399 + angle;
            let branch = top
                + vec3(
                    phase.cos() * 0.373,
                    phase.sin() * 0.426,
                    f32::from(j) * 0.111,
                ) * h;
            wire(s, at.lerp(top, 0.559), branch, 0.023 * h, bark);
            let size = vec3(0.881, 0.791, 0.841 + 0.132 * light) * h;
            let tint = if j % 3 == 0 || light < 0.238 {
                MOSS
            } else {
                [0.566, 0.412, 0.173, 22.]
            };
            s.batch.foliage(
                Habit::Birch,
                branch,
                size,
                weathered(tint, 1.01 + phase.cos() * 0.176),
            );
        }
    }
}
