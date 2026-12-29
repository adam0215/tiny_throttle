//! Test four neighbouring parts without a second copy of the scene.
use super::{Frustum, Part, selected};
use glam::Vec4;

pub(super) struct Corners {
    low: [Vec4; 3],
    high: [Vec4; 3],
}

impl Corners {
    #[inline]
    fn new<T>([a, b, c, d]: &[Part<T>; 4]) -> Self {
        let gather =
            |[x, y, z]: [f32; 3], [i, j, k]: [f32; 3], [s, t, u]: [f32; 3], [p, q, r]: [f32; 3]| {
                [
                    Vec4::new(x, i, s, p),
                    Vec4::new(y, j, t, q),
                    Vec4::new(z, k, u, r),
                ]
            };
        Self {
            low: gather(a.bounds.min, b.bounds.min, c.bounds.min, d.bounds.min),
            high: gather(a.bounds.max, b.bounds.max, c.bounds.max, d.bounds.max),
        }
    }

    #[inline]
    pub(super) fn support(&self, [a, b, c]: [f32; 3], farthest: bool) -> Vec4 {
        let [x0, y0, z0] = self.low;
        let [x1, y1, z1] = self.high;
        let corner = |n: f32, lo, hi| if (n >= 0.) == farthest { hi } else { lo };
        corner(a, x0, x1) * a + corner(b, y0, y1) * b + corner(c, z0, z1) * c
    }

    #[inline]
    fn distance_squared(&self, eye: [f32; 3]) -> Vec4 {
        let mut sum = Vec4::ZERO;
        for ((lo, hi), at) in self.low.into_iter().zip(self.high).zip(eye) {
            let at = Vec4::splat(at);
            let d = at - at.max(lo).min(hi);
            sum += d * d;
        }
        sum
    }
}

impl Frustum {
    #[inline]
    pub(super) fn visible_lanes<T>(
        &self,
        parts: &[Part<T>; 4],
        planes: u8,
        blockers: u8,
        factor_squared: f32,
    ) -> (u32, u32, u32) {
        let corners = Corners::new(parts);
        let distance = if self.full_detail {
            Vec4::ZERO
        } else {
            corners.distance_squared(self.eye)
        };
        let [a, b, c, d] = parts;
        let limit = Vec4::new(a.limit_m, b.limit_m, c.limit_m, d.limit_m);
        let zoom = Vec4::splat(self.zoom_squared);
        let mut live = 0b1111 & !distance.cmpgt(zoom * limit * limit).bitmask();
        for &[x, y, z, w] in selected(&self.planes, planes) {
            if live == 0 {
                return (0, 0, 0);
            }
            let support = corners.support([x, y, z], true) + w;
            live &= support.cmpge(Vec4::splat(-0.0001)).bitmask();
        }
        live = self.screen.exposed(&corners, blockers, live);
        let detail = Vec4::new(a.detail_m, b.detail_m, c.detail_m, d.detail_m);
        let threshold = zoom * detail * detail;
        (
            live,
            distance.cmple(threshold).bitmask(),
            distance.cmpgt(threshold * factor_squared).bitmask(),
        )
    }
}
