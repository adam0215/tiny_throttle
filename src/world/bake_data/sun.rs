//! Orthographic depth raster for the incoming light on bounce surfaces.
//! This is deliberately coarser than the direct-light GPU shadow map.
use super::field::Solid;
use glam::{Vec2, Vec3};

const SPAN: f32 = 304.;

pub(super) struct Sun {
    toward: Vec3,
    right: Vec3,
    up: Vec3,
    size: u32,
    depth: Vec<f32>,
}

impl Sun {
    pub(super) fn raster(toward: Vec3, size: u32, solids: &[Solid]) -> Self {
        let right = toward.cross(Vec3::Z).try_normalize().unwrap_or(Vec3::X);
        let mut map = Self {
            toward,
            right,
            up: right.cross(toward),
            size,
            depth: vec![f32::NEG_INFINITY; (size * size) as usize],
        };
        for s in solids.iter().filter(|s| !s.lamp) {
            let center = 0.5 * (s.hi + s.lo);
            let half = 0.5 * (s.hi - s.lo);
            let x = Vec3::X * half.x;
            let y = Vec3::Y * half.y;
            let z = Vec3::Z * half.z;
            for (normal, u, v) in [(x, y, z), (y, z, x), (z, x, y)] {
                let facing = toward.dot(normal);
                if facing.abs() > 0.0001 {
                    map.face(center + normal * facing.signum(), u, v);
                }
            }
        }
        map
    }

    fn offset(&self, p: Vec3) -> Vec2 {
        Vec2::new(self.right.dot(p), self.up.dot(p)) * (self.size as f32 / SPAN)
    }

    fn pixel(&self, p: Vec3) -> Vec2 {
        self.offset(p) + Vec2::splat(0.5 * self.size as f32)
    }

    fn face(&mut self, center: Vec3, u: Vec3, v: Vec3) {
        let origin = self.pixel(center);
        let a = self.offset(u);
        let b = self.offset(v);
        let area = a.perp_dot(b);
        if area.abs() < 1e-5 {
            return;
        }
        let extent = a.abs() + b.abs();
        let limit = glam::UVec2::splat(self.size - 1);
        let lo = (origin - extent).max(Vec2::ZERO).as_uvec2().min(limit);
        let hi = (origin + extent).max(Vec2::ZERO).as_uvec2().min(limit);
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - origin;
                let s = p.perp_dot(b) / area;
                let t = a.perp_dot(p) / area;
                if s.abs().max(t.abs()) <= 1.
                    && let Some(value) = self.depth.get_mut((y * self.size + x) as usize)
                {
                    *value = value.max(self.toward.dot(center + s * u + t * v));
                }
            }
        }
    }

    pub(super) fn visible(&self, point: Vec3) -> bool {
        let uv = self.pixel(point);
        if uv.min_element() < 0. || uv.max_element() >= self.size as f32 {
            return true;
        }
        let cell = uv.as_uvec2();
        let bias = SPAN / self.size as f32;
        self.depth
            .get((cell.y * self.size + cell.x) as usize)
            .is_none_or(|d| *d <= self.toward.dot(point) + bias)
    }
}
