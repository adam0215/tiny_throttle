use super::{
    super::airframe::{BRASS, GUN, PLASTIC, RED, RUBBER, TITANIUM},
    Builder, Drone, Finish, I, Quat, Vec3, Z, radial, vec3,
};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

const BOARD: Finish = [0.063, 0.091, 0.118, 0.];
const MASK: Finish = [0.20, 0.255, 0.265, 0.];
const IVORY: Finish = [0.87, 0.855, 0.79, 0.];
const BLUE: Finish = [0.085, 0.369, 0.85, 0.];

impl Builder {
    pub(super) fn controller(&mut self) {
        // A single, diagonally oriented controller. The tips rest on silicone
        // grommets. The three solder pads along each edge face its motor.
        let board = Quat::from_rotation_z(FRAC_PI_4);
        self.slab(-Z * 3.64, board, vec3(26.6, 26.6, 0.86), 2.85, BOARD);
        self.slab(-Z * 3.98, board, vec3(26.69, 26.69, 0.11), 2.85, MASK);
        self.slab(-Z * 2.84, board, vec3(5., 5., 0.88), 0.14, RUBBER);
        for i in 0..4 {
            let axis = radial(i, 4);
            let u = axis * 17.9;
            self.turn(u - 3.65 * Z, I, 2.54, 0.88, 18, BOARD);
            self.turn(u - 3.64 * Z, I, 2.03, 3.83, 18, RUBBER);
            self.turn(u - 4.65 * Z, I, 2.3, 0.42, 18, [0.81, 0.59, 0.235, 0.]);
            self.turn(u - 4.67 * Z, I, 1.31, 5.84, 16, GUN);

            let q = Quat::from_rotation_z(axis.y.atan2(axis.x)) * board;
            let at = |x, y, z| q * vec3(x, y, z);
            for v in [-2.4, 0., 2.4] {
                self.slab(at(12.1, v, -3.1), q, vec3(1.91, 1.82, 0.24), 0.27, BRASS);
                self.slab(at(9.14, v, -2.8), q, vec3(2.48, 1.93, 0.9), 0.19, PLASTIC);
                for sign in [-1., 1.] {
                    self.slab(
                        at(9.14, v + sign * 0.8, -2.98),
                        q,
                        vec3(2.57, 0.44, 0.38),
                        0.075,
                        TITANIUM,
                    );
                }
            }
            // Signal paths, chip packages, passives and edge vias.
            self.slab(
                at(5.41, -5.95, -2.72),
                q,
                vec3(4.62, 4.3, 1.01),
                0.24,
                RUBBER,
            );
            self.slab(at(6.32, 0., -2.62), q, vec3(2.29, 4.32, 1.24), 0.15, GUN);
            self.turn(at(6.71, -4.64, -2.201), I, 0.22, 0.05, 8, MASK);
            for x in [8.44, 9.79, 11.14] {
                let p = at(x, -5.7, -2.94);
                self.slab(p, q, vec3(0.91, 2.4, 0.54), 0.11, TITANIUM);
                self.slab(
                    p + Z * 0.034,
                    q,
                    vec3(0.94, 1.51, 0.58),
                    0.11,
                    [0.65, 0.44, 0.23, 0.],
                );
            }
            for k in -2i16..=2 {
                let v = f32::from(k) * 0.68;
                self.slab(
                    at(7.5, -5.95 + v, -3.13),
                    q,
                    vec3(0.93, 0.39, 0.18),
                    0.06,
                    BRASS,
                );
                self.slab(at(4.22, v, -3.17), q, vec3(2.16, 0.27, 0.1), 0.06, MASK);
                self.turn(at(12.49, 5.95 + v, -3.13), I, 0.18, 0.10, 7, BRASS);
            }
            self.slab(at(3.2, 9.7, -2.95), q, vec3(1.28, 1.86, 0.57), 0.14, IVORY);
            self.slab(
                at(3.2, 9.7, -2.59),
                q,
                vec3(0.96, 1.23, 0.21),
                0.1,
                [0.98, 0.84, 0.18, 0.],
            );
            self.slab(at(7., -4., -4.77), q, vec3(4.26, 4.35, 1.5), 0.31, GUN);
        }

        // Video coax from a miniature gold connector to the rear whip.
        let coax = vec3(-6.48, -9.41, -2.12);
        self.disc(coax - Z * 0.32, I, 1.51, 1.57, BRASS);
        self.disc(coax + Z * 0.49, I, 1.17, 0.28, TITANIUM);
        self.hose(
            [
                coax,
                vec3(-11., -8., 0.9),
                vec3(-5., 0.22, 7.),
                vec3(-9., 0., 9.2),
            ],
            0.57,
            RUBBER,
        );
        for (i, colour) in (0u16..).zip([RED, IVORY, RUBBER]) {
            let y = f32::from(i) * 0.72;
            self.hose(
                [
                    vec3(1.1 + y, 13., -2.84),
                    vec3(-8., 10.1 + y, 0.23),
                    vec3(-7., 4.2 + y, 5.11),
                    vec3(-0.54, 1.72 + y, 4.66),
                ],
                0.29,
                colour,
            );
        }
    }

    pub(super) fn cell(&mut self, drone: Drone) {
        // 54 × 11 × 6.5 mm 1S pouch. Two saddles carry it level on the mat.
        let bottom = drone.ground_height_m() * -1000.;
        let mid = Z * (bottom + 3.66);
        let wrap = Quat::from_rotation_y(FRAC_PI_2);
        let sleeve = [0.12, 0.135, 0.16, -3.];
        self.slab(mid, wrap, vec3(6.4, 11., 52.9), 1.81, sleeve);
        let foil = [0.69, 0.72, 0.74, 2.];
        for s in [-1., 1.] {
            self.slab(
                mid + Vec3::X * s * 25.69,
                wrap,
                vec3(6.49, 11.02, 2.41),
                1.74,
                foil,
            );
            self.slab(
                mid + Vec3::X * s * 23.88,
                wrap,
                vec3(6.46, 11.09, 2.45),
                1.8,
                [0.87, 0.268, 0.032, 0.],
            );
            self.slab(
                mid + Vec3::Y * 5.49 * s,
                I,
                vec3(46., 0.08, 0.28),
                0.03,
                foil,
            );
        }
        // BT2.0 keyed connector and a pair of curved supply wires.
        for (side, color) in [(-1_f32, IVORY), (1., BLUE)] {
            let at = |x, y: f32, z| vec3(x, side * y, z);
            self.hose(
                [
                    at(-9.85, 1.59, -4.42),
                    at(-13.3, 2.61, -6.8),
                    at(-31., 2.05, -5.93),
                    at(-33.8, 1.7, -8.13),
                ],
                0.78,
                color,
            );
            self.slab(
                at(-11.1, 1.59, -4.3),
                I,
                vec3(2.31, 2.09, 0.56),
                0.34,
                TITANIUM,
            );
            self.disc(at(-33.65, 1.73, -8.24), I, 1.43, 2.04, color);
        }
        self.slab(
            vec3(-33.65, 0., -9.57),
            I,
            vec3(4.23, 7.23, 4.6),
            1.21,
            IVORY,
        );
        self.slab(
            vec3(-33.65, 0., -12.14),
            I,
            vec3(4.49, 7.44, 1.06),
            1.26,
            IVORY,
        );
        self.slab(
            vec3(-31.42, 0., -13.84),
            I,
            vec3(9.74, 7.37, 2.46),
            1.25,
            IVORY,
        );
        self.slab(
            vec3(-30.11, 0., -11.82),
            I,
            vec3(5.78, 7.59, 4.79),
            1.11,
            IVORY,
        );
        self.slab(
            vec3(-27.3, 0., -12.35),
            wrap,
            vec3(5.65, 9.82, 2.4),
            1.79,
            PLASTIC,
        );
    }
}
