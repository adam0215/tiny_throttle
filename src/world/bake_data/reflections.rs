//! The first six probes remain fully editable. Fill uncovered areas with
//! a deterministic set of captures drawn from glossy surface clusters.
use super::Volume;
use crate::world::{Place, mesh::Surface};
use glam::{IVec3, Vec3, vec3};
use std::collections::BTreeMap;

pub(in crate::world) const MANUAL: usize = 6;
pub(in crate::world) const LIMIT: usize = 12;

pub(in crate::world) struct Reflections {
    pub place: Place,
    pub volume: Volume,
    pub auto: Vec<Vec3>,
}

#[derive(Default)]
struct Candidates {
    area: f32,
    center: Vec3,
}

impl Place {
    /// Half dimensions in metres for manual edits in Studio.
    pub fn probe_half_extents(self, id: usize, scale: f32) -> Vec3 {
        let half = match self {
            Self::Blueprint => return crate::world::probe_half_extents(id, scale),
            Self::Varvet => match id {
                1..=3 => vec3(19., 20., 16.),
                4 => vec3(39., 12., 10.),
                _ => vec3(32., 22., 14.),
            },
            Self::Appelbacken => match id {
                1 | 2 => vec3(11., 8., 3.13),
                5 => vec3(14., 21., 7.),
                _ => vec3(26., 19., 14.),
            },
            // Stop the low capture at the two ends of the aisle and keep
            // the sink reflection on the window side of the island.
            Self::Koket => match id {
                0 => vec3(2.78, 2.27, 1.77),
                1 => vec3(2.86, 2.34, 1.86),
                2 => vec3(1.64, 1.65, 1.41),
                3 => vec3(2.23, 2.29, 1.76),
                4 => vec3(2.66, 2.26, 1.87),
                _ => vec3(1.46, 1.94, 1.76),
            },
            Self::Skaret => match id {
                1 => vec3(13., 6., 1.16),
                2 => vec3(26., 15., 12.),
                _ => vec3(22., 20., 13.),
            },
        };
        half * scale
    }
}

impl Reflections {
    pub(in crate::world) fn plan(place: Place, surfaces: &[Surface]) -> Self {
        let volume = Volume::new(place);
        let mut plan = Self {
            place,
            volume,
            auto: Vec::new(),
        };
        if place == Place::Blueprint {
            return plan;
        }
        let seed = place.probes();
        let mut bins = BTreeMap::<[i32; 3], Candidates>::new();
        // Cluster by exposed surface area, not by the number of rivets in
        // the object. A single gate should not absorb the entire budget.
        let cell = vec3(18., 18., 9.);
        for surface in surfaces {
            let at = surface.center;
            let size = surface.size;
            let tag = surface.paint[3];
            let weight = match tag {
                15. | 29. => 3.25,
                3. | 5. | 10. | 19. => 1.4,
                6. | 17. | 18. | 20. | 23. | 26. | 28. => 0.48,
                _ => 0.,
            };
            let area = (size.x * size.y + size.x * size.z + size.y * size.z).min(36.) * weight;
            if area < 0.24 || size.max_element() > 56. {
                continue;
            }
            let key = (at / cell).floor().as_ivec3().to_array();
            let b = bins.entry(key).or_default();
            b.area += area;
            b.center += at * area;
        }
        let mut ranked = bins.into_iter().collect::<Vec<_>>();
        ranked.sort_by(|(_, a), (_, b)| b.area.total_cmp(&a.area));
        let ranges = plan.satellite_extent();
        for (key, b) in ranked {
            if plan.auto.len() >= LIMIT - MANUAL || b.area < 5. {
                break;
            }
            let center = b.center / b.area;
            let mid = (IVec3::from_array(key).as_vec3() + 0.5) * cell;
            // Shift away from the centroid if it is inside a wall. The
            // capture origin needs room for its near clip plane on all axes.
            let directions = [Vec3::ZERO, Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z];
            let proposal = center.lerp(mid, 0.44);
            for direction in directions {
                let mut at = proposal + direction * 4.25;
                at.z = at.z.max(place.ground(at.x, at.y).max(0.) + 1.6);
                if (at - volume.origin).min_element() < 0.
                    || (at - volume.origin).cmpge(volume.extent()).any()
                {
                    continue;
                }
                let manual = seed.iter().enumerate().any(|(i, &[x, y, z, scale])| {
                    let distance = (at - vec3(x, y, z)).abs() / place.probe_half_extents(i, scale);
                    distance.max_element() < 1.09
                });
                if manual
                    || plan
                        .auto
                        .iter()
                        .any(|p| ((*p - at).abs() / ranges).max_element() < 1.24)
                {
                    continue;
                }
                let buried = surfaces.iter().any(|s| {
                    let local = s.rotation.conjugate() * (at - s.center);
                    (local.abs() - s.size * 0.5).max_element() < 0.42
                });
                if !buried {
                    plan.auto.push(at);
                    break;
                }
            }
        }
        plan
    }

    pub(in crate::world) fn satellite_extent(&self) -> Vec3 {
        match self.place {
            Place::Varvet => vec3(24., 20., 13.),
            Place::Appelbacken => vec3(28., 24., 15.),
            Place::Koket => vec3(2.4, 1.8, 1.5),
            Place::Skaret => vec3(18., 15., 9.),
            Place::Blueprint => Vec3::ZERO,
        }
    }

    pub(in crate::world) fn list<'a>(
        &'a self,
        probes: [[f32; 4]; MANUAL],
    ) -> impl Iterator<Item = (Vec3, Vec3)> + 'a {
        let manual = probes
            .into_iter()
            .enumerate()
            .map(|(i, [x, y, z, s])| (vec3(x, y, z), self.place.probe_half_extents(i, s)));
        manual.chain(self.auto.iter().map(|&at| (at, self.satellite_extent())))
    }
}
