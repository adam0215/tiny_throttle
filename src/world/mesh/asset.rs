//! One catalog backs Studio and the game. A material group is an instanced
//! shape and retains the same authored IDs in depth, lighting and reflection
//! passes. Only scene preparation needs to inspect a compiled pack.
use super::{Shape, Surface, Vertex, profiles::Profiles};
use crate::world::blueprint::Scene;
use frottle_flight::Fixture;
use frottle_workers::assets::{Embedded, Pack, Part};
use glam::{Mat3, Quat, Vec3};

pub(in crate::world) struct Model {
    pub(in crate::world) title: &'static str,
    pub(in crate::world) pack: Embedded,
}

pub(in crate::world) static TRACTOR: Model = Model {
    title: "Tractor",
    pack: Embedded::new(|| {
        Pack::decode(include_bytes!("../../../art/tractor.fmp"))
            .unwrap_or_else(|_| unreachable!("verified tractor pack"))
    }),
};

pub(in crate::world) const TRACTOR_ID: usize = 0;

pub(in crate::world) static TUGBOAT: Model = Model {
    title: "Tugboat",
    pack: Embedded::new(|| {
        Pack::decode(include_bytes!("../../../art/workboat.fmp"))
            .unwrap_or_else(|_| unreachable!("verified tugboat pack"))
    }),
};

pub(in crate::world) const TUGBOAT_ID: usize = 1;
pub(in crate::world) const CATALOG: &[&Model] = &[&TRACTOR, &TUGBOAT];

pub(super) fn part(model: u16, group: u16) -> Option<&'static Part> {
    CATALOG
        .get(usize::from(model))?
        .pack
        .parts
        .get(usize::from(group))
}

fn bounds(part: &Part) -> (Vec3, Vec3) {
    let (lo, hi) = part.near.vertices.iter().chain(&part.far.vertices).fold(
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
        |(lo, hi), v| {
            let p = Vec3::from_array(v.point);
            (lo.min(p), hi.max(p))
        },
    );
    ((lo + hi) * 0.5, (hi - lo).max(Vec3::splat(0.001)))
}

pub(super) fn append(profiles: &mut Profiles, model: u16, group: u16, near: bool) {
    let Some(part) = part(model, group) else {
        unreachable!("registered material group")
    };
    let (center, size) = bounds(part);
    let mesh = if near { &part.near } else { &part.far };
    let base =
        u16::try_from(profiles.vertices.len()).unwrap_or_else(|_| unreachable!("local profile"));
    profiles.vertices.extend(mesh.vertices.iter().map(|v| {
        let local = (Vec3::from_array(v.point) - center) / size;
        // The shared vertex shader applies the inverse-transpose of the
        // unit profile's transform. Undo this normalization for normals.
        let normal = (Vec3::from_array(v.normal) * size).normalize();
        let mut vertex = Vertex::new(local, normal);
        vertex.bevel[3] = if near {
            2. + v.ambient
        } else {
            -2. - v.ambient
        };
        vertex
    }));
    profiles
        .indices
        .extend(mesh.triangles.iter().flatten().map(|&id| base + id));
}

pub(in crate::world) fn place(scene: &mut Scene, id: usize, center: Vec3, size: Vec3, rot: Quat) {
    let Some(model) = CATALOG.get(id) else {
        return;
    };
    let scale = size / Vec3::from_array(model.pack.size);
    let id = u16::try_from(id).unwrap_or_else(|_| unreachable!("catalog capacity"));
    for (part, number) in model.pack.parts.iter().zip(0_u16..) {
        let (origin, span) = bounds(part);
        scene.batch.add(Surface {
            center: center + rot * (scale * origin),
            size: span * scale,
            rotation: rot,
            paint: part.paint,
            // Non-rectangular profiles sample the adaptive volume rather
            // than projecting a six-face lightmap onto a curved mesh.
            cylinder: true,
            shape: Shape::Imported(id, number),
        });
    }
    for proxy in &model.pack.proxies {
        let c = center + rot * (scale * Vec3::from_array(proxy.center));
        let [x, y, z] = proxy.axes.map(|v| Vec3::from_array(v) * scale);
        let right = x.normalize();
        let up = x.cross(y).normalize();
        let rotation =
            rot * Quat::from_mat3(&Mat3::from_cols(right, up.cross(right), up)).normalize();
        let span = Vec3::from_array(proxy.size) * Vec3::new(x.length(), y.length(), z.length());
        let Some(fixture) = Fixture::new(c.into(), span.into(), rotation.into(), proxy.round)
        else {
            unreachable!("validated model proxy");
        };
        scene.fixtures.push(fixture);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blueprint::{Place, Site, editor};
    use std::collections::BTreeSet;

    #[test]
    fn studio_reuses_meshes_and_moves_contact_shapes_with_each_copy() -> Result<(), &'static str> {
        let kind = editor::kind("Tractor").ok_or("palette")?;
        let (_, [w, d, h]) = editor::preset(kind);
        let mut scene = Scene::default();
        scene.place(&[
            editor::Object {
                kind,
                bounds: [0., 0., h * 0.5, w, d, h],
                yaw: 0.,
            },
            editor::Object {
                kind,
                bounds: [10., 0., h * 0.5, w, d, h],
                yaw: 90.,
            },
        ]);
        assert_eq!(scene.fixtures.len(), 2 * TRACTOR.pack.proxies.len());
        let keys: BTreeSet<_> = scene.batch.surfaces().map(|s| s.shape).collect();
        assert_eq!(keys.len(), TRACTOR.pack.parts.len());
        for key in keys {
            for near in [true, false] {
                let mut local = Profiles::default();
                local.profile(key, near);
                assert!(local.vertices.iter().all(|v| {
                    let p = Vec3::from_array(v.position);
                    let n = Vec3::from_array(v.normal);
                    p.abs().max_element() < 0.50001
                        && n.is_normalized()
                        && v.bevel[3].is_sign_positive() == near
                        && (2.59..=3.).contains(&v.bevel[3].abs())
                }));
                assert!(
                    local
                        .indices
                        .iter()
                        .all(|&id| usize::from(id) < local.vertices.len())
                );
            }
        }
        let site = Site::build(&scene);
        let course = site.course(&scene.obstacles);
        // From the side the cab is narrow, from the rear it extends over
        // the axle. Neither collision proxy is one large model-sized box.
        let side = course.clearance([-4., -0.8, 2.1], [0., -0.8, 2.1], 0.);
        let back = course.clearance([14., 0., 2.1], [10., 0., 2.1], 0.);
        assert!((0.79..0.86).contains(&side), "{side}");
        assert!((0.56..0.63).contains(&back), "{back}");
        assert_eq!(course.clearance([-4., 0., 0.15], [4., 0., 0.15], 0.), 1.);
        Ok(())
    }

    #[test]
    fn tractor_in_the_farmyard_has_a_solid_cab() {
        let scene = Scene::at(Place::Appelbacken);
        let site = Site::build(&scene);
        let course = site.course(&scene.obstacles);
        let t = course.clearance([7., -16.5, 29.], [7., -16.5, 24.], 0.);
        assert!((0.41..0.49).contains(&t), "{t}");
    }
}
