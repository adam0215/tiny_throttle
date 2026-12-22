//! Reuse the flight structures in Studio. Sizes are full local extents.
use super::{STEEL, Scene, WHITE, ZINC};
use glam::{Mat3, Quat, Vec3, vec3};

pub(super) const MODULES: &[(&str, [f32; 3])] = &[
    ("Gate", [0.72, 8.92, 5.94]),
    ("Deck", [20., 12., 13.5]),
    ("Tower", [7., 9., 27.]),
    ("Rail", [10., 0.22, 1.6]),
    ("Practice", [3.; 3]),
    ("Light", [1.5, 0.15, 0.035]),
    ("Drain", [1.23, 0.22, 0.005]),
    ("Pillar", [0.85, 0.85, 4.]),
    ("Grate", [2.4, 1.2, 0.045]),
    ("Beam", [6., 0.24, 0.32]),
    ("Truss", [6., 0.102, 0.32]),
    ("Vent", [0.82, 0.05, 0.43]),
    ("Spot", [0.21, 0.21, 0.24]),
    ("Plate", [0.75, 0.48, 0.056]),
    ("Channel", [4., 0.18, 0.086]),
    ("Tube", [4., 0.18, 0.18]),
];

impl Scene {
    pub(in crate::world) fn module(&mut self, kind: u32, center: Vec3, size: Vec3) {
        let Some(&(name, default_size)) = MODULES.get(kind as usize) else {
            return;
        };
        let native = Vec3::from_array(default_size);
        let mut local = Self::default();
        let mut pivot = Vec3::Z * native.z * 0.5;
        match name {
            "Gate" => local.gate(0., 0., 8., 5.5),
            "Deck" => local.deck(0., 0., 3),
            "Tower" => local.tower(0., 0., 27., 1.),
            "Rail" => {
                local.rail(0.);
                pivot.x = 19.;
            }
            "Practice" => local.practice_block(0., 0., 3.),
            "Light" => local.strip(Vec3::ZERO, Quat::IDENTITY, native.x, native.y),
            "Truss" => {
                local.truss(pivot, Vec3::X, native.x, 8, WHITE);
                local.collider(pivot, native);
            }
            "Drain" => local.drain(pivot),
            "Pillar" => local.column(Vec3::ZERO, native.x, native.z),
            "Grate" => local.grate(pivot, native.z),
            "Vent" => local.vent(pivot),
            "Spot" => local.spotlight(pivot, 0.),
            "Channel" => local.channel(pivot),
            "Plate" => {
                local.batch.block(
                    pivot - 0.01 * Vec3::Z,
                    vec3(native.x, native.y, 0.036),
                    ZINC,
                );
                for dx in [-0.29, 0.29] {
                    for dy in [-0.16, 0.16] {
                        local.bolt(pivot + vec3(dx, dy, 0.008), Vec3::Z);
                    }
                }
            }
            "Beam" => {
                local
                    .batch
                    .block(pivot, vec3(native.x, 0.042, 0.254), STEEL);
                for sign in [-1., 1.] {
                    local.batch.block(
                        pivot + Vec3::Z * (sign * 0.14),
                        vec3(native.x, native.y, 0.04),
                        WHITE,
                    );
                }
            }
            "Tube" => {
                for sign in [-1., 1.] {
                    local.batch.block(
                        pivot + Vec3::Y * (0.079 * sign),
                        vec3(native.x, 0.022, 0.136),
                        STEEL,
                    );
                    local.batch.block(
                        pivot + Vec3::Z * (0.079 * sign),
                        vec3(native.x, 0.18, 0.022),
                        ZINC,
                    );
                }
            }
            _ => unreachable!("module catalog and constructors must match"),
        }
        if local.obstacles.is_empty() {
            local.collider(pivot, native);
        }
        let scale = size / native;
        for mut part in local.batch.surfaces() {
            part.center = center + (part.center - pivot) * scale;
            // Keep diagonal truss ends pinned to their scaled joints. Derive
            // an orthogonal cross-section even when scaling one axis only.
            let [x, y, z] = Mat3::from_quat(part.rotation)
                .to_cols_array_2d()
                .map(|axis| Vec3::from_array(axis) * scale);
            part.size *= vec3(x.length(), y.length(), z.length());
            let up = x.cross(y).normalize();
            let right = x.normalize();
            part.rotation =
                Quat::from_mat3(&Mat3::from_cols(right, up.cross(right), up)).normalize();
            self.batch.add(part);
        }
        for b in local.obstacles {
            let lo = Vec3::from_array(b.min);
            let hi = Vec3::from_array(b.max);
            self.collider(
                center + ((lo + hi) * 0.5 - pivot) * scale,
                (hi - lo) * scale,
            );
        }
    }
}
