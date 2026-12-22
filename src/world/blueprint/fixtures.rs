//! Factory assemblies. Positions refer to the centre, except for a pillar's foot.
//! Lighting and drainage installed flush with the ground add no solid proxies.
use super::{ALUMINIUM, CONCRETE, GLASS, LIGHT, RUBBER, SIGNAL, STEEL, Scene, WHITE, ZINC};
use glam::{Quat, Vec3, vec3};
use std::f32::consts::FRAC_PI_2;

pub(super) const OPAL: [f32; 4] = [0.87, 0.94, 1., 16.];
const RETRO: [f32; 4] = [0.93, 0.96, 1., 9.];

impl Scene {
    pub(super) fn column(&mut self, foot: Vec3, width: f32, h: f32) {
        self.batch.block(
            foot + Vec3::Z * (h * 0.5),
            vec3(width - 0.045, width - 0.045, h),
            CONCRETE,
        );
        for (z, thickness, color) in [
            (0.117, 0.234, STEEL),
            (0.96, 0.23, SIGNAL),
            (1.13, 0.055, RETRO),
            (h - 0.095, 0.19, ZINC),
        ] {
            self.batch
                .block(foot + Vec3::Z * z, vec3(width, width, thickness), color);
        }
        for sign in [-1., 1.] {
            for y in [-0.12, 0.12] {
                self.bolt(foot + vec3(sign * width * 0.5, y, 0.114), sign * Vec3::X);
            }
        }
    }

    pub(super) fn vent(&mut self, center: Vec3) {
        self.batch
            .block(center + 0.017 * Vec3::Y, vec3(0.82, 0.016, 0.43), RUBBER);
        for side in [-1., 1.] {
            self.batch.block(
                center + side * 0.392 * Vec3::X,
                vec3(0.036, 0.05, 0.43),
                ALUMINIUM,
            );
            self.batch.block(
                center + side * 0.195 * Vec3::Z,
                vec3(0.748, 0.05, 0.04),
                ALUMINIUM,
            );
        }
        for i in -3_i16..=3 {
            self.batch.oriented(
                center + vec3(0., -0.005, 0.05 * f32::from(i)),
                vec3(0.754, 0.049, 0.014),
                Quat::from_rotation_x(0.55),
                STEEL,
            );
        }
    }

    pub(super) fn spotlight(&mut self, center: Vec3, tilt: f32) {
        let axis = Quat::from_rotation_y(tilt);
        for (z, d, h, p) in [
            (0.078, 0.14, 0.084, ZINC),
            (0., 0.19, 0.102, STEEL),
            (-0.069, 0.21, 0.047, WHITE),
            (-0.097, 0.198, 0.015, RUBBER),
            (-0.108, 0.173, 0.011, GLASS),
            (-0.114, 0.151, 0.007, OPAL),
            (-0.118, 0.124, 0.004, LIGHT),
        ] {
            self.batch
                .cylinder(center + axis * Vec3::Z * z, vec3(d, d, h), axis, p);
        }
        for sign in [-1., 1.] {
            self.batch.block(
                center + vec3(0., sign * 0.095, 0.042),
                vec3(0.062, 0.015, 0.145),
                STEEL,
            );
            self.bolt(center + vec3(0., sign * 0.103, 0.), sign * Vec3::Y);
        }
    }

    pub(super) fn grate(&mut self, c: Vec3, depth: f32) {
        let scale = vec3(1., 1., depth / 0.045);
        let mut piece = |p: Vec3, size: Vec3, paint| {
            self.batch.block(c + p * scale, size * scale, paint);
        };
        piece(-Vec3::Z * 0.018, vec3(2.4, 1.2, 0.009), RUBBER);
        for side in [-1., 1.] {
            piece(Vec3::X * (side * 1.168), vec3(0.064, 1.2, 0.045), ALUMINIUM);
            piece(
                Vec3::Y * (side * 0.568),
                vec3(2.272, 0.064, 0.045),
                ALUMINIUM,
            );
        }
        for i in -10_i16..=10 {
            piece(
                vec3(f32::from(i) * 0.108, 0., 0.005),
                vec3(0.026, 1.073, 0.034),
                ZINC,
            );
        }
        for i in -4_i16..=4 {
            piece(
                vec3(0., f32::from(i) * 0.118, 0.),
                vec3(2.275, 0.018, 0.026),
                STEEL,
            );
        }
    }

    pub(super) fn drain(&mut self, c: Vec3) {
        self.batch
            .block(c - Vec3::Z * 0.0015, vec3(1.23, 0.22, 0.002), ZINC);
        self.batch
            .block(c - Vec3::Z * 0.0005, vec3(1.18, 0.17, 0.002), RUBBER);
        for i in -8_i16..=8 {
            self.batch.block(
                c + vec3(f32::from(i) * 0.067, 0., 0.001),
                vec3(0.026, 0.18, 0.003),
                STEEL,
            );
        }
    }

    pub(super) fn ground_inlays(&mut self) {
        for side in [-1., 1.] {
            self.grate(vec3(5., side * 4.68, 0.003), 0.006);
            for x in [6., 20., 36., 52.] {
                self.drain(vec3(x, side * 3.35, 0.0025));
            }
            // Stainless joint lips and inset cats' eyes align with the long straight.
            for x in [12., 28., 44., 60.] {
                let p = vec3(x, side * 1.95, 0.);
                self.batch
                    .block(p + Vec3::Z * 0.003, vec3(0.184, 0.127, 0.006), ZINC);
                for sign in [-1., 1.] {
                    self.batch.oriented(
                        p + vec3(sign * 0.052, 0., 0.007),
                        vec3(0.059, 0.096, 0.005),
                        Quat::from_rotation_y(sign * 0.078),
                        RETRO,
                    );
                }
            }
            for x in [10., 30., 50.] {
                let seam = vec3(x, side * 8.75, 0.0009);
                self.batch.block(seam, vec3(0.031, 12., 0.0018), RUBBER);
                for dx in [-0.024, 0.024] {
                    self.batch
                        .block(seam + dx * Vec3::X, vec3(0.017, 12., 0.002), ZINC);
                }
            }
        }
    }

    pub(super) fn channel(&mut self, c: Vec3) {
        self.batch
            .block(c - Vec3::Z * 0.036, vec3(4., 0.18, 0.014), ZINC);
        for sign in [-1., 1.] {
            self.batch.block(
                c + vec3(0., sign * 0.082, 0.006),
                vec3(4., 0.016, 0.074),
                ALUMINIUM,
            );
            self.batch.cylinder(
                c + vec3(0., sign * 0.035, 0.),
                vec3(0.058, 0.058, 3.98),
                Quat::from_rotation_y(FRAC_PI_2),
                RUBBER,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inlays_stay_above_the_floor_and_clear_of_runway_lenses() {
        let mut scene = Scene::default();
        scene.ground_inlays();
        assert!(scene.obstacles.is_empty());
        for detail in scene.batch.surfaces() {
            for x in super::super::LAMPS.into_iter().flatten() {
                let offset = detail.center - vec3(x, 1.4 * detail.center.y.signum(), 0.);
                let distance = offset.truncate().length() - detail.size.truncate().length() * 0.5;
                assert!(distance > 0.125, "covered lens at {x} m");
            }
            assert!(detail.center.z + detail.size.z * 0.5 > 0., "buried trim");
        }
    }
}
