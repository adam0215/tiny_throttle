//! Freestyle landmarks share one structural vocabulary with the launch gantries.
use super::{ALUMINIUM, CONCRETE, ENAMEL, GLASS, LIGHT, RUBBER, SIGNAL, STEEL, Scene, WHITE, ZINC};
use glam::{Quat, Vec3, vec3};
use std::f32::consts::FRAC_PI_2;

impl Scene {
    pub(super) fn tower(&mut self, x: f32, y: f32, h: f32, n: f32) {
        let core = vec3(x, y, h * 0.5);
        let mut panel = ENAMEL;
        panel[3] = 10. + n;
        self.solid(core.into(), [7., 9., h], panel);
        // Framed vertical risers and recessed glazing flank the numbered panels.
        for sign in [-1., 1.] {
            for other in [-1., 1.] {
                self.batch.block(
                    core + vec3(sign * 3.415, other * 4.415, 0.),
                    vec3(0.223, 0.222, h - 0.01),
                    WHITE,
                );
                self.batch.block(
                    core + vec3(sign * 3.503, other * 3.72, 0.),
                    vec3(0.025, 0.99, h - 0.06),
                    GLASS,
                );
                self.batch.block(
                    core + vec3(sign * 3.5, other * 3.146, 0.),
                    vec3(0.046, 0.126, h - 0.055),
                    WHITE,
                );
                self.batch.block(
                    core + vec3(sign * 2.868, other * 4.504, 0.),
                    vec3(0.806, 0.039, h - 0.05),
                    GLASS,
                );
            }
        }
        // Segmented rainscreen instead of solid horizontal slabs through the core.
        for (z, w, paint) in [
            (0.456, 0.912, CONCRETE),
            (h - 0.64, 1.08, SIGNAL),
            (h - 1.315, 0.091, LIGHT),
            (h - 0.043, 0.086, ZINC),
        ] {
            self.wrap(core.with_z(z), 7.105, 9.105, w, paint);
        }
        let mut z = 3.;
        while z < h - 1.5 {
            self.wrap(core.with_z(z), 7.077, 9.077, 0.069, ALUMINIUM);
            z += 3.;
        }
        // Flush roof markings cue orientation when entering a vertical dive.
        let roof = vec3(x, y, h);
        self.batch.block(roof, vec3(6.76, 8.76, 0.015), WHITE);
        self.batch.cylinder(
            roof + Vec3::Z * 0.009,
            vec3(3.42, 3.42, 0.004),
            Quat::IDENTITY,
            ENAMEL,
        );
        for sign in [-1., 1.] {
            self.batch.block(
                roof + vec3(sign * 2.96, 0., 0.008),
                vec3(0.11, 7.92, 0.005),
                SIGNAL,
            );
            self.batch.block(
                roof + vec3(0., sign * 3.91, 0.008),
                vec3(5.77, 0.11, 0.005),
                SIGNAL,
            );
            self.batch.oriented(
                roof + vec3(0., sign * 0.439, 0.012),
                vec3(1.43, 0.23, 0.004),
                Quat::from_rotation_z(-sign * 0.72),
                WHITE,
            );
            self.batch.block(
                roof + vec3(0., sign * 2.7, 0.008),
                vec3(0.14, 1.02, 0.005),
                STEEL,
            );
            self.batch.block(
                roof + vec3(sign * 2.37, 0., 0.008),
                vec3(0.83, 0.14, 0.005),
                STEEL,
            );
        }
    }

    fn wrap(&mut self, center: Vec3, x: f32, y: f32, h: f32, color: super::Paint) {
        for sign in [-1., 1.] {
            self.batch.block(
                center + vec3(0., sign * (y * 0.5 - 0.03), 0.),
                vec3(x, 0.06, h),
                color,
            );
            self.batch.block(
                center + vec3(sign * (x * 0.5 - 0.03), 0., 0.),
                vec3(0.06, y - 0.12, h),
                color,
            );
        }
    }

    pub(super) fn deck(&mut self, x: f32, y: f32, levels: u16) {
        let h = f32::from(levels) * 4.5;
        for dx in [-9., 0., 9.] {
            for dy in [-5., 5.] {
                let base = vec3(x + dx, y + dy, 0.);
                self.collider(base + Vec3::Z * h * 0.5, vec3(0.6, 0.6, h));
                if dx == 0. {
                    self.column(base, 0.6, h - 0.16);
                    continue;
                }
                self.post(base, 0.6, 0.6, h - 0.16);
                self.batch
                    .block(base + Vec3::Z * 0.91, vec3(0.612, 0.61, 0.34), SIGNAL);
                self.batch
                    .block(base + Vec3::Z * 1.14, vec3(0.613, 0.612, 0.042), WHITE);
            }
        }
        for level in 1..=levels {
            let z = f32::from(level) * 4.5;
            let ceiling = vec3(x, y, z);
            self.collider(ceiling - Vec3::Z * 0.23, vec3(20., 12., 0.46));
            // Precast deck spanning three inverted I-beams. The anti-slip top is
            // continuous; all lighting and cross-bracing sit below it.
            self.batch
                .block(ceiling - Vec3::Z * 0.08, vec3(20., 12., 0.16), CONCRETE);
            if level == levels {
                // Inlaid edge markers keep the uninterrupted roof flyable.
                for side in [-1., 1.] {
                    self.batch.block(
                        ceiling + vec3(0., side * 5.34, 0.001),
                        vec3(18.9, 0.12, 0.003),
                        ENAMEL,
                    );
                    self.batch.block(
                        ceiling + vec3(side * 9.39, 0., 0.001),
                        vec3(0.12, 10.56, 0.003),
                        ENAMEL,
                    );
                    for i in -1_i16..=1 {
                        self.batch.oriented(
                            ceiling + vec3(side * 8.6, f32::from(i) * 0.66, 0.001),
                            vec3(0.91, 0.24, 0.003),
                            Quat::from_rotation_z(0.64),
                            SIGNAL,
                        );
                    }
                }
            }
            for dx in [-9., 0., 9.] {
                let axis = ceiling + vec3(dx, 0., -0.3);
                self.batch.block(axis, vec3(0.081, 11.67, 0.29), STEEL);
                for side in [-1., 1.] {
                    self.batch.block(
                        axis + Vec3::Z * (side * 0.139),
                        vec3(0.442, 11.69, 0.041),
                        WHITE,
                    );
                }
            }
            for side in [-1., 1.] {
                let front = ceiling + vec3(0., side * 5.908, -0.30);
                self.truss(front, Vec3::X, 19.97, 24, WHITE);
                // The long edges carry a slim permanent colour code. The ends
                // have a box girder and a return channel for lighting.
                self.batch.block(
                    front + vec3(0., side * 0.098, 0.235),
                    vec3(19.9, 0.018, 0.103),
                    if level == levels { SIGNAL } else { ENAMEL },
                );
                let end = ceiling + vec3(side * 9.944, 0., -0.30);
                self.batch.block(end, vec3(0.105, 11.69, 0.32), WHITE);
                self.strip(
                    end + Vec3::X * (side * 0.05),
                    Quat::from_rotation_y(side * FRAC_PI_2) * Quat::from_rotation_z(FRAC_PI_2),
                    9.2,
                    0.13,
                );
                self.spotlight(ceiling + vec3(side * 7.9, 0., -0.279), side * 0.26);
                for dx in [-4.5, 4.5] {
                    let light = ceiling + vec3(dx, side * 3., -0.16);
                    self.strip(light, Quat::from_rotation_x(std::f32::consts::PI), 6., 0.18);
                }
                // Maintenance conduit under the slab. The rubber runs sit in
                // a folded U channel with separate side lips.
                let duct = ceiling + vec3(0., side * 4.12, -0.181);
                self.batch.block(duct, vec3(19.64, 0.236, 0.06), ZINC);
                for edge in [-1., 1.] {
                    self.batch.block(
                        duct + vec3(0., edge * 0.11, -0.066),
                        vec3(19.64, 0.019, 0.082),
                        ALUMINIUM,
                    );
                    self.batch.cylinder(
                        duct + vec3(0., edge * 0.047, -0.061),
                        vec3(0.061, 0.061, 19.57),
                        Quat::from_rotation_y(FRAC_PI_2),
                        RUBBER,
                    );
                }
            }
        }
    }

    pub(super) fn practice_block(&mut self, x: f32, y: f32, d: f32) {
        let center = vec3(x, y, d * 0.5);
        self.solid(center.into(), [d; 3], ENAMEL);
        self.vent(center + vec3(0., -0.5 * d - 0.020, -0.17 * d));
        // The flight line passes the sides and tops more often than the
        // rear vent. The hinged hatches carry an orange release latch.
        // Raised louvres cover the exhaust on top.
        let w = (0.51 * d).min(1.63);
        let h = (0.53 * d).min(2.07);
        for side in [-1., 1.] {
            let at = center + vec3(side * (0.5 * d + 0.003), 0., -0.052 * d);
            let out = Vec3::X * side;
            self.batch.block(at, vec3(0.012, w, h), STEEL);
            self.batch.block(
                at + out * 0.007,
                vec3(0.012, w - 0.057, h - 0.063),
                [0.311, 0.541, 0.767, 0.],
            );
            for z in [-0.337, 0.337] {
                self.batch.cylinder(
                    at + vec3(side * 0.015, side * (0.5 * w - 0.032), h * z),
                    vec3(0.044, 0.044, 0.168),
                    Quat::IDENTITY,
                    ALUMINIUM,
                );
            }
            let handle = at + vec3(side * 0.019, side * (0.105 - 0.5 * w), 0.);
            self.batch.block(handle, vec3(0.012, 0.106, 0.238), RUBBER);
            self.batch
                .block(handle + out * 0.012, vec3(0.024, 0.042, 0.17), SIGNAL);
        }
        let roof = center.with_z(d + 0.004);
        self.batch.block(roof, vec3(w, w * 0.84, 0.01), RUBBER);
        for slot in -4i16..=4 {
            self.batch.oriented(
                roof + vec3(0., f32::from(slot) * 0.087 * w, 0.011),
                vec3(0.946 * w, 0.056 * w, 0.014),
                Quat::from_rotation_x(0.324),
                ZINC,
            );
        }
        self.wrap(center.with_z(0.091), d + 0.026, d + 0.026, 0.182, STEEL);
        self.wrap(center.with_z(d * 0.815), d + 0.023, d + 0.023, 0.052, LIGHT);
        self.wrap(center.with_z(d - 0.047), d + 0.02, d + 0.02, 0.094, WHITE);
        for sign in [-1., 1.] {
            for cross in [-1., 1.] {
                self.batch.block(
                    center + vec3(sign * (d * 0.5 - 0.034), cross * (d * 0.5 - 0.034), 0.),
                    vec3(0.082, 0.082, d - 0.04),
                    WHITE,
                );
            }
        }
    }

    pub(super) fn rail(&mut self, y: f32) {
        for x in [15., 23.] {
            let foot = vec3(x, y, 0.);
            self.collider(foot + Vec3::Z * 0.7, vec3(0.2, 0.2, 1.4));
            self.batch
                .block(foot + Vec3::Z * 0.053, vec3(0.21, 0.21, 0.106), STEEL);
            self.batch
                .block(foot + Vec3::Z * 0.758, vec3(0.184, 0.184, 1.308), WHITE);
            self.batch
                .block(foot + Vec3::Z * 1.24, vec3(0.19, 0.19, 0.116), SIGNAL);
        }
        // Hollow steel tube with visible cut ends and a powder-coated saddle.
        let at = vec3(19., y, 1.5);
        self.collider(at, vec3(10., 0.22, 0.2));
        for sign in [-1., 1.] {
            self.batch
                .block(at + Vec3::Y * (0.095 * sign), vec3(10., 0.03, 0.14), STEEL);
            self.batch
                .block(at + Vec3::Z * (0.085 * sign), vec3(10., 0.22, 0.03), SIGNAL);
            self.batch.block(
                at + Vec3::X * (4.78 * sign),
                vec3(0.028, 0.18, 0.15),
                RUBBER,
            );
            self.batch
                .block(at + Vec3::X * (4. * sign), vec3(0.265, 0.24, 0.195), ZINC);
        }
    }
}
