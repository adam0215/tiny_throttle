//! 0702 II motors, direct-soldered three-phase leads and 31 mm tri-blades.
//! Motor mounting dimensions https://betafpv.com/products/0702-ii-brushless-motors
use super::{
    super::airframe::{ANODIZED, COPPER, GUN, RUBBER, TITANIUM},
    Builder, Drone, Finish, I, Quat, Vec3, Z, radial, vec3,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const CLEAR: Finish = [0.655, 0.706, 0.75, -2.];
const HUB: Finish = [0.522, 0.585, 0.65, -4.];

impl Builder {
    pub(super) fn micro_motor(&mut self, c: Vec3, index: u16, drone: Drone) {
        let inward = -c.normalize();
        let across = Z.cross(inward);
        let q = Quat::from_rotation_z(inward.y.atan2(inward.x));
        self.disc(c - 9.95 * Z, I, 3.92, 1.3, GUN);
        self.disc(c - 7.07 * Z, I, 2.01, 5.94, GUN);

        // Three PEEK screws on a 6.6 mm bolt circle.
        for i in 0..3 {
            let at = c + 3.3 * (q * radial(i, 3)) - Z * 11.93;
            self.turn(at, I, 1.04, 0.72, 10, [0.64, 0.49, 0.32, 0.]);
            self.turn(at - Z * 0.36, I, 0.54, 0.05, 6, RUBBER);
        }

        for i in -1i16..=1 {
            let side = across * f32::from(i);
            let start = c + side * 0.76;
            let pad = c + inward * 20.25 + 2.4 * side;
            self.hose(
                [
                    start + 3. * inward - Z * 8.6,
                    start + 9. * inward - Z * 10.1,
                    pad - 4.3 * inward - Z * 8.4,
                    pad - 2.8 * Z,
                ],
                0.31,
                RUBBER,
            );
            self.turn(pad - 2.8 * Z, I, 0.61, 0.47, 10, TITANIUM);
        }
        self.slab(
            c + 4.66 * inward - Z * 9.1,
            q,
            vec3(1.7, 3.7, 2.1),
            0.35,
            GUN,
        );

        // Fixed copper windings are visible through the top of the bell.
        for tooth in 0..9 {
            let a = radial(tooth, 9);
            let v = Z.cross(a);
            for offset in [-0.38, 0., 0.38] {
                let centre = c + a * (2.65 + offset) - 6.51 * Z;
                self.loft(5, 10, COPPER, |i, j| {
                    let p = radial(j, 10);
                    let ring = radial(i, 5);
                    let n = ring.x * a + ring.y * (v * p.x + Z * p.y);
                    (centre + v * p.x * 0.74 + Z * p.y * 1.71 + n * 0.205, n)
                });
            }
        }

        let sign = self.shaft(c, index);
        // Only the Champion bell carries the 30,000 KV laser engraving.
        let (bell, cap) = if drone == Drone::Scout {
            ([0.116, 0.44, 0.47, 2.], [0.954, 0.451, 0.088, 2.])
        } else {
            ([0.31, 0.33, 0.36, 9.], ANODIZED)
        };
        self.ring(c - Z * 6.54, I, 4.47, 3.86, 4.79, bell);
        self.ring(c - Z * 4.19, I, 4.50, 3.79, 0.65, cap);
        self.ring(c - Z * 8.77, I, 4.49, 4.12, 0.18, GUN);
        for i in 0..5 {
            let a = radial(i, 5);
            let rot =
                Quat::from_rotation_z(a.y.atan2(a.x) + 0.24 * sign) * Quat::from_rotation_y(0.35);
            self.slab(
                c + a * 2.71 - Z * 3.64,
                rot,
                vec3(3.21, 0.78, 0.50),
                0.3,
                cap,
            );
        }
        self.disc(c - Z * 3.71, I, 1.96, 1.79, GUN);
        self.disc(c - Z * 2.54, I, 1.35, 0.98, TITANIUM);
        self.disc(c + Z * 0.05, I, 0.5, 4.2, TITANIUM);
        self.rotor = [0.; 3];
    }

    pub(super) fn micro_prop(&mut self, c: Vec3, index: u16, drone: Drone) {
        let radius = drone.prop_radius_m() * 1000.;
        let (hub, blade) = if drone == Drone::Scout {
            ([0.12, 0.71, 0.72, -4.], [0.156, 0.725, 0.768, -2.])
        } else {
            (HUB, CLEAR)
        };
        let sign = self.shaft(c, index);
        // The press fit is moulded with the blades. A shallow recess on each
        // face leaves the 1 mm steel shaft visible through the polycarbonate.
        self.loft(36, 12, hub, |i, j| {
            let n = radial(i, 36);
            let (r, z, slope) = match j {
                0 | 12 => (1.69, -1.83, n - Z),
                1 => (1.92, -1.36, n - Z * 0.35),
                2 => (2.03, -0.57, n),
                3 => (2.03, 1.34, n),
                4 => (1.93, 1.76, n + Z * 0.49),
                5 => (1.68, 1.98, Z),
                6 => (1.36, 1.98, Z - n * 0.42),
                7 => (1.18, 1.67, -n + Z * 0.38),
                8 => (0.69, 1.67, Z),
                9 => (0.51, 1.56, -n),
                10 => (0.51, -1.81, -n),
                _ => (0.71, -2.06, -Z),
            };
            (c + n * r + Z * z, slope.normalize())
        });
        for k in 0u16..3 {
            let angle = f32::from(k) * TAU / 3. + f32::from(index) * 0.98 + 0.28;
            self.foil(c, Quat::from_rotation_z(angle), blade, |t, theta| {
                // Express the curved chord as an arc so the squared tips
                // stay inside the guard through an entire revolution.
                let station = 1.84 + t * (radius - 1.84);
                let pitch = (1.9 * 25.4 / (TAU * station)).atan().min(0.89);
                let taper = (1. - t.powi(36)).max(0.).sqrt();
                let chord = (1.21 + 2.23 * (PI * t * 0.88).sin()) * taper;
                let x = theta.cos();
                let thickness = (0.12 + 0.19 * (1. - t).powi(3)) * taper;
                let camber = 0.42 * (1. - x * x) * taper;
                let twist = Quat::from_rotation_x(sign * pitch);
                let section = twist * vec3(0., x * chord, camber + theta.sin() * thickness);
                let sweep = sign * (0.18 * (t * PI).sin() - 0.26 * t.powi(3));
                let (s, cos) = (sweep + section.y / station).sin_cos();
                vec3(station * cos, station * s, section.z - 0.46 * t.powi(3))
            });
        }
        self.envelope(c, blade, |t| {
            (
                2. + t * (radius - 2.),
                -0.46 * t.powi(3),
                0.26 + 1.1 * (t * FRAC_PI_2).cos(),
            )
        });
        self.rotor = [0.; 3];
    }
}
