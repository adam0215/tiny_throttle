use super::{
    super::airframe::{BRASS, GUN, PLASTIC, RUBBER, TITANIUM},
    Builder, Drone, Finish, I, PETROL, Quat, TANGERINE, Vec3, Z, radial, vec3,
};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

const HOOD: Finish = [0.229, 0.235, 0.255, -1.];

impl Builder {
    // The gentler build has a solid visor over the camera, with a pair of
    // swept cheek panels and three louvres on each side of the sensor.
    fn scout_shell(&mut self) {
        self.slab(
            vec3(-1.26, 0., 12.93),
            I,
            vec3(10.24, 10.96, 2.77),
            3.64,
            PETROL,
        );
        self.slab(
            vec3(-0.88, 0., 14.34),
            I,
            vec3(8.67, 1.56, 0.31),
            0.65,
            TANGERINE,
        );
        for side in [-1_f32, 1.] {
            let q = Quat::from_rotation_x(-side * FRAC_PI_2);
            self.slab(
                vec3(-2.51, side * 5.36, 8.29),
                q * Quat::from_rotation_z(-side * 0.42),
                vec3(10.42, 8.13, 1.61),
                2.71,
                PETROL,
            );
            for j in 0u16..3 {
                let i = f32::from(j);
                self.slab(
                    vec3(-5.09 + i * 1.41, side * 6.19, 7.77 + i * 0.69),
                    q * Quat::from_rotation_z(-side * 0.49),
                    vec3(0.69, 3.54, 0.23),
                    0.34,
                    [0.024, 0.142, 0.158, 0.],
                );
            }
        }
    }

    pub(super) fn canopy(&mut self, drone: Drone) {
        let scout = drone == Drone::Scout;
        let hood = if scout { PETROL } else { HOOD };
        // The camera is suspended between two thin bows. Leave an open
        // skylight and an uninterrupted sight line over the front screw.
        for s in [-1_f32, 1.] {
            let at = |x, y: f32, z| vec3(x, s * y, z);
            let hinge = at(1.38, 6.51, 6.1);
            let crown = at(1.51, 3.54, 12.41);
            let front = at(17.9, 0., -0.64);
            let side = at(0., 17.9, -0.64);
            let aft = at(-17.9, 0., -0.64);
            let antenna = at(-9.15, 1.73, 9.81);
            let cross = Vec3::Y * s;
            self.rail(
                [front, at(11.02, 0.44, 0.24), at(10.49, 6.85, 2.44), hinge],
                Z,
                2.16,
                1.68,
                hood,
            );
            self.rail(
                [side, at(4.84, 16.3, -1.31), at(14.86, 9.64, 1.8), hinge],
                Z,
                2.09,
                1.95,
                hood,
            );
            self.rail(
                [side, at(-1.61, 13.07, 0.36), at(-1.42, 8.48, 1.7), hinge],
                Z,
                1.89,
                1.62,
                hood,
            );
            self.rail(
                [hinge, at(4.2, 6.91, 8.7), at(4.92, 5.32, 12.01), crown],
                Vec3::X,
                2.17,
                2.48,
                hood,
            );
            self.rail(
                [crown, at(-0.74, 4.27, 13.11), at(-4.3, 4., 13.41), antenna],
                Z,
                2.36,
                1.89,
                hood,
            );
            self.rail(
                [antenna, at(-14.21, 1.55, 7.53), at(-12.93, 1.3, 1.23), aft],
                Z,
                2.64,
                1.57,
                hood,
            );
            self.slab(
                at(1.29, 6.08, 6.1),
                Quat::from_rotation_x(FRAC_PI_2),
                vec3(7.5, 6.82, 1.63),
                2.71,
                hood,
            );
            let q = Quat::from_rotation_x(-FRAC_PI_2 * s);
            self.disc(
                hinge + cross * 0.47,
                q,
                1.77,
                0.58,
                if scout { TANGERINE } else { GUN },
            );
            self.screw(hinge + cross * 0.91, q, 1.13);
        }
        self.rail(
            [
                vec3(1.45, -4.01, 12.41),
                vec3(1.52, -2.61, 13.54),
                vec3(1.52, 2.61, 13.54),
                vec3(1.45, 4.01, 12.41),
            ],
            Z,
            2.43,
            1.74,
            hood,
        );
        self.rail(
            [
                vec3(5.23, -4.18, 2.37),
                vec3(9.4, -3.34, 0.92),
                vec3(9.4, 3.34, 0.92),
                vec3(5.23, 4.18, 2.37),
            ],
            Z,
            2.54,
            1.96,
            hood,
        );

        for i in 0..4 {
            let at = radial(i, 4) * 17.9;
            self.disc(at - 1.08 * Z, I, 2.72, 1.5, hood);
            self.disc(at - 0.1 * Z, I, 1.43, 0.64, GUN);
            for angle in [0., FRAC_PI_2] {
                self.slab(
                    at + Z * 0.21,
                    Quat::from_rotation_z(angle + FRAC_PI_4),
                    vec3(1.91, 0.46, 0.09),
                    0.18,
                    RUBBER,
                );
            }
        }

        // Flexible sleeved dipole with exposed feed and heat-shrink collar.
        let whip = Quat::from_rotation_y(-1.36);
        let seat = vec3(-9.19, 0., 9.85);
        for (height, r, len, material) in [
            (0., 2.84, 5.41, hood),
            (3.15, 1.16, 2.57, RUBBER),
            (7.2, 1.71, 7.64, RUBBER),
            (11., 1.41, 1.54, if scout { TANGERINE } else { PLASTIC }),
            (12.52, 0.58, 2.19, BRASS),
            (17.97, 0.29, 9.16, TITANIUM),
        ] {
            self.disc(seat + whip * Z * height, whip, r, len, material);
        }

        // Camera barrel collar, lens seat and convex coated cover.
        let face = Vec3::from_array(drone.fpv_mount_m()) * 1000.;
        let q = Quat::from_rotation_y(FRAC_PI_2 - 25_f32.to_radians());
        let axis = q * Z;
        self.slab(
            face - axis * 8.29,
            q,
            vec3(10.68, 11.46, 4.12),
            1.83,
            RUBBER,
        );
        self.slab(
            face - axis * 10.63,
            q,
            vec3(10.56, 11.02, 0.82),
            0.96,
            PLASTIC,
        );
        self.disc(face - axis * 3.84, q, 4.51, 5.74, RUBBER);
        self.ring(face - axis * 5.17, q, 4.94, 4.24, 2.61, hood);
        for i in 0u16..3 {
            self.ring(
                face - axis * (1.85 + 0.69 * f32::from(i)),
                q,
                4.67,
                4.19,
                0.34,
                PLASTIC,
            );
        }
        self.disc(face - axis * 1.19, q, 5.11, 1.49, GUN);
        if scout {
            self.scout_shell();
            self.ring(face - axis * 1.14, q, 5.42, 4.93, 1.14, TANGERINE);
        }
        self.lens(face, q, 5.03);
        self.cover(face, q, 4.69);
    }
}
