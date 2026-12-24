//! Five-inch wide X. Measurements are in mm relative to the frame datum.
use super::{
    forms::{Builder, Finish},
    model::Model,
};
use frottle_flight::Drone;
use glam::{Quat, Vec3, vec3};

pub(super) const I: Quat = Quat::IDENTITY;
pub(super) const Z: Vec3 = Vec3::Z;
// RGB swatches plus the surface class in craft.wgsl.
pub(super) const RUBBER: Finish = [0.076, 0.082, 0.094, 0.];
pub(super) const PLASTIC: Finish = [0.16, 0.17, 0.19, 0.];
pub(super) const RED: Finish = [0.78, 0.058, 0.082, 0.];
pub(super) const TPU: Finish = [0.78, 0.058, 0.082, -6.];
pub(super) const CARBON: Finish = [0.205, 0.225, 0.245, 1.];
pub(super) const TITANIUM: Finish = [0.68, 0.7, 0.74, 2.];
pub(super) const GUN: Finish = [0.235, 0.26, 0.30, 2.];
pub(super) const COPPER: Finish = [0.98, 0.435, 0.112, 2.];
pub(super) const BRASS: Finish = [0.91, 0.64, 0.215, 2.];
pub(super) const ANODIZED: Finish = [0.81, 0.066, 0.095, 2.];
pub(super) const BLADE: Finish = [0.74, 0.035, 0.088, 3.];
pub(super) const STRAP: Finish = [0.145, 0.15, 0.172, 4.];
pub(super) const GLASS: Finish = [0.15, 0.34, 0.57, 5.];
pub(super) const OPTIC: Finish = [0.031, 0.067, 0.135, 6.];

impl Model {
    pub fn freestyle() -> Self {
        let mut b = Builder::default();
        for (index, center) in motors(Drone::Freestyle) {
            b.motor(center, index);
        }
        for (_, center) in motors(Drone::Freestyle) {
            b.arm(center);
        }
        b.chassis();
        b.avionics();
        b.power();
        b.cameras();
        // Keep the only geometry in front of the FPV lens in one draw range.
        for (index, center) in motors(Drone::Freestyle).rev() {
            if index == 1 {
                b.mesh.front = u32::try_from(b.mesh.indices.len()).unwrap_or_default();
            }
            b.propeller(center, index);
        }
        b.mesh
    }
}

pub(super) fn motors(drone: Drone) -> impl DoubleEndedIterator<Item = (u16, Vec3)> {
    (0u16..4).zip(drone.motor_centres_m().map(|p| Vec3::from_array(p) * 1000.))
}

impl Builder {
    pub(super) fn screw(&mut self, p: Vec3, q: Quat, r: f32) {
        // A domed flange with a recessed six-sided socket. Sample four
        // points per flat to keep the circular outside smooth on close-ups.
        use super::forms::radial;
        self.loft(24, 6, [0.58, 0.60, 0.61, 2.], |i, j| {
            let n = radial(i, 24);
            let socket = radial(i / 4, 6).lerp(radial(i / 4 + 1, 6), f32::from(i % 4) * 0.25);
            let (ring, z, slope) = match j {
                0 => (1.14 * n, -0.32, n),
                1 => (1.14 * n, -0.18, n + Z),
                2 => (n, -0.13, n),
                3 => (0.93 * n, 0.13, n + 0.77 * Z),
                4 => (0.71 * n, 0.29, Z + 0.36 * n),
                5 => (0.51 * socket, 0.29, Z),
                _ => (0.45 * socket, 0.21, Z - n),
            };
            (p + q * (ring + Z * z) * r, q * slope.normalize())
        });
        self.turn(p + q * Z * (0.093 * r), q, r * 0.45, r * 0.23, 6, RUBBER);
    }

    fn arm(&mut self, c: Vec3) {
        let root = vec3(c.x.signum() * 11., c.y.signum() * 9., 0.);
        let mid = (root + c) * 0.5;
        let span = c - root;
        let q = Quat::from_rotation_z(span.y.atan2(span.x));
        let p = |x, y, z| root + q * vec3(x, y, z);
        let len = span.length();
        self.slab(mid - Z * 27., q, vec3(len + 9., 14., 6.), 3., CARBON);
        for side in [-1., 1.] {
            let swivel = q * Quat::from_rotation_z(0.28 * side);
            self.slab(
                p(len - 11., side * 6., -27.),
                swivel,
                vec3(29., 6., 5.96),
                2.7,
                CARBON,
            );
        }
        self.disc(c - 27. * Z, I, 15.6, 6., CARBON);
        self.ring(c - 30.8 * Z, I, 16., 8., 1.8, RED);
        for i in 0..4 {
            let a = super::forms::radial(i, 4);
            self.screw(
                c + a * 8. - 31.5 * Z,
                Quat::from_rotation_x(std::f32::consts::PI),
                2.4,
            );
        }
        for (y, paint) in [(-2.2, RUBBER), (0., RED), (2.2, RUBBER)] {
            self.hose(
                [
                    p(4., y, -16.),
                    p(28., y, -27.),
                    p(len - 21., y, -24.),
                    p(len - 8., y, -19.),
                ],
                0.97,
                paint,
            );
        }
        for x in [36., 69.] {
            self.slab(p(x, 0., -25.6), q, vec3(4.05, 14.9, 9.7), 0.75, RED);
            self.slab(p(x, -6.62, -23.31), q, vec3(4.47, 3.64, 3.87), 0.54, RED);
            self.slab(p(x, -8.42, -23.31), q, vec3(2.31, 0.24, 0.89), 0.13, RUBBER);
        }
    }

    fn chassis(&mut self) {
        for side in [-1., 1.] {
            // The rails and diagonal webs leave slots for straps and cooling.
            for (z, w) in [(5., 7.), (-22.5, 9.)] {
                self.slab(vec3(-3., side * 15., z), I, vec3(127., w, 2.9), 3., CARBON);
                for x in [-47., -13., 21., 46.] {
                    let yaw = 0.56 * side;
                    self.slab(
                        vec3(x, side * 7., z - 0.04),
                        Quat::from_rotation_z(yaw),
                        vec3(25., 5.5, 2.7),
                        2.,
                        CARBON,
                    );
                }
            }
            for x in [-61., -20., 26., 52.] {
                let p = vec3(x, side * 15., -8.8);
                self.disc(p, I, 2.6, 25., ANODIZED);
                for sign in [-1., 1.] {
                    self.disc(p + Z * sign * 10.4, I, 3.05, 3.7, TITANIUM);
                    self.ring(p + Z * sign * 8.3, I, 2.82, 2.3, 0.6, ANODIZED);
                }
                self.screw(p + Z * 15.86, I, 2.63);
            }
            self.slab(
                vec3(0., side * 12., -39.),
                I,
                vec3(42., 6., 12.),
                2.8,
                RUBBER,
            );
        }
        for (x, z, w) in [
            (0., -22.5, 49.),
            (0., -31.55, 54.),
            (48., -22.5, 25.),
            (-54., 5., 22.),
            (39., 5., 30.),
        ] {
            self.slab(vec3(x, 0., z), I, vec3(w, 35., 3.), 4., CARBON);
        }
        for x in [-18., 18.] {
            for y in [-12., 12.] {
                self.screw(
                    vec3(x, y, -33.5),
                    Quat::from_rotation_x(std::f32::consts::PI),
                    2.7,
                );
            }
        }
    }

    fn avionics(&mut self) {
        for x in [-55.6, -26.4, -14.6, 14.6] {
            for y in [-14.6, 14.6] {
                self.disc(vec3(x, y, -9.), I, 1.3, 25., BRASS);
            }
        }
        let pcb = [0.032, 0.16, 0.15, 0.];
        // ESC, flight controller and video transmitter.
        for (x, z) in [(0., -17.), (0., -7.), (-41., -12.)] {
            self.slab(vec3(x, 0., z), I, vec3(34., 35., 1.6), 2.3, pcb);
            self.slab(
                vec3(x, 0., z + 1.),
                Quat::from_rotation_z(0.78),
                vec3(12., 12., 1.6),
                0.4,
                RUBBER,
            );
            for s in [-1., 1.] {
                for i in -3i16..=3 {
                    let p = vec3(x + f32::from(i) * 3.65, 14.4 * s, z + 1.);
                    self.slab(p, I, vec3(2.9, 4.2, 1.4), 0.18, GUN);
                    self.slab(
                        p + vec3(0., s * 2.7, -0.36),
                        I,
                        vec3(2.3, 1., 0.36),
                        0.2,
                        BRASS,
                    );
                }
                for t in [-1., 1.] {
                    let p = vec3(x + 14.6 * t, 14.6 * s, z);
                    self.disc(p, I, 2.1, 7.4, RUBBER);
                    self.disc(p + Z * 3.7, I, 1.65, 1.25, BRASS);
                }
            }
        }
        for (slot, color) in (0u16..).zip([RED, BRASS, PLASTIC, RUBBER]) {
            let i = f32::from(slot);
            self.hose(
                [
                    vec3(-42., -12., -11. + i),
                    vec3(-32., -29., -13. + i),
                    vec3(-15., -22., -18. + i),
                    vec3(-9., -12., -6. + i),
                ],
                0.63,
                color,
            );
        }
        // Loose service loop between the controller and FPV camera.
        for (slot, colour) in (0u16..).zip([RUBBER, RED, [0.98, 0.69, 0.07, 0.]]) {
            let k = f32::from(slot);
            self.hose(
                [
                    vec3(6. + 2.3 * k, -15., -5.7),
                    vec3(13.4 + 2. * k, -27.1, -6.3 - k * 1.67),
                    vec3(34.1 - k * 1.21, -20.7, -13.1 - k * 1.31),
                    vec3(44., -5., -9. + k),
                ],
                0.83,
                colour,
            );
        }
        self.slab(vec3(-3., -17., -4.), I, vec3(9., 6., 3.2), 1.1, TITANIUM);
        self.slab(vec3(-3., -20.1, -4.), I, vec3(7.5, 0.35, 2.), 0.8, RUBBER);
        // Rear VTX whip and strain relief.
        let q = Quat::from_rotation_y(-0.65);
        let p = vec3(-63., 0., 1.);
        self.slab(p, I, vec3(12., 25., 14.), 3., RED);
        for (d, r, h, c) in [
            (9., 4., 8., BRASS),
            (38., 1.48, 58., RUBBER),
            (63., 3.3, 6., GUN),
            (71., 7.3, 15., RUBBER),
            (76., 7.45, 1.4, RED),
            (79., 5.9, 1.2, PLASTIC),
        ] {
            self.disc(p + q * Z * d, q, r, h, c);
        }
        for side in [-1., 1.] {
            let a = vec3(-69., side * 6., -6.);
            self.rod(a, a + vec3(-12., side * 34., -7.), 0.89, RUBBER);
            self.rod(a, p, 1.4, RUBBER);
        }
    }

    fn power(&mut self) {
        // Six foil pouches in shrink wrap with woven cinch straps.
        let p = vec3(-24., 0., 28.);
        self.slab(p - Z * 20., I, vec3(76., 36., 3.4), 4., RUBBER);
        let shrink = [0.139, 0.137, 0.145, -5.];
        self.slab(p, I, vec3(74.38, 37.22, 38.), 4.2, shrink);
        for i in 0u16..6 {
            self.slab(
                p + Z * (f32::from(i) * 6.06 - 15.15),
                I,
                vec3(74.6, 37.5, 5.88),
                3.7,
                shrink,
            );
        }
        self.slab(
            p + Z * 18.6,
            I,
            vec3(70., 33., 1.6),
            2.,
            [0.163, 0.157, 0.166, 8.],
        );
        for x in [-46., -4.] {
            // Rounded, closed webbing around the battery cross section.
            let q = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
            self.slab(vec3(x, 0., 27.), q, vec3(44., 40., 13.46), 5., STRAP);
            self.slab(vec3(x, -16.5, 46.), I, vec3(16., 5.2, 4.2), 1., GUN);
            self.slab(vec3(x, -2., 49.46), I, vec3(12.91, 24.7, 1.12), 0.64, STRAP);
            self.slab(
                vec3(x, 8.67, 50.03),
                I,
                vec3(12.14, 1.12, 0.34),
                0.29,
                RUBBER,
            );
            for dx in [-5.47, 5.47] {
                self.slab(
                    vec3(x + dx, 0., 50.07),
                    I,
                    vec3(0.55, 20.2, 0.22),
                    0.14,
                    STRAP,
                );
                self.slab(
                    vec3(x + dx, 20., 27.),
                    I,
                    vec3(0.55, 0.23, 32.),
                    0.11,
                    STRAP,
                );
            }
        }
        for side in [-1., 1.] {
            self.slab(
                vec3(-24., side * 18.91, 28.),
                I,
                vec3(29., 0.46, 33.),
                0.22,
                RUBBER,
            );
            for x in [-31., -26., -21.] {
                self.slab(
                    vec3(x, side * 19.22, 34.),
                    Quat::from_rotation_y(0.38),
                    vec3(3., 0.34, 14.),
                    0.16,
                    if x == -21. { RED } else { TITANIUM },
                );
            }
            for j in 0u16..6 {
                self.slab(
                    vec3(-24., side * 19.22, 23. - f32::from(j) * 1.3),
                    I,
                    vec3(19. - f32::from(j), 0.35, 0.58),
                    0.16,
                    PLASTIC,
                );
            }
        }
        for (y, c) in [(-3., RED), (3., RUBBER)] {
            self.hose(
                [
                    vec3(-57., y, 33.),
                    vec3(-91., -11. + y, 50.),
                    vec3(-85., -24. + y, 14.),
                    vec3(-63., -24. + y, 14.),
                ],
                2.08,
                c,
            );
            self.hose(
                [
                    vec3(-45., -24. + y, 14.),
                    vec3(-28., -25. + y, 14.),
                    vec3(-19., -23. + y, -16.),
                    vec3(-12., -13. + y, -16.),
                ],
                2.08,
                c,
            );
        }
        let plug = vec3(-54., -24., 14.);
        self.slab(plug, I, vec3(20., 13., 8.), 1.8, [1., 0.54, 0.025, 0.]);
        self.slab(plug, I, vec3(2., 13.6, 8.6), 1.6, RUBBER);
        for s in [-1., 1.] {
            self.slab(
                plug + Vec3::X * 8.6 * s,
                I,
                vec3(2.6, 13.24, 8.48),
                1.27,
                [0.95, 0.51, 0.024, 0.],
            );
            let q = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 * s);
            for y in [-3., 3.] {
                self.disc(plug + vec3(10.21 * s, y, 0.), q, 2.38, 1.67, RUBBER);
            }
        }
    }
}
