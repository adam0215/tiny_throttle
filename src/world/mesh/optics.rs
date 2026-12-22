use super::{
    airframe::{ANODIZED, BRASS, CARBON, GLASS, GUN, I, OPTIC, PLASTIC, RED, RUBBER, TITANIUM, Z},
    forms::{Builder, radial},
    model::Model,
};
use frottle_flight::Freestyle;
use glam::{Quat, Vec3, vec3};
use std::f32::consts::FRAC_PI_2;

impl Builder {
    pub(super) fn cameras(&mut self) {
        let q = Quat::from_rotation_y(-Freestyle::CAMERA_TILT_DEG.to_radians());
        let axis = q * Quat::from_rotation_y(FRAC_PI_2);
        let fpv = Vec3::from(Model::FPV_MOUNT_M) * 1000.;
        let sensor = fpv - q * Vec3::X * 17.;
        self.slab(sensor, q, vec3(18., 21., 21.), 3., RED);
        self.disc(fpv - q * Vec3::X * 7., axis, 8., 11., GUN);
        for side in [-1., 1.] {
            let p = vec3(48., side * 12.7, -9.);
            self.slab(
                p,
                Quat::from_rotation_x(FRAC_PI_2),
                vec3(26., 29., 3.),
                4.,
                CARBON,
            );
            self.screw(
                p + vec3(2., side * 2., -1.),
                Quat::from_rotation_x(-side * FRAC_PI_2),
                2.6,
            );
            let hinge = Quat::from_rotation_x(FRAC_PI_2);
            let pivot = vec3(39., side * 14., 16.);
            self.slab(
                pivot + vec3(3., 0., 4.),
                hinge * Quat::from_rotation_z(-0.49),
                vec3(13., 17., 4.),
                4.,
                RED,
            );
            self.disc(pivot, hinge, 5.4, 4.2, RED);
            self.disc(pivot + Vec3::Y * side * 2.35, hinge, 4.1, 0.64, TITANIUM);
        }
        let center = Vec3::from(Freestyle::CAMERA_CENTER_M) * 1000.;
        let side = Freestyle::CAMERA_SIDE_M * 1000.;
        let face = |x, y, z| center + q * vec3(x, y, z);
        let front = side * 0.5;
        self.slab(vec3(39., 0., 9.), I, vec3(29., 34., 5.), 2., RED);
        self.slab(vec3(39., 0., 16.), I, vec3(13., 24., 13.), 3., RUBBER);
        let bolt = Quat::from_rotation_x(FRAC_PI_2);
        self.disc(vec3(39., 0., 16.), bolt, 3.3, 36., GUN);
        self.screw(vec3(39., -18., 16.), bolt, 3.1);
        // Cube, printed cradle, inset front bezel and fasteners.
        self.slab(center, axis, Vec3::splat(side), 5., RUBBER);
        self.slab(face(-4., 0., 0.), axis, vec3(42., 42., 16.), 6., RED);
        self.slab(face(-4., 0., -20.), q, vec3(22., 35., 5.), 2., RED);
        self.slab(face(front, 0., 0.), axis, vec3(36., 36., 2.5), 4.3, GUN);
        self.slab(
            face(front + 1., 0., 0.),
            axis,
            vec3(34.5, 34.5, 1.8),
            4.,
            RUBBER,
        );
        for s in [-1., 1.] {
            for t in [-1., 1.] {
                self.screw(face(front + 2., s * 13.9, t * 13.9), axis, 1.22);
            }
            self.screw(face(front + 2., s * 15.6, 0.), axis, 1.05);
            self.screw(face(front + 2., 0., s * 15.6), axis, 1.05);
            self.slab(face(-3., s * 21., -4.), q, vec3(11., 0.6, 8.), 0.28, RUBBER);
            for j in -2i16..=2 {
                self.slab(
                    face(-3. + f32::from(j) * 1.8, s * 21.35, -4.),
                    q,
                    vec3(0.72, 0.4, 6.6),
                    0.16,
                    PLASTIC,
                );
            }
        }
        self.disc(face(-4., 0., 21.1), q, 6., 0.85, RUBBER);
        self.ring(face(-4., 0., 21.6), q, 4.4, 3.75, 0.5, RED);
        // Transparent convex covers are emitted last, over the aperture stacks.
        let action = face(front + 3., 0., 0.);
        self.lens(fpv, axis, 7.9);
        self.lens(action, axis, 13.);
        self.cover(fpv, axis, 7.2);
        self.cover(action, axis, 12.);
    }

    fn lens(&mut self, center: Vec3, q: Quat, r: f32) {
        for (z, outer, inner, depth, c) in [
            (-0.07, 1., 0.89, 0.24, GUN),
            (0.03, 0.96, 0.93, 0.04, TITANIUM),
            (-0.078, 0.90, 0.77, 0.18, RUBBER),
            (-0.02, 0.80, 0.775, 0.04, ANODIZED),
            (-0.08, 0.77, 0.56, 0.14, OPTIC),
            (-0.05, 0.57, 0.53, 0.05, GUN),
            (-0.067, 0.53, 0.38, 0.05, OPTIC),
            (-0.075, 0.385, 0.37, 0.04, BRASS),
        ] {
            self.ring(
                center + q * Z * (r * z),
                q,
                r * outer,
                r * inner,
                r * depth,
                c,
            );
        }
        self.disc(
            center - q * Z * (r * 0.14),
            q,
            r * 0.41,
            r * 0.12,
            [0.012, 0.018, 0.035, 6.],
        );
    }

    fn cover(&mut self, p: Vec3, q: Quat, r: f32) {
        self.loft(48, 12, GLASS, |i, j| {
            let t = 1. - f32::from(j) / 12.;
            let offset = radial(i, 48) * t;
            let n = (offset * 0.72 + Z).normalize();
            (
                p + q * (offset + Z * (0.026 + 0.31 * (1. - t * t))) * r,
                q * n,
            )
        });
    }
}
