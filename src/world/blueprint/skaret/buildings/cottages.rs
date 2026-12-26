//! Finished floor is z=0. The street face lies at x=0 on the porch frame.
//! The front wall stops behind each window so its glazed leaves sit in shade.
use super::*;
use crate::world::foliage::Habit;
use crate::world::mesh::asset;

const REVEAL: f32 = 0.226;

/// Follow the lowest part of a sloping lot. Sample at about one metre,
/// then key the entire granite plinth into the bedrock below that contour.
fn plinth(s: &mut Scene, site: Site, length: f32, width: f32) {
    let mut bottom = -0.342_f32;
    for i in -5i16..=5 {
        let u = 0.1 * f32::from(i);
        for side in [-0.5, 0.5] {
            for (x, y) in [(side, u), (u, side)] {
                let p = site.at(vec3(x * length, y * width, 0.));
                bottom = bottom.min(ground(p.x, p.y) - p.z - 0.48);
            }
        }
    }
    site.box_at(
        s,
        Vec3::Z * (0.5 * bottom),
        vec3(length, width, -bottom),
        GRANITE,
    );
}

struct House {
    size: Vec3,
    paint: Paint,
    serial: u16,
    front: Site,
}

impl House {
    fn tall(&self) -> bool {
        self.size.z > 5.
    }

    fn villa(&self) -> bool {
        matches!(self.serial, 1 | 3 | 7 | 9 | 24)
    }

    fn crest(&self) -> bool {
        matches!(self.serial, 1 | 2 | 4 | 5 | 8 | 12 | 17 | 22)
    }

    fn accent(&self) -> Paint {
        match self.serial % 4 {
            0 => OXIDE,
            1 => PINE,
            2 => BLUE,
            _ => SAGE,
        }
    }

    fn street_wall(&self, s: &mut Scene) {
        let w = self.size.y;
        let h = self.size.z;
        let facade = self.front;
        let offset = w * if self.villa() { 0.307 } else { 0.291 };
        let width = if self.tall() { 1.164 } else { 1.114 };
        let left = offset - width * 0.5;
        let right = offset + width * 0.5;
        let bottom = 0.814;
        let head = 2.371;
        let fill = |s: &mut Scene, y: f32, span: f32, low: f32, high: f32| {
            facade.box_at(
                s,
                vec3(REVEAL * 0.5, y, (low + high) * 0.5),
                vec3(REVEAL, span, high - low),
                self.paint,
            );
        };
        fill(s, 0., left * 2., 0., h);
        let outward = facade.yaw * -Vec3::X;
        for sign in [-1., 1.] {
            let outer = w * 0.5 - right;
            fill(s, sign * (right + outer * 0.5), outer, 0., h);
            let y = sign * offset;
            fill(s, y, width, 0., bottom);
            let lower = facade.at(vec3(0., y, (bottom + head) * 0.5));
            asset::sash(s, lower, outward, width, head - bottom);
            if self.tall() {
                let top = h - 0.557;
                let sill = top - 1.294;
                fill(s, y, width, head, sill);
                fill(s, y, width, top, h);
                asset::sash(
                    s,
                    facade.at(vec3(0., y, (top + sill) * 0.5)),
                    outward,
                    width,
                    top - sill,
                );
            } else {
                fill(s, y, width, head, h);
            }

            // Narrow cover battens and corner liners terminate behind the
            // projecting sill and head cap. The gaps remain open to shadows.
            let lane = (w * 0.5 - 0.124) / 18.;
            for i in 1..=18u16 {
                let at = sign * lane * f32::from(i);
                let near_light = (at - y).abs() < 0.751;
                let min = if at.abs() < 0.966 { 2.47 } else { 0.129 };
                let low = if near_light && self.tall() {
                    h - 0.312
                } else if near_light {
                    head + 0.281
                } else {
                    min
                };
                if h > low {
                    facade.trim(
                        s,
                        vec3(-0.022, at, (h + low) * 0.5),
                        vec3(0.048, 0.043, h - low),
                        tint(self.paint, 1.027),
                    );
                }
                if near_light {
                    facade.trim(
                        s,
                        vec3(-0.022, at, 0.376),
                        vec3(0.048, 0.045, 0.507),
                        self.paint,
                    );
                }
            }
        }
        facade.trim(
            s,
            vec3(-0.044, 0., 0.063),
            vec3(0.147, w + 0.143, 0.131),
            SNOW,
        );
        if self.tall() {
            for (height, depth, thick) in [(2.989, 0.149, 0.167), (3.076, 0.189, 0.039)] {
                facade.trim(
                    s,
                    vec3(-0.04, 0., height),
                    vec3(depth, w + 0.132, thick),
                    SNOW,
                );
            }
        }
    }

    /// Stringers fall from the landing to the ground under the outer tread.
    fn stair(front: Site, s: &mut Scene, run: f32, width: f32) {
        let at = front.at(vec3(-run, 0., 0.));
        let fall = (at.z - ground(at.x, at.y)).max(0.1);
        let mut steps = 1u16;
        while steps < 18 && f32::from(steps) * 0.208 < fall {
            steps += 1;
        }
        let h = fall / f32::from(steps);
        let d = run / f32::from(steps);
        for i in 0..steps {
            let n = f32::from(i) + 0.5;
            front.box_at(
                s,
                vec3(-n * d, 0., -n * h),
                vec3(d + 0.024, width, h + 0.009),
                WOOD,
            );
            front.trim(
                s,
                vec3(-n * d - 0.026, 0., -(n - 0.44) * h),
                vec3(d, width + 0.031, 0.032),
                DECK,
            );
        }
        for sign in [-1., 1.] {
            let y = sign * (width * 0.5 - 0.071);
            let rail = |u: f32| vec3(-u * run, y, -u * fall);
            s.batch.oriented(
                front.at(rail(0.5) - 0.098 * Vec3::Z),
                vec3(run.hypot(fall), 0.127, 0.217),
                front.yaw * Quat::from_rotation_y(-fall.atan2(run)),
                TAR,
            );
            for n in 0..=4u16 {
                let p = rail(0.039 + 0.227 * f32::from(n));
                front.box_at(s, p + Vec3::Z * 0.49, vec3(0.095, 0.095, 1.062), SNOW);
                front.trim(s, p + Vec3::Z * 1.055, vec3(0.137, 0.137, 0.049), PINE);
            }
            front.pile(s, rail(0.) + Vec3::Z, rail(1.) + Vec3::Z, 0.067, PINE);
            front.rod(
                s,
                rail(0.) + 0.54 * Vec3::Z,
                rail(1.) + 0.54 * Vec3::Z,
                0.042,
                SNOW,
            );
        }
    }

    fn entry(&self, s: &mut Scene) {
        let front = self.front;
        if self.villa() {
            let scale = (self.size.y / 9.18).min(1.0);
            let base = front.at(vec3(-0.016, 0., -0.44 * scale));
            asset::veranda(s, base, front.yaw * Quat::from_rotation_z(FRAC_PI_2), scale);
            let sill = front.shifted(vec3(-4.201 * scale, 0., -0.434 * scale), 0.);
            let foot = sill.origin;
            let gap = foot.z - ground(foot.x, foot.y);
            // The keeper's cottage sits high above a wave-scoured shelf.
            // Let the already modelled three steps continue down to it.
            if gap > 0.23 {
                for (offset, width, run) in [(1.568, 8.514, 3.126), (3.667, 2.489, 1.121)] {
                    plinth(
                        s,
                        front.shifted(vec3(-offset, 0., -0.44) * scale, 0.),
                        run * scale,
                        width * scale,
                    );
                }
                Self::stair(sill, s, (gap * 1.383).clamp(0.86, 3.751), 2.436 * scale);
            }
            return;
        }
        let accent = self.accent();
        entrance(s, front, accent);
        for z in [0.341, 0.803] {
            for y in [-0.214, 0.214] {
                front.trim(
                    s,
                    vec3(-0.109, y, z),
                    vec3(0.043, 0.372, 0.378),
                    tint(accent, 1.134),
                );
            }
        }
        // Three glazed upper lights, a brass escutcheon and the lintel drip.
        for y in [-0.137, 0.137] {
            front.trim(s, vec3(-0.126, y, 1.619), vec3(0.025, 0.041, 0.557), SNOW);
        }
        front.trim(s, vec3(-0.136, 0., 2.22), vec3(0.269, 1.412, 0.067), ZINC);
        let uphill = (12..=18).contains(&self.serial);
        if !uphill && self.serial % 3 != 1 {
            let sill = porch(s, front);
            self.braces(s);
            for side in [-1., 1.] {
                let p = vec3(-1.746, side * 1.591, -0.241);
                let at = front.at(p);
                let drop = (at.z - ground(at.x, at.y) + 0.14).max(0.06);
                front.box_at(
                    s,
                    p - 0.5 * drop * Vec3::Z,
                    vec3(0.214, 0.215, drop),
                    GRANITE,
                );
            }
            Self::stair(sill, s, if self.serial >= 21 { 2.567 } else { 0.931 }, 1.62);
        } else {
            if uphill || self.serial >= 21 {
                Self::stair(front, s, if uphill { 3.218 } else { 1.982 }, 1.893);
            } else {
                for i in 0..=2u16 {
                    let n = f32::from(i);
                    front.box_at(
                        s,
                        vec3(-0.299 - n * 0.381, 0., -0.115 - n * 0.147),
                        vec3(0.608, 1.803 + 0.151 * n, 0.229),
                        GRANITE,
                    );
                }
            }
            // Small swept canopy under the attic, supported on both cheeks.
            s.obb(
                front.at(vec3(-0.481, 0., 2.661)),
                vec3(1.123, 1.979, 0.102),
                front.yaw * Quat::from_rotation_y(-0.227),
                SLATE,
            );
            for sign in [-1., 1.] {
                let y = sign * 0.786;
                let anchor = vec3(-0.039, y, 1.966);
                front.rod(s, anchor, vec3(-0.876, y, 2.52), 0.076, SNOW);
                front.trim(s, vec3(-0.463, y, 2.506), vec3(0.972, 0.131, 0.124), SNOW);
            }
        }
    }

    fn braces(&self, s: &mut Scene) {
        for sign in [-1., 1.] {
            let at = self.front.shifted(vec3(-1.75, sign * 1.603, 0.), 0.);
            for (h, d, w) in [
                (0.287, 0.574, 0.208),
                (0.589, 0.065, 0.241),
                (1.975, 0.081, 0.198),
                (2.391, 0.211, 0.235),
            ] {
                at.trim(s, Vec3::Z * h, vec3(w, w, d), SNOW);
            }
            for i in 0..4u16 {
                let a = f32::from(i) * FRAC_PI_2 * 0.25;
                let arc = |v: f32| {
                    vec3(
                        0.,
                        -sign * (0.597 - 0.574 * v.cos()),
                        1.852 + 0.575 * v.sin(),
                    )
                };
                at.rod(s, arc(a), arc(a + FRAC_PI_2 * 0.25), 0.055, SNOW);
            }
        }
        self.front
            .trim(s, vec3(-1.75, 0., 2.484), vec3(0.163, 3.519, 0.154), SNOW);
    }

    fn gable(&self, s: &mut Scene, rise: f32, tiles: Paint) {
        let foot = self.front.shifted(Vec3::Z * self.size.z, 0.);
        let normal = foot.yaw * -Vec3::X;
        if self.crest() {
            let scale = vec3(self.size.y / 9., 0.753, rise / 2.741);
            let facing = foot.yaw * Quat::from_rotation_z(FRAC_PI_2);
            // Move the lining forward just enough to accommodate the reveal
            // in front of the solid triangular core. The carved eaves overhang.
            let base = foot.at(-0.209 * Vec3::X);
            foot.trim(
                s,
                vec3(-0.129, 0., 0.018),
                vec3(0.269, self.size.y + 0.091, 0.139),
                SNOW,
            );
            let pitch = rise.atan2(self.size.y * 0.5);
            let half = self.size.y * 0.5 + 0.29;
            for side in [-1., 1.] {
                s.batch.oriented(
                    foot.at(vec3(
                        -0.481,
                        side * half * 0.5,
                        rise - half * 0.5 * pitch.tan(),
                    )),
                    vec3(0.398, half / pitch.cos(), 0.158),
                    foot.yaw * Quat::from_rotation_x(-side * pitch),
                    tiles,
                );
            }
            let centre = base + facing * (vec3(0., 0.33075, 1.42) * scale);
            let size = Vec3::from_array(asset::VERGE.pack.size) * scale;
            asset::variant(s, asset::VERGE_ID, centre, size, facing, Some(self.paint));
            asset::sash(
                s,
                base + Vec3::Z * 0.88 * scale.z,
                normal,
                0.88 * scale.x,
                1.13 * scale.z,
            );
        } else {
            let light = foot.shifted(vec3(0., 0., rise * 0.341), 0.);
            sash(s, light, 1.113, 1.121);
            if self.serial.is_multiple_of(3) {
                for sign in [-1., 1.] {
                    light.trim(
                        s,
                        vec3(-0.081, sign * 0.846, 0.),
                        vec3(0.124, 0.412, 1.179),
                        self.accent(),
                    );
                    for z in [-0.443, 0.443] {
                        light.trim(
                            s,
                            vec3(-0.151, sign * 0.846, z),
                            vec3(0.033, 0.331, 0.064),
                            IRON,
                        );
                    }
                }
            }
        }
    }

    // A transverse roof over a projecting dormer breaks the unbroken slope.
    fn dormer(&self, s: &mut Scene, site: Site, rise: f32, tiles: Paint) {
        let side = if self.serial.is_multiple_of(2) {
            -1.
        } else {
            1.
        };
        let face = vec3(
            self.size.x * 0.154,
            side * (self.size.y * 0.5 - 0.117),
            self.size.z + 0.036,
        );
        let dormer = site.shifted(face, -side * FRAC_PI_2);
        let height = (rise * 0.479).clamp(1.083, 1.493);
        let depth = height * self.size.y / (2. * rise);
        let skin = tint(self.paint, 0.919);
        dormer.box_at(
            s,
            vec3(depth * 0.5, 0., height * 0.5),
            vec3(depth, 2.371, height),
            skin,
        );
        let top = dormer.shifted(vec3(depth * 0.5, 0., height), 0.);
        roof(s, top, vec3(depth, 2.371, 0.679), skin, tiles);
        let glazing = dormer.shifted(vec3(0., 0., height * 0.539), 0.);
        sash(s, glazing, 1.466, height * 0.733);
        for side in [-1., 1.] {
            dormer.trim(
                s,
                vec3(-0.041, side * 1.132, height * 0.5),
                vec3(0.127, 0.143, height),
                SNOW,
            );
        }
    }

    fn chimney(&self, s: &mut Scene, top: Site, rise: f32) {
        let sign = if self.serial.is_multiple_of(2) {
            1.
        } else {
            -1.
        };
        let chimney = top.shifted(
            vec3(0.269 * self.size.x, sign * 0.114 * self.size.y, rise),
            0.,
        );
        let brick = [0.393, 0.21, 0.149, 18.];
        chimney.box_at(s, Vec3::ZERO, vec3(0.721, 0.669, 2.446), brick);
        for (z, w, h, paint) in [
            (0.878, 0.812, 0.126, brick),
            (1.053, 0.853, 0.213, brick),
            (1.211, 0.933, 0.114, SLATE),
        ] {
            chimney.trim(s, Vec3::Z * z, vec3(w, w - 0.038, h), paint);
        }
        for y in [-0.176, 0.176] {
            let lip = vec3(0., y, 1.429);
            chimney.rod(s, lip - Vec3::Z * 0.188, lip, 0.261, CLAY);
            chimney.rod(s, lip, lip + Vec3::Z * 0.074, 0.289, CLAY);
            chimney.rod(
                s,
                lip + Vec3::Z * 0.072,
                lip + Vec3::Z * 0.079,
                0.217,
                CABLE,
            );
        }
        if self.serial.is_multiple_of(4) {
            let foot = vec3(-0.409, 0., 0.3);
            chimney.rod(s, foot, foot + 3.1 * Vec3::Z, 0.044, IRON);
            chimney.rod(
                s,
                foot + vec3(-0.5, 0., 3.),
                foot + vec3(0.5, 0., 3.),
                0.029,
                ZINC,
            );
            for x in [-0.38, 0., 0.38] {
                chimney.rod(
                    s,
                    foot + vec3(x, -0.48, 3.),
                    foot + vec3(x, 0.48, 3.),
                    0.025,
                    ZINC,
                );
            }
        }
    }
}

pub(super) fn build(s: &mut Scene, site: Site, size: Vec3, paint: Paint, serial: u16) {
    let front = site.shifted(-Vec3::X * size.x * 0.5, 0.);
    let house = House {
        size,
        paint,
        serial,
        front,
    };
    let wall = size.z;
    let rise = size.y * (0.283 + 0.043 * f32::from(serial % 3));
    let tiles = match serial % 7 {
        0 => SLATE,
        1..=3 => ROOF,
        _ => CLAY,
    };
    plinth(s, site, size.x + 0.096, size.y + 0.118);
    site.box_at(
        s,
        vec3(REVEAL * 0.5, 0., wall * 0.5),
        size - Vec3::X * REVEAL,
        paint,
    );
    fascia(s, site, size);
    let top = site.shifted(Vec3::Z * wall, 0.);
    roof(s, top, vec3(size.x, size.y, rise), paint, tiles);
    house.street_wall(s);
    house.entry(s);
    house.gable(s, rise, tiles);
    house.chimney(s, top, rise);
    if matches!(serial, 1 | 3 | 5 | 6 | 8 | 9 | 13 | 14 | 17 | 21 | 24 | 29) {
        house.dormer(s, site, rise, tiles);
    }
    let back = site.shifted(Vec3::X * size.x * 0.5, PI);
    if serial <= 10 && site.origin.y > 10. {
        lane_door(s, back, &house);
    }
    sash(s, back.shifted(Vec3::Z * (wall + 0.56), 0.), 1.13, 1.244);
    for sign in [-1., 1.] {
        sash(
            s,
            back.shifted(vec3(0., sign * size.y * 0.29, 1.566), 0.),
            1.24,
            1.496,
        );
        let side = site.shifted(Vec3::Y * (size.y * 0.5 * sign), -sign * FRAC_PI_2);
        for y in [-0.335, 0., 0.335] {
            sash(
                s,
                side.shifted(vec3(0., y * size.x, 1.566), 0.),
                1.248,
                1.496,
            );
            if house.tall() {
                sash(
                    s,
                    side.shifted(vec3(0., y * size.x, 4.259), 0.),
                    1.249,
                    1.199,
                );
            }
        }
    }
}

// Kitchen doors open onto the back lane. Patch the worn thresholds into
// the paving rather than leaving a strip of exposed bedrock around them.
fn lane_door(s: &mut Scene, back: Site, house: &House) {
    let n = house.serial;
    let color = house.accent();
    entrance(s, back, color);
    metalwork::hood(s, back.shifted(Vec3::Z * 2.589, 0.), 1.856, None);
    for side in [-1., 1.] {
        for z in [0.382, 0.852] {
            back.trim(
                s,
                vec3(-0.109, side * 0.202, z),
                vec3(0.054, 0.352, 0.374),
                tint(color, 1.116),
            );
        }
    }
    for y in [-0.186, 0., 0.186] {
        back.trim(s, vec3(-0.146, y, 1.62), vec3(0.034, 0.034, 0.563), LIME);
    }
    for (x, z, run, w) in [(-0.347, 0., 0.733, 1.62), (-0.909, -0.165, 0.419, 1.846)] {
        let depth = 0.514 + z;
        back.box_at(
            s,
            vec3(x, 0., z - 0.5 * depth),
            vec3(run, w, depth),
            GRANITE,
        );
        back.trim(
            s,
            vec3(x - 0.041, 0., z + 0.009),
            vec3(run + 0.043, w + 0.042, 0.052),
            tint(GRANITE, 1.24),
        );
    }
    let apron = [0.581, 0.554, 0.507, 28.];
    back.box_at(
        s,
        vec3(-1.116, 0., -0.432),
        vec3(2.329, 2.214, 0.167),
        apron,
    );
    for sign in [-1., 1.] {
        let sill = back.shifted(vec3(0., sign * house.size.y * 0.29, 0.), 0.);
        if matches!(n, 2 | 5 | 6 | 8) {
            metalwork::hood(
                s,
                sill.shifted(Vec3::Z * 2.58, 0.),
                1.753,
                Some(if n == 5 || n == 6 { PINE } else { RED }),
            );
        }
        let container = sill.shifted(vec3(-0.313, 0., 0.585), 0.);
        if n % 3 == 1 && sign < 0. {
            continue;
        }
        container.box_at(s, Vec3::ZERO, vec3(0.322, 1.306, 0.186), color);
        container.trim(
            s,
            Vec3::Z * 0.088,
            vec3(0.362, 1.343, 0.057),
            tint(color, 1.263),
        );
        container.trim(s, Vec3::Z * 0.121, vec3(0.288, 1.249, 0.031), TAR);
        for y in [-0.444, 0.444] {
            container.rod(
                s,
                vec3(-0.154, y, -0.089),
                vec3(0.316, y, -0.266),
                0.046,
                IRON,
            );
        }
        let flower = match n % 3 {
            0 => [0.926, 0.379, 0.441, 22.],
            1 => [0.864, 0.847, 0.684, 22.],
            _ => [0.606, 0.642, 0.879, 22.],
        };
        for j in -3i16..=3 {
            let f = f32::from(j);
            let phase = sign * f * 2.15 + f32::from(n);
            let stem = vec3(0.053 * phase.sin(), f * 0.184, 0.184 + 0.041 * phase.cos());
            s.batch.foliage(
                Habit::Shrub,
                container.at(stem),
                vec3(0.317, 0.243, 0.196),
                [0.243, 0.412, 0.181, 22.],
            );
            if j % 2 == 0 {
                s.batch.foliage(
                    Habit::Blossom,
                    container.at(stem + vec3(-0.069, 0., 0.116)),
                    Vec3::splat(0.141),
                    flower,
                );
            }
        }
    }
    if house.tall() {
        for y in [-0.244, 0., 0.244] {
            sash(
                s,
                back.shifted(vec3(0., y * house.size.y, 4.259), 0.),
                1.24,
                1.229,
            );
        }
        back.trim(
            s,
            vec3(-0.051, 0., 2.941),
            vec3(0.121, house.size.y, 0.101),
            LIME,
        );
    }
}
