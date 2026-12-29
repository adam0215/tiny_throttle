//! Conservative, camera-relative rejection behind large opaque panels.
//! A blocker is an *inscribed* parallelogram of a real rendered solid. A
//! bounding box or collision proxy around a collection is never a blocker.
use super::{Bounds, Frustum};

type V = [f32; 3];
fn dot([x, y, z]: V, [a, b, c]: V) -> f32 {
    x * a + y * b + z * c
}
fn cross([x, y, z]: V, [a, b, c]: V) -> V {
    [y * c - z * b, z * a - x * c, x * b - y * a]
}
fn add([x, y, z]: V, [a, b, c]: V) -> V {
    [x + a, y + b, z + c]
}
fn neg(v: V) -> V {
    v.map(|c| -c)
}

/// Two half-axes in the plane of a guaranteed solid area.
#[derive(Clone, Copy)]
pub struct Panel {
    center: V,
    u: V,
    v: V,
    normal: V,
    extent: f32,
}

impl Panel {
    pub fn new(center: V, u: V, v: V) -> Option<Self> {
        let normal = cross(u, v);
        let extent = dot(u, u) + dot(v, v);
        if center.iter().any(|c| !c.is_finite())
            || !extent.is_finite()
            || dot(normal, normal) <= 0.00001
            || !dot(normal, normal).is_finite()
        {
            return None;
        }
        Some(Self {
            center,
            u,
            v,
            normal,
            extent,
        })
    }

    fn rank(&self, camera: &Frustum) -> f32 {
        let axis = add(self.center, neg(camera.eye));
        if dot(axis, axis) > camera.zoom_squared * 800. * 800. {
            return 0.;
        }
        // Approximate solid angle squared. The extent term bounds a wall
        // next to the eye so it cannot starve better-centred candidates.
        let distance = dot(axis, axis) + self.extent * 0.25;
        let area = dot(axis, self.normal);
        let weight = area * area / (distance * distance * distance);
        if weight < 0.00016 {
            return 0.;
        }
        // Reject fully clipped faces. Both depth tests must include the
        // WHOLE panel to preserve visibility through a near-plane cut.
        for (i, &[x, y, z, d]) in camera.planes.iter().enumerate() {
            let n = [x, y, z];
            let spread = dot(n, self.u).abs() + dot(n, self.v).abs();
            let center = dot(n, self.center) + d;
            if center + spread <= 0. || (i >= 4 && center - spread <= 0.) {
                return 0.;
            }
        }
        weight
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Plane {
    n: V,
    w: f32,
}
impl Plane {
    fn facing(n: V, point: V, target: V) -> Self {
        let n = if dot(n, target) < 0. { neg(n) } else { n };
        // Inset the analytic mask slightly. Grazing and shared edges stay visible.
        let margin = 0.005 * (n[0].abs() + n[1].abs() + n[2].abs());
        Self {
            n,
            w: dot(n, point) + margin,
        }
    }

    #[inline]
    fn beyond(self, [x, y, z]: V, [i, j, k]: V) -> bool {
        let [a, b0, c] = self.n;
        a * if a >= 0. { x } else { i }
            + b0 * if b0 >= 0. { y } else { j }
            + c * if c >= 0. { z } else { k }
            > self.w
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Shadow([Plane; 5]);

impl Shadow {
    fn from(panel: &Panel, eye: V) -> Self {
        let ray = add(panel.center, neg(eye));
        let side = |offset, edge| Plane::facing(cross(add(ray, offset), edge), eye, ray);
        Self([
            Plane::facing(panel.normal, panel.center, ray),
            side(panel.u, panel.v),
            side(neg(panel.u), panel.v),
            side(panel.v, panel.u),
            side(neg(panel.v), panel.u),
        ])
    }

    #[inline]
    fn covers(&self, bounds: Bounds) -> bool {
        self.0
            .iter()
            .all(|face| face.beyond(bounds.min, bounds.max))
    }
}

/// Bounded even in the middle of a dense hall. A dropped candidate costs
/// only potential savings. No visibility decision survives a camera move.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Screen {
    masks: [Shadow; 4],
    count: usize,
}

impl Frustum {
    pub fn cover(&mut self, panels: &[Panel]) {
        let mut top = [(0., None); 4];
        for panel in panels {
            let score = panel.rank(self);
            if score <= top[3].0 {
                continue;
            }
            let mut candidate = (score, Some(panel));
            for slot in &mut top {
                if candidate.0 > slot.0 {
                    core::mem::swap(slot, &mut candidate);
                }
            }
        }
        self.screen.count = 0;
        for (slot, (_, candidate)) in self.screen.masks.iter_mut().zip(top) {
            let Some(panel) = candidate else {
                break;
            };
            *slot = Shadow::from(panel, self.eye);
            self.screen.count = self.screen.count.saturating_add(1);
        }
    }
}

impl Screen {
    #[inline]
    pub(super) fn all(&self) -> u8 {
        (1u8 << self.count).wrapping_sub(1)
    }

    #[inline]
    pub(super) fn exposed(&self, bounds: &super::packets::Corners, mask: u8, mut live: u32) -> u32 {
        for shadow in super::selected(&self.masks, mask) {
            if live == 0 {
                break;
            }
            // Any exposed corner at any face keeps that part in the draw.
            let mut covered = live;
            for face in shadow.0 {
                let nearest = bounds.support(face.n, false);
                covered &= nearest.cmpgt(glam::Vec4::splat(face.w)).bitmask();
                if covered == 0 {
                    break;
                }
            }
            live &= !covered;
        }
        live
    }

    // For each mask find a separating plane using the opposite support
    // corner. A straddling cluster still needs individual coverage tests.
    #[inline]
    pub(super) fn blockers(&self, b: Bounds) -> Option<u8> {
        let mut mask = 0;
        for (i, shadow) in self.masks.iter().take(self.count).enumerate() {
            if shadow.0.iter().all(|face| face.beyond(b.max, b.min)) {
                if shadow.covers(b) {
                    return None;
                }
                mask |= 1 << i;
            }
        }
        Some(mask)
    }

    #[inline]
    pub(super) fn hidden_by(&self, b: Bounds, mask: u8) -> bool {
        super::selected(&self.masks, mask).any(|shadow| shadow.covers(b))
    }

    #[inline]
    pub(super) fn hides(&self, bounds: Bounds) -> bool {
        self.masks.iter().take(self.count).any(|s| s.covers(bounds))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn view() -> Frustum {
        Frustum::new(
            [
                [0., -1., 0., 0.],
                [0., 0., 1., 0.],
                [1.1, 0., 0., -1.1],
                [1., 0., 0., 0.],
            ],
            [0.; 3],
        )
    }
    fn wall(x: f32) -> Panel {
        Panel::new([x, 0., 0.], [0., 1., 0.], [0., 0., 1.]).unwrap_or_else(|| unreachable!())
    }
    #[test]
    fn only_a_fully_covered_box_can_disappear() {
        let mut camera = view();
        let visible = |v: &Frustum, x, y| {
            v.intersects(Bounds::around([x, y, 0.], 0.1).unwrap_or_else(|| unreachable!()))
        };
        camera.cover(&[wall(3.)]);
        assert!(!visible(&camera, 6., 0.));
        assert!(visible(&camera, 6., 1.98));
        assert!(visible(&camera, 6., 2.3));
        assert!(visible(&camera, 3.04, 0.));
        assert!(visible(&camera, 2., 0.));
        camera.cover(&[wall(0.94)]);
        assert!(visible(&camera, 6., 0.));
    }

    #[test]
    fn angled_screen_agrees_with_independent_eye_ray_intersections() {
        let mut camera = view();
        // x-y=4, -1<=y<=1, -1<=z<=1. Edge-on slits remain visible.
        let screen =
            Panel::new([4., 0., 0.], [1., 1., 0.], [0., 0., 1.]).unwrap_or_else(|| unreachable!());
        camera.cover(&[screen]);
        let mut culled = 0u32;
        for x in 2_i16..10 {
            for y in -15_i16..=15 {
                for z in -15_i16..=15 {
                    let p = [f32::from(x), f32::from(y) * 0.187, f32::from(z) * 0.211];
                    let b = Bounds::around(p, 0.13).unwrap_or_else(|| unreachable!());
                    if !camera.screen.hides(b) {
                        continue;
                    }
                    culled = culled.saturating_add(1);
                    for i in [b.min[0], b.max[0]] {
                        for j in [b.min[1], b.max[1]] {
                            for k in [b.min[2], b.max[2]] {
                                let t = 4. / (i - j);
                                assert!(
                                    (0. ..1.).contains(&t)
                                        && (t * j).abs() < 1.
                                        && (t * k).abs() < 1.
                                );
                            }
                        }
                    }
                }
            }
        }
        assert!(culled > 300);
        assert!(Panel::new([0.; 3], [0.; 3], [0.; 3]).is_none());
    }
}
