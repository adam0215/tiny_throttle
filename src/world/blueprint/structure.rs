//! Reusable steelwork. Keep structural envelopes aligned with the flight boxes.
//! The signs of direction vectors specify the exposed face for fittings.
use super::{ALUMINIUM, CONCRETE, GLASS, LIGHT, Paint, RUBBER, SIGNAL, STEEL, Scene, WHITE, ZINC};
use glam::{Quat, Vec3, vec3};

impl Scene {
    pub(super) fn bolt(&mut self, at: Vec3, axis: Vec3) {
        let q = Quat::from_rotation_arc(Vec3::Z, axis);
        // Flat washer, chamfered hex head and dark drive recess.
        for (z, d, h, p) in [
            (0.003, 0.067, 0.006, STEEL),
            (0.013, 0.045, 0.015, ZINC),
            (0.0208, 0.017, 0.001, RUBBER),
        ] {
            if p == STEEL {
                self.batch.cylinder(at + axis * z, vec3(d, d, h), q, p);
            } else {
                self.batch.hex(at + axis * z, vec3(d, d, h), q, p);
            }
        }
    }

    pub(super) fn post(&mut self, base: Vec3, depth: f32, width: f32, height: f32) {
        let block = |scene: &mut Self, z, thickness, sx, sy, tint| {
            scene
                .batch
                .block(base + z * Vec3::Z, vec3(sx, sy, thickness), tint);
        };
        // Isolator on a chamfered plinth with a four-bolt anchoring plate.
        block(self, 0.105, 0.21, depth, width, CONCRETE);
        block(self, 0.225, 0.03, depth - 0.045, width - 0.045, RUBBER);
        block(self, 0.264, 0.048, depth - 0.014, width - 0.014, ZINC);
        let flange = 0.075;
        let h = height - 0.288;
        let mid = base + Vec3::Z * (height - h * 0.5);
        // I section. Extend the web slightly into both flanges to close the weld.
        self.batch.block(
            mid,
            vec3(depth - 2. * flange + 0.01, 0.064, h - 0.001),
            WHITE,
        );
        for side in [-1., 1.] {
            let outer = side * (depth - flange) * 0.5;
            self.batch
                .block(mid + outer * Vec3::X, vec3(flange, width, h), WHITE);
            for cross in [-1., 1.] {
                // Exposed weld bead at the web/flange joint, behind the foot plate.
                self.batch.cylinder(
                    mid + vec3(side * (depth * 0.5 - flange - 0.003), cross * 0.035, 0.),
                    vec3(0.013, 0.013, h - 0.024),
                    Quat::IDENTITY,
                    ZINC,
                );
                self.bolt(
                    base + vec3(
                        side * (depth * 0.5 - 0.134),
                        cross * (width * 0.5 - 0.075),
                        0.288,
                    ),
                    Vec3::Z,
                );
            }
            // Recessed U channel at the back of the web for orange power conduit.
            let tray = mid + vec3(0., side * 0.047, 0.);
            self.batch.block(tray, vec3(0.17, 0.03, h - 0.12), STEEL);
            for x in [-0.08, 0.08] {
                self.batch.block(
                    tray + vec3(x, 0.03 * side, 0.),
                    vec3(0.016, 0.044, h - 0.13),
                    ALUMINIUM,
                );
            }
            self.batch.cylinder(
                tray + vec3(0., 0.035 * side, 0.),
                vec3(0.042, 0.042, h - 0.12),
                Quat::IDENTITY,
                SIGNAL,
            );
            for offset in [0.20, 0.76] {
                self.batch.block(
                    tray + vec3(0., 0.06 * side, h * (offset - 0.5)),
                    vec3(0.176, 0.018, 0.048),
                    ZINC,
                );
            }
        }
    }

    /// Local Z faces out. Keep the glass edges beside the luminous core so that
    /// close depth values cannot make a distant backplate occlude the light.
    pub(super) fn strip(&mut self, at: Vec3, q: Quat, length: f32, width: f32) {
        let span = length - 0.08;
        let part = |scene: &mut Self, x, y, z, sx, sy, paint| {
            scene
                .batch
                .oriented(at + q * vec3(x, y, z * 0.5), vec3(sx, sy, z), q, paint);
        };
        part(self, 0., 0., 0.035, span, width * 0.52, LIGHT);
        for side in [-1., 1.] {
            part(
                self,
                0.,
                width * 0.32 * side,
                0.033,
                span,
                width * 0.12,
                super::fixtures::OPAL,
            );
            part(
                self,
                0.,
                width * 0.44 * side,
                0.027,
                span,
                width * 0.12,
                STEEL,
            );
            part(
                self,
                (length - 0.04) * 0.5 * side,
                0.,
                0.028,
                0.04,
                width,
                STEEL,
            );
        }
    }

    /// Repeating diagonal links between two parallel horizontal chords.
    pub(super) fn truss(
        &mut self,
        center: Vec3,
        direction: Vec3,
        length: f32,
        links: u16,
        paint: Paint,
    ) {
        for sign in [-1., 1.] {
            self.batch.oriented(
                center + Vec3::Z * (sign * 0.135),
                vec3(length, 0.102, 0.048),
                Quat::from_rotation_arc(Vec3::X, direction),
                paint,
            );
        }
        let pitch = length / f32::from(links);
        for i in 0..links {
            let offset = (f32::from(i) + 0.5) * pitch - length * 0.5;
            let rise = if i % 2 == 0 { 0.243 } else { -0.243 };
            let axis = direction * pitch + Vec3::Z * rise;
            self.batch.oriented(
                center + direction * offset,
                vec3(axis.length(), 0.054, 0.044),
                Quat::from_rotation_arc(Vec3::X, axis.normalize()),
                paint,
            );
        }
    }

    // Paired sensors above the uprights. Keep the glass and black
    // rubber seal inside the mounting rim, clear of the flight opening.
    fn timing_eye(&mut self, hub: Vec3, face: f32) {
        let q = Quat::from_rotation_y(face * std::f32::consts::FRAC_PI_2);
        for (z, diameter, depth, finish) in [
            (0., 0.192, 0.024, STEEL),
            (0.014, 0.157, 0.012, ALUMINIUM),
            (0.021, 0.128, 0.009, RUBBER),
            (0.027, 0.094, 0.006, GLASS),
        ] {
            self.batch.cylinder(
                hub + Vec3::X * (face * z),
                vec3(diameter, diameter, depth),
                q,
                finish,
            );
        }
    }

    pub(super) fn gate(&mut self, x: f32, y: f32, width: f32, height: f32) {
        let half = width * 0.5;
        let span = width + 0.92;
        let mid = vec3(x, y, height + 0.22);
        for side in [-1., 1.] {
            let base = vec3(x, y + side * (half + 0.23), 0.);
            self.collider(base + Vec3::Z * height * 0.5, vec3(0.7, 0.46, height));
            self.post(base, 0.7, 0.46, height);
            // Lower protective boot and connector above it, on both approaches.
            self.batch
                .block(base + Vec3::Z * 0.651, vec3(0.709, 0.47, 0.55), STEEL);
            self.batch
                .block(base + Vec3::Z * 0.527, vec3(0.716, 0.48, 0.092), SIGNAL);
            self.batch.block(
                base + Vec3::Z * (height - 0.315),
                vec3(0.72, 0.478, 0.63),
                SIGNAL,
            );
            for sign in [-1., 1.] {
                self.batch.oriented(
                    base + vec3(sign * 0.245, 0., height - 0.771),
                    vec3(0.035, 0.157, 0.292),
                    Quat::from_rotation_y(sign * 0.32),
                    ZINC,
                );
            }
            self.batch.block(
                base + Vec3::Z * (height - 0.698),
                vec3(0.713, 0.474, 0.036),
                SIGNAL,
            );
            let strip_h = height - 1.08;
            for approach in [-1., 1.] {
                let face = base + Vec3::X * (approach * 0.355);
                self.batch
                    .block(face + Vec3::Z * 0.77, vec3(0.014, 0.315, 0.19), ALUMINIUM);
                for z in [0.746, 0.77, 0.794] {
                    self.batch.block(
                        face + vec3(approach * 0.008, 0., z),
                        vec3(0.004, 0.109, 0.011),
                        RUBBER,
                    );
                }
                for t in [-1., 1.] {
                    self.bolt(
                        face + vec3(approach * 0.007, t * 0.115, 0.77),
                        approach * Vec3::X,
                    );
                }
                self.strip(
                    face + vec3(-approach * 0.007, -side * 0.112, 0.971 + strip_h * 0.5),
                    Quat::from_rotation_y(approach * std::f32::consts::FRAC_PI_2),
                    strip_h,
                    0.125,
                );
                for z in [1.06, 1.215, 1.37] {
                    self.batch.oriented(
                        face + vec3(0., side * 0.093, z),
                        vec3(0.012, 0.154, 0.06),
                        Quat::from_rotation_x(-side * 0.31),
                        SIGNAL,
                    );
                }
            }
        }
        // Boxed orange head with a backlit inspection bar.
        self.collider(mid, vec3(0.72, span, 0.44));
        self.batch.block(mid, vec3(0.62, span, 0.438), WHITE);
        for face in [-1., 1.] {
            let front = mid + Vec3::X * (face * 0.334);
            self.batch
                .block(front, vec3(0.052, span - 0.002, 0.44), SIGNAL);
            let inset = front + Vec3::X * (face * 0.028);
            self.strip(
                inset,
                Quat::from_rotation_y(face * std::f32::consts::FRAC_PI_2)
                    * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                width * 0.48,
                0.15,
            );
            for side in [-1., 1.] {
                let join = inset + Vec3::Y * (side * (half + 0.23));
                self.timing_eye(inset + Vec3::Y * (side * (half - 0.132)), face);
                // Inward chevrons identify the aperture in a bank. Each
                // plate stays on the crossbar, including on the narrow gates.
                for k in 0..3u16 {
                    let marker = inset + Vec3::Y * (side * (half - 0.327 - 0.113 * f32::from(k)));
                    for tip in [-1., 1.] {
                        self.batch.oriented(
                            marker + Vec3::Z * (tip * 0.067),
                            vec3(0.008, 0.062, 0.161),
                            Quat::from_rotation_x(-side * tip * 0.507),
                            WHITE,
                        );
                    }
                }
                self.batch.block(join, vec3(0.015, 0.23, 0.31), ZINC);
                for z in [-0.085, 0.085] {
                    self.bolt(join + vec3(face * 0.008, 0., z), Vec3::X * face);
                }
            }
        }
        self.strip(
            mid - Vec3::Z * 0.22,
            Quat::from_rotation_y(std::f32::consts::PI)
                * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            width - 0.14,
            0.17,
        );
    }
}
