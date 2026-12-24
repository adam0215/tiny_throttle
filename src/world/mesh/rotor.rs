use super::{
    airframe::{ANODIZED, BLADE, COPPER, GUN, I, RUBBER, TITANIUM, Z},
    forms::{Builder, Finish, radial},
};
use frottle_flight::Freestyle;
use glam::{Quat, Vec3, vec3};
use std::f32::consts::TAU;

impl Builder {
    /// Flight motor order, with the two diagonals counter-rotating.
    pub(super) fn shaft(&mut self, c: Vec3, index: u16) -> f32 {
        let sign = if matches!(index, 0 | 3) { 1. } else { -1. };
        self.rotor = [c.x, c.y, (1. + f32::from(index)) * sign];
        sign
    }

    pub(super) fn motor(&mut self, c: Vec3, index: u16) {
        self.disc(c - 22.8 * Z, I, 13.2, 2.4, GUN);
        self.disc(c - 16. * Z, I, 7.6, 11., GUN);
        // Twelve fixed, wound stator teeth under the open rotating bell.
        for tooth in 0..12 {
            let axis = radial(tooth, 12);
            let across = Z.cross(axis);
            let p = c + axis * 8.6 - Z * 15.3;
            for k in -2i16..=2 {
                let center = p + axis * (f32::from(k) * 0.82);
                self.loft(6, 14, COPPER, |i, j| {
                    let a = radial(j, 14);
                    let n = across * a.x + Z * a.y;
                    let wire = radial(i, 6);
                    let out = axis * wire.x + n * wire.y;
                    (
                        center + across * a.x * 1.93 + Z * a.y * 4.85 + out * 0.49,
                        out,
                    )
                });
            }
        }
        let sign = self.shaft(c, index);
        self.ring(c - 13.6 * Z, I, 13.85, 11.9, 11.6, [0.26, 0.28, 0.3, 9.]);
        self.ring(c - 8.3 * Z, I, 13.96, 12.4, 1.35, ANODIZED);
        self.ring(c - 18. * Z, I, 13.91, 13.1, 0.38, TITANIUM);
        for k in 0..7 {
            let a = radial(k, 7);
            let q =
                Quat::from_rotation_z(a.y.atan2(a.x) + 0.26 * sign) * Quat::from_rotation_y(0.28);
            self.slab(c + 8.8 * a - Z * 6.92, q, vec3(10., 2.55, 1.55), 1., GUN);
        }
        self.disc(c - Z * 6., I, 5.75, 4., GUN);
        self.disc(c - Z * 3.86, I, 5.8, 0.66, TITANIUM);
        self.disc(c - Z * 0.8, I, 6.6, 5.8, ANODIZED);
        self.disc(c + 2.52 * Z, I, 5.48, 0.95, GUN);
        self.turn(c + 4.65 * Z, I, 4.7, 3.8, 6, TITANIUM);
        self.ring(c + 6.6 * Z, I, 3.92, 2.35, 1.37, GUN);
        self.disc(c + 7. * Z, I, 2.32, 1.94, TITANIUM);
        self.turn(c + 8. * Z, I, 1.45, 0.08, 6, RUBBER);
        self.rotor = [0.; 3];
    }

    pub(super) fn propeller(&mut self, c: Vec3, index: u16) {
        let sign = self.shaft(c, index);
        for k in 0u16..3 {
            let theta = f32::from(k) * TAU / 3. + 0.34 + f32::from(index) * 1.23;
            self.blade(c - Z * 0.8, Quat::from_rotation_z(theta), sign);
        }
        self.envelope(c, BLADE, |t| {
            let radius = 6. + t * (Freestyle::PROP_RADIUS_M * 1000. - 6.);
            (radius, -0.3 - 1.6 * t.powi(4), 0.25 + 1.6 * (1. - t))
        });
        self.rotor = [0.; 3];
    }

    // Both sides of the time-averaged disc. Each profile returns radius,
    // centre height and half-thickness at a normalized station along the span.
    pub(super) fn envelope(
        &mut self,
        c: Vec3,
        [r, g, b, _]: Finish,
        profile: impl Fn(f32) -> (f32, f32, f32),
    ) {
        for side in [-1., 1.] {
            self.loft(64, 5, [r, g, b, 7.], |i, j| {
                let t = if side > 0. {
                    1. - f32::from(j) / 5.
                } else {
                    f32::from(j) / 5.
                };
                let (radius, z, h) = profile(t);
                (c + radial(i, 64) * radius + Z * (z + side * h), Z * side)
            });
        }
    }

    fn blade(&mut self, hub: Vec3, azimuth: Quat, sign: f32) {
        let radius = Freestyle::PROP_RADIUS_M * 1000.;
        // Airfoil sections along a swept span. Cosine spacing rounds the tip.
        let section = |t: f32, angle: f32| {
            let r = 4.5 + (radius - 4.5) * t;
            let chord =
                (3.3 + 4.3 * (t * 3.).min(1.) - 2.1 * t * t) * (1. - t.powi(10)).max(0.).sqrt();
            let x = angle.cos();
            let camber = 0.76 * (1. - x * x);
            let thickness =
                (0.19 + 0.98 * (1. - t).powi(3) + 0.25 * (1. - t)) * (1. - t.powi(24)).sqrt();
            let pitch = sign * (0.66 - 0.47 * t);
            let foil = Quat::from_rotation_x(pitch)
                * vec3(
                    0.,
                    x * chord,
                    camber + angle.sin() * thickness * (1. + 0.37 * x * sign),
                );
            let sweep = -sign * 7.7 * t.powi(3);
            vec3(
                (r * r - sweep * sweep).sqrt(),
                sweep,
                1.3 * t - 2.6 * t.powi(4),
            ) + foil
        };
        self.foil(hub, azimuth, BLADE, section);
    }

    pub(super) fn foil(
        &mut self,
        hub: Vec3,
        azimuth: Quat,
        paint: Finish,
        section: impl Fn(f32, f32) -> Vec3,
    ) {
        self.loft(16, 26, paint, |i, j| {
            let a = TAU * f32::from(i) / 16.;
            let t = (f32::from(j) / 26. * std::f32::consts::FRAC_PI_2).sin();
            let chord = section(t.min(0.999), a + 0.01) - section(t.min(0.999), a - 0.01);
            let span = section((t + 0.001).min(1.), a) - section(t - 0.001, a);
            let n = chord.cross(span).normalize();
            (hub + azimuth * section(t, a), azimuth * n)
        });
    }
}
