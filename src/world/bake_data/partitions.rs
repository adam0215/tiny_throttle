//! A thin wall can fall entirely between two coarse probes. Reject diffuse
//! links crossing the wall's local mid-plane before iterating the transport.
//! Each plane has a four metre halo. One midpoint covers an eight metre link.
use super::{Volume, bricks::Bins, field::Solid};
use glam::{Vec2, Vec3};

#[derive(Clone, Copy)]
struct Partition {
    center: Vec3,
    normal: Vec3,
    u: Vec3,
    v: Vec3,
    span: Vec2,
}

impl Partition {
    fn new(s: &Solid) -> Option<Self> {
        if s.lamp || s.opacity < 0.7 || s.radius < 0.8 {
            return None;
        }
        let size = s.half;
        let (axis, u, v, extent) = if size.x <= size.min_element() {
            (Vec3::X, Vec3::Y, Vec3::Z, Vec2::new(size.y, size.z))
        } else if size.y <= size.min_element() {
            (Vec3::Y, Vec3::X, Vec3::Z, Vec2::new(size.x, size.z))
        } else {
            (Vec3::Z, Vec3::X, Vec3::Y, Vec2::new(size.x, size.y))
        };
        if size.min_element() > 0.55 * extent.min_element() {
            return None;
        }
        Some(Self {
            center: s.center,
            normal: s.rotation * axis,
            u: s.rotation * u,
            v: s.rotation * v,
            span: extent,
        })
    }

    fn separates(&self, a: Vec3, b: Vec3) -> bool {
        let start = a - self.center;
        let da = start.dot(self.normal);
        let db = (b - self.center).dot(self.normal);
        if da * db >= 0. {
            return false;
        }
        let cut = start + (b - a) * (da / (da - db));
        cut.dot(self.u).abs() < self.span.x && cut.dot(self.v).abs() < self.span.y
    }
}

pub(super) struct Partitions {
    index: Bins,
    faces: Vec<Partition>,
    volume: Volume,
}

impl Partitions {
    pub(super) fn casts_shadow(s: &Solid) -> bool {
        Partition::new(s).is_some()
    }

    pub(super) fn new(volume: Volume, solids: &[Solid]) -> Self {
        let mut index = Bins::new(volume);
        let mut faces = Vec::new();
        for s in solids {
            if let Some(face) = Partition::new(s) {
                let i = faces.len();
                volume.visit(s.lo - 4., s.hi + 4., |cell| index.add(cell, i));
                faces.push(face);
            }
        }
        Self {
            index,
            faces,
            volume,
        }
    }

    pub(super) fn blocked(&self, a: Vec3, b: Vec3) -> bool {
        self.blocked_at(a, b, (a + b) * 0.5)
    }

    /// Four midpoints cover a beam up to 32 m long. Test the original
    /// endpoints so a thin floor at a segment boundary still blocks it.
    pub(super) fn beam_blocked(&self, a: Vec3, b: Vec3) -> bool {
        [0.125, 0.375, 0.625, 0.875]
            .into_iter()
            .any(|t| self.blocked_at(a, b, a.lerp(b, t)))
    }

    fn blocked_at(&self, a: Vec3, b: Vec3, midpoint: Vec3) -> bool {
        let id = self.volume.index_at(midpoint);
        let Some(indices) = self.index.at(id) else {
            return false;
        };
        indices
            .iter()
            .filter_map(|&i| self.faces.get(i))
            .any(|pane| pane.separates(a, b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Place, blueprint::Scene};
    use glam::Quat;

    #[test]
    fn open_edges_and_glass_still_admit_light() {
        let volume = Volume::new(Place::Varvet);
        let mut scene = Scene::default();
        let q = Quat::from_rotation_z(0.61);
        let center = Vec3::new(34., -4., 4.);
        for (height, tag) in [(0., 18.), (6., 15.)] {
            scene.batch.oriented(
                center + height * Vec3::Z,
                Vec3::new(0.12, 6., 5.),
                q,
                [1., 1., 1., tag],
            );
        }
        let solids = scene
            .batch
            .surfaces()
            .filter_map(Solid::new)
            .collect::<Vec<_>>();
        let walls = Partitions::new(volume, &solids);
        let blocked = |y, z| {
            let p = center + q * Vec3::new(0., y, z);
            walls.blocked(p - q * Vec3::X, p + q * Vec3::X)
        };
        assert!(blocked(2.98, 2.4));
        assert!(!blocked(3.02, 0.));
        assert!(!blocked(0., 6.));
        assert!(!walls.blocked(center + q * Vec3::X, center + q * Vec3::X * 2.));
    }
}
