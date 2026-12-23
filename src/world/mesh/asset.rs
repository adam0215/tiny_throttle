//! One catalog backs Studio and the game. A material group is an instanced
//! shape and retains the same authored IDs in depth, lighting and reflection
//! passes. Only scene preparation needs to inspect a compiled pack.
use super::{Shape, Surface, Vertex, profiles::Profiles};
use crate::world::blueprint::Scene;
use frottle_flight::Fixture;
use frottle_workers::assets::{Embedded, Pack, Part};
use glam::{Mat3, Quat, Vec3};

mod carpentry;
mod transport;
pub(in crate::world) use carpentry::{sash, veranda, verge};
pub(in crate::world) use transport::receivers;

pub(in crate::world) struct Model {
    pub(in crate::world) title: &'static str,
    pub(in crate::world) pack: Embedded,
}

// Save files store the catalogue order. Append entries to preserve references
// to the same meshes in existing scenes.
macro_rules! catalog {
    ($($model:ident, $id:ident, $title:ident, $pack:literal;)*) => {
        enum Order { $($title,)* }
        $(
            pub(in crate::world) static $model: Model = Model {
                title: stringify!($title),
                pack: Embedded::new(|| {
                    Pack::decode(include_bytes!(concat!("../../../art/", $pack, ".fmp")))
                        .unwrap_or_else(|_| unreachable!(concat!("verified ", $pack, " pack")))
                }),
            };
            pub(in crate::world) const $id: usize = Order::$title as usize;
        )*
        pub(in crate::world) const CATALOG: &[&Model] = &[$(&$model,)*];
    };
}

catalog! {
    TRACTOR, TRACTOR_ID, Tractor, "tractor";
    TUGBOAT, TUGBOAT_ID, Tugboat, "workboat";
    HOIST, HOIST_ID, Hoist, "hoist";
    PLATES, PLATES_ID, Plates, "plates";
    SLING, SLING_ID, Sling, "sling";
    LAUNCH, LAUNCH_ID, Launch, "launch";
    FORKLIFT, FORKLIFT_ID, Forklift, "forklift";
    CONTAINER, CONTAINER_ID, Container, "container";
    REEL, REEL_ID, Reel, "reel";
    FISKARE, FISKARE_ID, Fiskare, "fiskare";
    SNIPA, SNIPA_ID, Snipa, "snipa";
    SEGLARE, SEGLARE_ID, Seglare, "seglare";
    SASH, SASH_ID, Sash, "sash";
    VERANDA, VERANDA_ID, Veranda, "veranda";
    VERGE, VERGE_ID, Verge, "verge";
    RIB, RIB_ID, Rib, "rib";
    PORTAL, PORTAL_ID, Portal, "portal";
    CABIN, CABIN_ID, Cabin, "cabin";
    BOGIE, BOGIE_ID, Bogie, "bogie";
    ESTATE, ESTATE_ID, Estate, "estate";
    CHAPEL, CHAPEL_ID, Chapel, "chapel";
    PARASOL, PARASOL_ID, Parasol, "parasol";
    PAVILION, PAVILION_ID, Pavilion, "pavilion";
    CUPOLA, CUPOLA_ID, Cupola, "cupola";
    HAYLIFT, HAYLIFT_ID, Haylift, "haylift";
    PORT, PORT_ID, Port, "port";
    VINDSKIVA, VINDSKIVA_ID, Vindskiva, "vindskiva";
    GIRDER, GIRDER_ID, Girder, "girder";
    STANCHION, STANCHION_ID, Stanchion, "stanchion";
    FANLIGHT, FANLIGHT_ID, Fanlight, "fanlight";
    MACHINERY, MACHINERY_ID, Machinery, "enginehouse";
    TIMING, TIMING_ID, Timing, "timing";
    FYR, FYR_ID, Fyr, "fyr";
    KUMMEL, KUMMEL_ID, Kummel, "kummel";
    BASTU, BASTU_ID, Bastu, "bastu";
    BADHUS, BADHUS_ID, Badhus, "badhus";
    HOPPTORN, HOPPTORN_ID, Hopptorn, "hopptorn";
    KIOSK, KIOSK_ID, Kiosk, "kiosk";
    SLIP, SLIP_ID, Slip, "slip";
    BANK, BANK_ID, Parksoffa, "bank";
    BORD, BORD_ID, Kafebord, "bord";
    LYKTA, LYKTA_ID, Lykta, "lykta";
    WELDER, WELDER_ID, Welder, "welder";
    WINCH, WINCH_ID, Winch, "winch";
    HANDEL, HANDEL_ID, Skeppshandel, "handel";
    SUNARCH, SUNARCH_ID, Sunarch, "sunarch";
    PUMPHOUSE, PUMPHOUSE_ID, Pumphouse, "pumphouse";
}

pub(super) fn part(model: u16, group: u16) -> Option<&'static Part> {
    CATALOG
        .get(usize::from(model))?
        .pack
        .parts
        .get(usize::from(group))
}

pub(super) fn append(profiles: &mut Profiles, model: u16, group: u16, near: bool) {
    let Some(part) = part(model, group) else {
        unreachable!("registered material group")
    };
    let center = Vec3::from_array(part.center);
    let size = Vec3::from_array(part.size);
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

/// Place the bottom centre of the compiled bounds on a physical support.
/// Return the scaled dimensions for cables, contacts and stacked parts.
pub(in crate::world) fn on_base(
    scene: &mut Scene,
    id: usize,
    base: Vec3,
    scale: Vec3,
    rotation: Quat,
) -> Vec3 {
    let Some(model) = CATALOG.get(id) else {
        unreachable!("registered scenery asset");
    };
    let size = Vec3::from_array(model.pack.size) * scale;
    let centre = base + rotation * Vec3::Z * (size.z * 0.5);
    place(scene, id, centre, size, rotation);
    size
}

pub(in crate::world) fn place(scene: &mut Scene, id: usize, center: Vec3, size: Vec3, rot: Quat) {
    variant(scene, id, center, size, rot, None);
}

/// Models with a paint scheme put their main finish first in the source.
/// A batch can vary that one finish while reusing geometry, trim and proxies.
pub(in crate::world) fn variant(
    scene: &mut Scene,
    id: usize,
    center: Vec3,
    size: Vec3,
    rot: Quat,
    finish: Option<[f32; 4]>,
) {
    let Some(model) = CATALOG.get(id) else {
        return;
    };
    let scale = size / Vec3::from_array(model.pack.size);
    let id = u16::try_from(id).unwrap_or_else(|_| unreachable!("catalog capacity"));
    for (part, number) in model.pack.parts.iter().zip(0_u16..) {
        let origin = Vec3::from_array(part.center);
        let span = Vec3::from_array(part.size);
        scene.batch.add(Surface {
            center: center + rot * (scale * origin),
            size: span * scale,
            rotation: rot,
            paint: if number == 0 {
                finish.unwrap_or(part.paint)
            } else {
                part.paint
            },
            // Non-rectangular profiles sample the adaptive volume rather
            // than projecting a six-face lightmap onto a curved mesh.
            cylinder: true,
            shape: Shape::Imported(id, number),
        });
    }
    for shape in supports(&model.pack, center, rot, scale, [0.; 4]) {
        let Some(fixture) = Fixture::new(
            shape.center.into(),
            shape.size.into(),
            shape.rotation.into(),
            shape.cylinder,
        ) else {
            unreachable!("validated model proxy");
        };
        scene.fixtures.push(fixture);
    }
}

fn supports(
    pack: &Pack,
    center: Vec3,
    rot: Quat,
    scale: Vec3,
    paint: [f32; 4],
) -> impl Iterator<Item = Surface> {
    pack.proxies.iter().map(move |proxy| {
        let [x, y, z] = proxy.axes.map(|v| Vec3::from_array(v) * scale);
        let right = x.normalize();
        let up = x.cross(y).normalize();
        let basis = Mat3::from_cols(right, up.cross(right), up);
        Surface {
            center: center + rot * (scale * Vec3::from_array(proxy.center)),
            size: Vec3::from_array(proxy.size) * Vec3::new(x.length(), y.length(), z.length()),
            rotation: rot * Quat::from_mat3(&basis).normalize(),
            paint,
            cylinder: proxy.round,
            shape: if proxy.round {
                Shape::Cylinder
            } else {
                Shape::Block
            },
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blueprint::{Place, Site, editor};
    use std::collections::BTreeSet;

    #[test]
    fn finish_variants_share_meshes_trim_and_physical_dimensions() {
        let replacement = [0.71, 0.226, 0.074, 19.];
        for id in [CONTAINER_ID, REEL_ID] {
            let make = |finish| {
                let mut s = Scene::default();
                variant(
                    &mut s,
                    id,
                    Vec3::new(54., 3., 7.),
                    Vec3::new(6.058, 2.438, 2.591),
                    Quat::from_rotation_z(-0.312),
                    finish,
                );
                s
            };
            let original = make(None);
            let repainted = make(Some(replacement));
            let surfaces = original.batch.surfaces().zip(repainted.batch.surfaces());
            for (i, (a, b)) in surfaces.enumerate() {
                assert!(a.shape == b.shape);
                assert_eq!((a.center, a.size), (b.center, b.size));
                assert_eq!(b.paint, if i == 0 { replacement } else { a.paint });
            }
            assert!(
                original
                    .fixtures
                    .iter()
                    .map(Fixture::pose)
                    .eq(repainted.fixtures.iter().map(Fixture::pose))
            );
        }
    }

    #[test]
    fn cached_group_frames_enclose_both_levels_for_the_whole_catalog() {
        let mut scene = Scene::default();
        for (id, model) in CATALOG.iter().enumerate() {
            let at = Vec3::new(0., 0., 7.);
            let size = on_base(&mut scene, id, at, Vec3::ONE, Quat::IDENTITY);
            assert_eq!(size, Vec3::from_array(model.pack.size));
        }
        let keys: BTreeSet<_> = scene.batch.surfaces().map(|s| s.shape).collect();
        assert_eq!(
            keys.len(),
            CATALOG
                .iter()
                .map(|model| model.pack.parts.len())
                .sum::<usize>()
        );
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
    }

    #[test]
    fn rotated_plate_packs_rest_on_the_floor_and_leave_the_gaps_open() {
        let mut scene = Scene::default();
        let base = Vec3::new(-8., 7., 2.);
        let rot = Quat::from_rotation_z(-0.74);
        let size = on_base(&mut scene, PLATES_ID, base, Vec3::ONE, rot);
        for f in &scene.fixtures {
            let bounds = f.bounds();
            assert!(bounds.min[2] >= base.z - 1e-4);
            assert!(bounds.max[2] <= base.z + size.z + 1e-4);
        }
        let site = Site::build(&scene);
        let course = site.course(&scene.obstacles);
        // Cross the open area between the bearers. Ten centimetres above
        // the floor clears the timbers at midspan, thirty meets a plate.
        for (height, clear) in [(0.1, true), (0.3, false), (1.33, true)] {
            let p = |y| (base + rot * Vec3::new(0., y, height)).to_array();
            assert_eq!(course.clearance(p(-2.7), p(2.7), 0.02) == 1., clear);
        }
    }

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
