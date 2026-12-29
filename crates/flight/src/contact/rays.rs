//! A camera or microphone only needs a time of entry on a closed segment.
//! Keep the full face, normal and penetration test for physical contacts.
use super::{Boundary, ContactMaterial, Course, Fixture, Hit, Vec3};
use glam::Vec4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Query {
    Nearest,
    Reflection,
    Any,
}

fn scalar_time(start: Vec3, delta: Vec3, low: Vec3, high: Vec3) -> f32 {
    Hit::sweep(start, delta, low, high, Boundary::Closed).map_or(1., |h| h.time)
}

// Divide each slab distance directly. Multiplying by the reciprocal can
// move a tangent across a thin face. The fourth lane is always inside.
#[inline]
fn box_time(start: Vec3, delta: Vec3, low: Vec3, high: Vec3) -> f32 {
    let lo = (low - start).extend(-1.);
    let hi = (high - start).extend(1.);
    let speed = delta.extend(0.);
    if !(lo.is_finite() && hi.is_finite() && speed.is_finite()) {
        return scalar_time(start, delta, low, high);
    }

    let parallel = speed.cmpeq(Vec4::ZERO);
    if (parallel & (lo.cmpgt(Vec4::ZERO) | hi.cmplt(Vec4::ZERO))).any() {
        return 1.;
    }
    let d = Vec4::select(parallel, Vec4::ONE, speed);
    let a = lo / d;
    let b = hi / d;
    let enter = Vec4::select(parallel, Vec4::NEG_INFINITY, a.min(b)).max_element();
    let exit = Vec4::select(parallel, Vec4::INFINITY, a.max(b)).min_element();
    if enter >= 1. || exit < enter {
        return 1.;
    }
    if enter > 0. {
        return enter;
    }
    if enter < 0. {
        let inside = lo.cmplt(Vec4::ZERO) & hi.cmpgt(Vec4::ZERO);
        return if inside.all() { 0. } else { 1. };
    }
    // At a face the original X/Y/Z tie break preserves the sign of zero.
    scalar_time(start, delta, low, high)
}

impl Fixture {
    fn ray_time(&self, p: Vec3, delta: Vec3, pad: Vec3) -> f32 {
        if self.round {
            return self
                .sweep(p, delta, pad, pad, Boundary::Closed)
                .map_or(1., |h| h.time);
        }
        let start = self.inverse * (p - self.origin);
        let travel = self.inverse * delta;
        box_time(start, travel, -self.half - pad, self.half + pad)
    }
}

impl Course<'_> {
    /// Camera boom sweep, also useful for acoustic visibility.
    pub fn clearance(self, from: [f32; 3], to: [f32; 3], radius: f32) -> f32 {
        self.trace(from, to, radius, Query::Nearest).0
    }

    /// Ignore fixtures enclosing the microphone, which otherwise mask all
    /// further reflections when a gallery camera overlaps a detail.
    pub fn acoustic_ray(self, from: [f32; 3], to: [f32; 3]) -> (f32, ContactMaterial) {
        self.trace(from, to, 0., Query::Reflection)
    }

    /// A direct path can stop at the first blocker strictly before the emitter.
    pub fn blocked(self, from: [f32; 3], to: [f32; 3]) -> bool {
        self.trace(from, to, 0., Query::Any).0 < 1.
    }

    fn trace(
        self,
        from: [f32; 3],
        to: [f32; 3],
        radius: f32,
        query: Query,
    ) -> (f32, ContactMaterial) {
        let mut material = ContactMaterial::Hard;
        let p = Vec3::from_array(from);
        let q = Vec3::from_array(to);
        let delta = q - p;
        let pad = Vec3::splat(radius);
        let mut t = 1_f32;
        let reflection = query == Query::Reflection;
        for b in self.boxes {
            let hit = box_time(
                p,
                delta,
                Vec3::from_array(b.min) - pad,
                Vec3::from_array(b.max) + pad,
            );
            if !reflection || hit > 0. {
                t = t.min(hit);
            }
            if query == Query::Any && t < 1. {
                return (t, material);
            }
        }
        if self.visit_until(p.min(q) - pad, p.max(q) + pad, |part| {
            let hit = part.ray_time(p, delta, pad);
            if hit < t && (!reflection || hit > 0.) {
                t = hit;
                material = part.material;
            }
            query == Query::Any && t < 1.
        }) {
            return (t, material);
        }
        let p = p - Vec3::Z * radius;
        if let Some(terrain) = self.terrain {
            let ground = terrain.clearance(p, delta, t);
            if ground < t {
                if query == Query::Any {
                    return (ground, ContactMaterial::Soft);
                }
                material = ContactMaterial::Soft;
                t = ground;
            }
        }
        if let Some(water) = self.water {
            let surface = water.clearance(p, delta, t);
            if surface < t {
                return (surface, ContactMaterial::Hard);
            }
        } else if self.sea || self.terrain.is_none() {
            if p.z < 0. {
                return (0., ContactMaterial::Hard);
            }
            if p.z + t * delta.z < 0. {
                return (-p.z / delta.z, ContactMaterial::Hard);
            }
        }
        (t, material)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cell, HeightField, Obstacle, WaterCell, WaterField};
    use glam::Quat;

    #[test]
    fn slabs_match_closed_contacts_at_faces_edges_and_corners() {
        let before = 1_f32.next_down();
        let after = 1_f32.next_up();
        let positions = [-2., -after, -1., -before, 0., before, 1., after, 2.];
        let check = |p, delta, hi| {
            let expected = scalar_time(p, delta, -Vec3::ONE, hi);
            let actual = box_time(p, delta, -Vec3::ONE, hi);
            assert_eq!(actual.to_bits(), expected.to_bits(), "{p:?} {delta:?}");
        };
        for x in positions {
            for y in positions {
                for z in [-1., 0., 1.] {
                    let p = Vec3::new(x, y, z);
                    for delta in [
                        Vec3::ZERO,
                        Vec3::X,
                        -Vec3::Y,
                        Vec3::Z,
                        Vec3::new(1., -0., 1.),
                        Vec3::new(-2., 2., -1.),
                        -p,
                        Vec3::new(-after, -before, 1.),
                        Vec3::new(f32::from_bits(1), 1., -1.),
                    ] {
                        check(p, delta, Vec3::ONE);
                    }
                }
            }
        }
        check(-Vec3::X * f32::MAX, Vec3::X, Vec3::X * f32::MAX);
    }

    #[test]
    fn direct_sound_stops_early_and_reflections_keep_the_first_nearest_material()
    -> Result<(), &'static str> {
        let wall =
            Fixture::new([4., 0., 1.], [2.; 3], Quat::IDENTITY.into(), false).ok_or("wall")?;
        let post =
            Fixture::new([2., 0., 1.], [1.; 3], Quat::IDENTITY.into(), true).ok_or("post")?;
        let parts = [
            wall.with_material(ContactMaterial::Glass),
            post.with_material(ContactMaterial::Wood),
            post.with_material(ContactMaterial::Metal),
        ];
        let mut index = Cell::partition(&parts);
        let cells = [index.next().ok_or("root")?, index.next().ok_or("leaf")?];
        for cells in [[].as_slice(), cells.as_slice()] {
            let c = Course {
                parts: &parts,
                cells,
                ..Course::default()
            };
            let start = [0., 0., 1.];
            let end = [6., 0., 1.];
            assert!(!c.blocked(start, [1.5, 0., 1.]));
            assert!(c.blocked(start, [1.5001, 0., 1.]));
            assert_eq!(c.acoustic_ray(start, end), (0.25, ContactMaterial::Wood));
            assert!(c.blocked(post.origin.into(), end));
            assert_eq!(
                c.acoustic_ray(post.origin.into(), end),
                (0.25, ContactMaterial::Glass)
            );
            let mut visits = 0;
            assert!(c.visit_until(start.into(), end.into(), |_| {
                visits += 1;
                true
            }));
            assert_eq!(visits, 1);
        }
        Ok(())
    }

    #[test]
    fn binary_occlusion_agrees_with_clearance_through_water_land_and_solids()
    -> Result<(), &'static str> {
        let sea = [WaterCell {
            depth_m: 0.5,
            amplitude: 0.7,
            ..WaterCell::default()
        }; 4];
        let terrain = HeightField::new(&[-1., 0.55, -0.5, 0.15], 2, 3.).ok_or("land")?;
        let water = WaterField::new(&sea, 2, 3., 0.)
            .ok_or("sea")?
            .with_chop(true);
        let wall = Obstacle {
            min: [0.75, -0.42, 0.25],
            max: [1.25, 0.42, 1.45],
        };
        let rail = Fixture::new(
            [-0.3, 0.2, 0.6],
            [0.12, 1.9, 0.3],
            Quat::from_rotation_z(0.58).into(),
            false,
        )
        .ok_or("rail")?;
        let boxes = [wall];
        let parts = [rail];
        let c = Course {
            boxes: &boxes,
            parts: &parts,
            terrain: Some(terrain),
            water: Some(water),
            ..Course::default()
        }
        .at_time(0.712);
        for p in [
            [0., 0., 1.],
            [-0.9, 0.7, 0.1],
            [0., 0., -0.3],
            [0.5, 0.7, 0.6],
            rail.origin.into(),
        ] {
            for x in [-2., -0.25, 0., 0.75, 1., 1.7] {
                for z in [-0.5, 0., 0.2, 0.63, 1., 2.5] {
                    let q = [x, -0.28, z];
                    assert_eq!(c.blocked(p, q), c.clearance(p, q, 0.) < 1.);
                }
            }
        }
        Ok(())
    }
}
