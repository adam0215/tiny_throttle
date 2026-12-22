//! Studio instantiates the same modules as flight. A local frame keeps the
//! transform identical for all visible parts and their collision proxies.
use super::{MODULES, Quat, Scene, Vec3, WHITE};
use crate::world::mesh::asset;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Object {
    pub kind: usize,
    /// Centre in metres followed by full extents in local axes.
    pub bounds: [f32; 6],
    pub yaw: f32,
}

impl Object {
    /// Pick the module as one unit, including its openings. Test the same
    /// axis-aligned sweep as flight after moving the ray to local space.
    pub fn hit(&self, eye: Vec3, ray: Vec3) -> Option<f32> {
        let [x, y, z, w, d, h] = self.bounds;
        let half = Vec3::new(w, d, h) * 0.5;
        let inverse = Quat::from_rotation_z(-self.yaw.to_radians());
        let start = inverse * (eye - Vec3::new(x, y, z));
        let end = start + inverse * ray * 1000.;
        frottle_frame::Bounds::new((-half).into(), half.into())?.entry(start.into(), end.into())
    }
}

const IMPORTS: usize = MODULES.len() + 1;
pub const COUNT: usize = IMPORTS + asset::CATALOG.len();

pub fn preset(kind: usize) -> (&'static str, [f32; 3]) {
    if let Some(model) = kind
        .checked_sub(IMPORTS)
        .and_then(|id| asset::CATALOG.get(id))
    {
        return (model.title, model.pack.size);
    }
    kind.checked_sub(1)
        .and_then(|id| MODULES.get(id).copied())
        .unwrap_or(("Block", [3.; 3]))
}

pub fn kind(name: &str) -> Option<usize> {
    (0..COUNT).find(|&id| preset(id).0.eq_ignore_ascii_case(name))
}

impl Scene {
    pub(in crate::world) fn place(&mut self, placements: &[Object]) {
        for &Object {
            kind,
            bounds: [x, y, z, w, d, h],
            yaw,
        } in placements
        {
            let at = Vec3::new(x, y, z);
            let size = Vec3::new(w, d, h);
            if kind >= COUNT
                || !at.is_finite()
                || !size.is_finite()
                || !yaw.is_finite()
                || size.min_element() <= 0.
            {
                continue;
            }
            let rotation = Quat::from_rotation_z(yaw.to_radians());
            if let Some(id) = kind.checked_sub(IMPORTS) {
                asset::place(self, id, at, size, rotation);
                continue;
            }
            let mut local = Self::default();
            if let Some(id) = kind.checked_sub(1).and_then(|id| u32::try_from(id).ok()) {
                local.module(id, Vec3::ZERO, size);
            } else {
                local.solid([0.; 3], size.to_array(), WHITE);
            }
            for mut part in local.batch.surfaces() {
                part.center = at + rotation * part.center;
                part.rotation = rotation * part.rotation;
                self.batch.add(part);
            }
            for obstacle in local.obstacles {
                let min = Vec3::from_array(obstacle.min);
                let max = Vec3::from_array(obstacle.max);
                let center = at + rotation * ((min + max) * 0.5);
                let span = max - min;
                let x = rotation * Vec3::X * span.x;
                let y = rotation * Vec3::Y * span.y;
                // The flight kernel accepts axis-aligned proxies. Split long,
                // oblique rails so their enclosing box cannot seal an opening.
                let (long, short) = if span.x > span.y { (x, y) } else { (y, x) };
                let steps = if long.x.abs().min(long.y.abs()) < 0.001 {
                    1
                } else {
                    (1_u16..16)
                        .find(|&n| long.length() <= f32::from(n) * short.length())
                        .unwrap_or(16)
                };
                let step = long / f32::from(steps);
                let extent = step.abs() + short.abs() + Vec3::Z * span.z;
                for i in 0..steps {
                    let offset = (f32::from(i) + 0.5) * step - long * 0.5;
                    self.collider(center + offset, extent);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotation_moves_the_collider_and_surface_together() {
        let mut scene = Scene::default();
        scene.place(&[Object {
            kind: 0,
            bounds: [4., 7., 3., 6., 2., 4.],
            yaw: 90.,
        }]);
        let [b] = scene.obstacles.as_slice() else {
            unreachable!()
        };
        assert!(Vec3::from_array(b.min).abs_diff_eq(Vec3::new(3., 4., 1.), 0.0001));
        assert!(Vec3::from_array(b.max).abs_diff_eq(Vec3::new(5., 10., 5.), 0.0001));
        assert!(
            scene
                .batch
                .surfaces()
                .all(|s| s.center == Vec3::new(4., 7., 3.))
        );
    }

    #[test]
    fn every_palette_entry_emits_physical_geometry() {
        for id in 0..COUNT {
            let (name, [w, d, h]) = preset(id);
            assert_eq!(kind(name), Some(id));
            let mut scene = Scene::default();
            scene.place(&[Object {
                kind: id,
                bounds: [0., 0., h * 0.5, w, d, h],
                yaw: 30.,
            }]);
            assert!(scene.batch.surfaces().next().is_some(), "{name}");
            assert!(
                scene
                    .batch
                    .surfaces()
                    .all(|s| s.center.is_finite() && s.size.min_element() > 0.),
                "{name}"
            );
        }
    }
}
