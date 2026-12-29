//! Four neighbouring probes share the same box. Keep the coordinate arithmetic
//! in the same order as glam's quaternion rotation, including NEON's fused cross.
use super::field::Solid;
use glam::{Mat4, Quat, Vec3, Vec4};

#[derive(Clone, Copy)]
struct Points {
    x: Vec4,
    y: Vec4,
    z: Vec4,
}

impl Points {
    #[inline]
    fn rotate(self, q: Quat) -> Self {
        let Self { x, y, z } = self;
        let u = q.xyz();
        let a = q.w * q.w - u.length_squared();
        let b = (x * u.x + y * u.y + z * u.z) * 2.;
        let c = q.w * 2.;
        let cross = |product: Vec4, f: f32, v: Vec4| {
            if cfg!(any(target_arch = "aarch64", target_feature = "fma")) {
                Vec4::splat(-f).mul_add(v, product)
            } else {
                product - v * f
            }
        };
        Self {
            x: x * a + b * u.x + cross(z * u.y, u.z, y) * c,
            y: y * a + b * u.y + cross(x * u.z, u.x, z) * c,
            z: z * a + b * u.z + cross(y * u.x, u.y, x) * c,
        }
    }

    #[inline]
    fn clamp(self, lo: Vec3, hi: Vec3) -> Self {
        Self {
            x: self.x.clamp(Vec4::splat(lo.x), Vec4::splat(hi.x)),
            y: self.y.clamp(Vec4::splat(lo.y), Vec4::splat(hi.y)),
            z: self.z.clamp(Vec4::splat(lo.z), Vec4::splat(hi.z)),
        }
    }

    #[inline]
    fn translate(self, v: Vec3) -> Self {
        Self {
            x: self.x + v.x,
            y: self.y + v.y,
            z: self.z + v.z,
        }
    }

    #[inline]
    fn closest(self, s: &Solid) -> Self {
        if s.rotation.w.abs() >= 0.9999999 {
            return self.clamp(s.lo, s.hi);
        }
        self.translate(-s.center)
            .rotate(s.rotation.conjugate())
            .clamp(-s.half, s.half)
            .rotate(s.rotation)
            .translate(s.center)
    }
}

/// Emit surviving lanes in increasing X order, including a partial final row.
#[inline]
pub(super) fn visit(
    solid: &Solid,
    reach: f32,
    x: Vec4,
    y: f32,
    z: f32,
    count: u32,
    mut sample: impl FnMut(usize, Vec3, Vec3, f32),
) {
    let points = Points {
        x,
        y: Vec4::splat(y),
        z: Vec4::splat(z),
    };
    let near = points.closest(solid);
    let dx = x - near.x;
    let dy = points.y - near.y;
    let dz = points.z - near.z;
    let d = (dx * dx + dy * dy + dz * dz).sqrt();
    let mut mask = d.cmple(Vec4::splat(reach)).bitmask() & ((1 << count) - 1);
    if mask == 0 {
        return;
    }
    let lanes = Mat4::from_cols(near.x, near.y, near.z, d)
        .transpose()
        .to_cols_array_2d();
    while mask != 0 {
        let i = mask.trailing_zeros() as usize;
        if let (Some(&px), Some(&[nx, ny, nz, distance])) = (x.to_array().get(i), lanes.get(i)) {
            sample(i, Vec3::new(px, y, z), Vec3::new(nx, ny, nz), distance);
        }
        mask &= mask - 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blueprint::Scene;

    #[test]
    fn masked_probe_rows_match_individual_box_queries() {
        let mut scene = Scene::default();
        for angle in [0., 0.25, 0.9, 2.71, -1.32] {
            scene.batch.cylinder(
                Vec3::new(1.7, 0.6, 2.),
                Vec3::new(1., 0.75, 4.),
                Quat::from_rotation_z(angle) * Quat::from_rotation_x(0.7 * angle),
                [1.; 4],
            );
        }
        let x = Vec4::new(-1., 0.7, 1.65, 3.2);
        for solid in scene.batch.surfaces().filter_map(Solid::new) {
            for y in [-0.5, 0., 0.8, 2.] {
                for count in 1..=4 {
                    let mut row = Vec::new();
                    visit(&solid, 1.5, x, y, 0.75, count, |i, p, q, d| {
                        row.push((i, p, q, d))
                    });
                    let scalar: Vec<_> = x
                        .to_array()
                        .into_iter()
                        .take(count as usize)
                        .enumerate()
                        .filter_map(|(i, x)| {
                            let p = Vec3::new(x, y, 0.75);
                            let q = solid.closest(p);
                            let d = p.distance(q);
                            (d <= 1.5).then_some((i, p, q, d))
                        })
                        .collect();
                    assert_eq!(row, scalar);
                }
            }
        }
    }
}
