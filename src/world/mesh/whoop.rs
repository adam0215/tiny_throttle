//! Shared 65 mm frame. All dimensions below are millimetres from the propeller
//! plane. The ducts, motor centres and lens use the flight model's datum.
//! Proportions and component arrangement from the first Air65 Champion.
//! Scout uses the same mounts with its own closed visor and low-KV motors.
//! https://betafpv.com/products/air65-brushless-whoop-quadcopter
mod canopy;
mod drive;
mod electronics;

use super::{
    airframe::{I, Z, motors},
    forms::{Builder, Finish, radial},
    model::Model,
};
use frottle_flight::Drone;
use glam::{Quat, Vec3, vec3};

const EGGSHELL: Finish = [0.815, 0.776, 0.684, -1.];
const PETROL: Finish = [0.035, 0.49, 0.505, -1.];
const TANGERINE: Finish = [0.965, 0.352, 0.063, 0.];
const SMOKE: Finish = [0.206, 0.228, 0.252, -1.];

impl Model {
    pub(super) fn whoop(drone: Drone) -> Self {
        let frame = if drone == Drone::Scout {
            EGGSHELL
        } else {
            SMOKE
        };
        let mut b = Builder::default();
        b.frame(drone, frame);
        b.cell(drone);
        b.controller();
        b.canopy(drone);
        for (index, c) in motors(drone).rev() {
            if index == 1 {
                // In the cockpit both forward guards are visible below the lens.
                b.mesh.front = u32::try_from(b.mesh.indices.len()).unwrap_or_default();
            }
            b.micro_motor(c, index, drone);
            b.guard(c, drone, frame);
            b.micro_prop(c, index, drone);
        }
        b.mesh
    }
}

impl Builder {
    fn frame(&mut self, drone: Drone, resin: Finish) {
        let [[x, ..], ..] = drone.motor_centres_m();
        let centre = x * 1000.;
        let shoulder = centre - drone.rim_radius_m() * 1000. + 0.6;
        // Twin moulded bridges join the neighbouring ducts. The four longer
        // load paths underneath them support the FC's rubber grommets.
        for i in 0..4 {
            let a = radial(i, 4);
            let v = Z.cross(a);
            let p = |x, y, z| a * x + v * y + Z * z;
            let tip = p(17.9, 0., -5.8);
            self.ring(tip, I, 2.71, 0.85, 1.65, resin);
            for r in [-1., 1.] {
                self.rail(
                    [
                        p(centre, -shoulder, -3.),
                        p(centre + r * 3., -2.6, -4.5),
                        p(centre + r * 3., 2.6, -4.5),
                        p(centre, shoulder, -3.),
                    ],
                    Z,
                    1.07,
                    2.06,
                    resin,
                );
                self.rail(
                    [
                        tip,
                        p(17.9, r * 2.7, -6.8),
                        p(17.4, r * 5.4, -5.7),
                        p(17.9, r * 7.42, -3.3),
                    ],
                    Z,
                    1.36,
                    2.02,
                    resin,
                );
            }
            self.rail(
                [tip, p(18.9, 1., -6.1), p(19.8, 0.3, -4.9), p(21., 0., -4.1)],
                Z,
                1.77,
                1.52,
                resin,
            );
        }
        let side = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        for s in [-1., 1.] {
            // Slim cage straps rest on their flat faces, just below the wrap.
            let x = 7.7 * s;
            for y in [-6., 6.] {
                self.slab(vec3(x, y, -12.1), side, vec3(2.31, 7.77, 0.95), 0.64, resin);
                self.rail(
                    [
                        vec3(x, y, -9.),
                        vec3(x, y, -6.8),
                        vec3(13.9 * s, y, -6.7),
                        vec3(17.9 * s, 0., -5.8),
                    ],
                    Vec3::Y,
                    1.42,
                    1.6,
                    resin,
                );
                self.rail(
                    [
                        vec3(x, y, -9.),
                        vec3(x * 1.04, y * 1.84, -7.77),
                        vec3(x * 0.68, y * 2.53, -6.14),
                        vec3(0., y.signum() * 17.9, -5.8),
                    ],
                    Z,
                    1.36,
                    1.74,
                    resin,
                );
            }
            self.slab(
                vec3(x, 0., -15.62),
                side,
                vec3(2.32, 0.76, 12.41),
                0.31,
                resin,
            );
            self.slab(vec3(x, 0., -8.77), I, vec3(1.81, 12.7, 1.16), 0.71, resin);
            self.slab(
                vec3(0., 5.1 * s, -8.56),
                I,
                vec3(17., 1.35, 1.31),
                0.65,
                resin,
            );
        }
    }

    // Moulded, filleted section along a cubic centreline. A fixed reference
    // normal keeps the flat axis aligned across inflections and at the ends.
    fn rail(
        &mut self,
        [a, b, c, d]: [Vec3; 4],
        normal: Vec3,
        width: f32,
        height: f32,
        colour: Finish,
    ) {
        self.loft(8, 12, colour, |i, j| {
            let t = f32::from(j) / 12.;
            let l = a.lerp(b, t).lerp(b.lerp(c, t), t);
            let r = b.lerp(c, t).lerp(c.lerp(d, t), t);
            let tangent = (r - l).normalize();
            let x = normal.cross(tangent).normalize();
            let y = tangent.cross(x);
            let rim = radial(i, 8);
            let offset = x * (rim.x * width) + y * (rim.y * height);
            let n = (x * (rim.x * height) + y * (rim.y * width)).normalize();
            (l.lerp(r, t) + offset * 0.5, n)
        });
    }

    fn guard(&mut self, c: Vec3, drone: Drone, resin: Finish) {
        let root = -c.normalize();
        let pitch = root.y.atan2(root.x);
        // Thin smoke-coloured PP, with a flared inlet and a returned lip.
        self.loft(96, 10, resin, |i, j| {
            let n = radial(i, 96);
            let angle = (n.y.atan2(n.x) - pitch) * 3.;
            let gusset = ((angle.cos() - 0.26) * 3.4).powi(2);
            let bottom = -3.35 - 2.65 * (-gusset).exp();
            let (inset, z, slope) = match j {
                0 | 10 => (0.32, bottom + 0.24, n),
                1 => (0.19, 0.9, n),
                2 => (0., 1.65, n - Z * 0.13),
                3 => (0.12, 1.90, n + Z),
                4 => (0.35, 2., Z),
                5 => (0.74, 1.88, Z - n),
                6 => (1., 1., -n + Z * 0.14),
                7 => (1.03, bottom + 0.2, -n),
                8 => (0.89, bottom, -n - Z),
                _ => (0.46, bottom, n - Z),
            };
            (
                c + n * (drone.rim_radius_m() * 1000. - inset) + Z * z,
                slope.normalize(),
            )
        });
        if drone == Drone::Scout && c.x > 0. {
            // Mirrored nose markers on the two forward ducts. Follow the
            // taper of the wall, clear of the rotor and below the flared lip.
            for (angle, width, paint) in [(0.48, 0.23, PETROL), (0.81, 0.112, TANGERINE)] {
                self.loft(8, 10, paint, |i, j| {
                    let t = f32::from(j) / 10.;
                    let a = c.y.signum() * angle + (2. * t - 1.) * width;
                    let rim = vec3(a.cos(), a.sin(), 0.);
                    let e = radial(i, 8);
                    let taper = (1. - (2. * t - 1.).powi(8)).sqrt();
                    let z = -0.85 - 0.52 * e.y * taper;
                    let r = drone.rim_radius_m() * 1000. - 0.24 + 0.14 * e.x * taper;
                    (
                        c + rim * r + Z * z,
                        (rim * e.x - Z * (0.27 * e.y)).normalize(),
                    )
                });
            }
        }
        // Three pairs of spokes, curved up into the guard. Keeping the space
        // below the blade tips open is important in the cockpit view.
        self.ring(c - Z * 11.1, I, 4.65, 1.64, 1.08, resin);
        for i in 0u16..3 {
            let q = Quat::from_rotation_z(pitch + f32::from(i) * std::f32::consts::TAU / 3.);
            let point = |x, y, z| c + q * vec3(x, y, z);
            for s in [-1., 1.] {
                self.rail(
                    [
                        point(3.1, s * 1.6, -11.1),
                        point(9.8, s * 2.7, -11.7),
                        point(13.71, s * 6.33, -5.95),
                        point(15.01, s * 6.94, -4.61),
                    ],
                    Z,
                    0.88,
                    1.46,
                    resin,
                );
            }
        }
    }
}
