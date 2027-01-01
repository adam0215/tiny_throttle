//! One catalog backs Studio and the game. A material group is an instanced
//! shape and retains the same authored IDs in depth, lighting and reflection
//! passes. Only scene preparation needs to inspect a compiled pack.
use super::{Shape, Surface, Vertex, profiles::Profiles};
use crate::world::blueprint::Scene;
use frottle_flight::Fixture;
use frottle_workers::assets::{Embedded, MeshView, Pack, Part};
use glam::{Mat3, Quat, Vec3};
use std::sync::LazyLock;

mod carpentry;
mod transport;
pub(in crate::world) use carpentry::{sash, veranda, verge};
pub(in crate::world) use transport::receivers;

pub(in crate::world) struct Model {
    pub(in crate::world) title: &'static str,
    pub(in crate::world) pack: Embedded,
    outline: LazyLock<f32>,
    pub(super) distance: LazyLock<Vec<Option<MeshView<'static>>>>,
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
                    Pack::view(include_bytes!(concat!("../../../art/", $pack, ".fmp")))
                        .unwrap_or_else(|_| unreachable!(concat!("verified ", $pack, " pack")))
                }),
                distance: LazyLock::new(|| super::distance::unpack($id)
                    .unwrap_or_else(|| unreachable!(concat!("distance pack ", $pack)))),
                outline: LazyLock::new(|| $model.pack.outline_error_m()),
            };
            pub(in crate::world) const $id: usize = Order::$title as usize;
        )*
        pub(in crate::world) const CATALOG: &[&Model] = &[$(&$model,)*];
        #[cfg(feature = "native")]
        fn packs() -> impl Iterator<Item = (&'static str, &'static [u8])> {
            [$((
                concat!("art/", $pack, ".fmp"),
                include_bytes!(concat!("../../../art/", $pack, ".fmp")).as_slice(),
            ),)*].into_iter()
        }
    };
}

#[cfg(feature = "native")]
pub(in crate::world) fn verify(
    files: &mut frottle_workers::assets::Manifest,
) -> Result<(), String> {
    let path = "src/world/scans/distance.bin";
    files.add(path, super::distance::data())?;
    for (model, (name, bytes)) in packs().enumerate() {
        files.add(name, bytes)?;
        let pack = Pack::view(bytes).map_err(|why| format!("{name}: {why}"))?;
        let far =
            super::distance::payload(model).ok_or_else(|| format!("{path}: missing {name}"))?;
        pack.distance_meshes(far)
            .map_err(|why| format!("{path} ({name}): {why}"))?;
    }
    Ok(())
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
    PINNSTOL, PINNSTOL_ID, Pinnstol, "pinnstol";
    PALL, PALL_ID, Pall, "pall";
    PENDEL, PENDEL_ID, Pendel, "pendel";
    BRYGGARE, BRYGGARE_ID, Bryggare, "bryggare";
    VATTENKOKARE, VATTENKOKARE_ID, Vattenkokare, "vattenkokare";
    GRYTA, GRYTA_ID, Gryta, "gryta";
    REDSKAP, REDSKAP_ID, Redskap, "redskap";
    KVARNAR, KVARNAR_ID, Kvarnar, "kvarnar";
    BRADOR, BRADOR_ID, Skarbrador, "brador";
    BASILIKA, BASILIKA_ID, Basilika, "basilika";
    FIKA, FIKA_ID, Fika, "fika";
    SERVERING, SERVERING_ID, Servering, "servering";
    DRESSING, DRESSING_ID, Dressing, "dressing";
    HANDDUK, HANDDUK_ID, Handduk, "handduk";
    KOPP, KOPP_ID, Kopp, "kopp";
    BLANDARE, BLANDARE_ID, Blandare, "blandare";
    SKALKOPP, SKALKOPP_ID, Skalkopp, "skalkopp";
    SPISKAPA, SPISKAPA_ID, Spiskapa, "spiskapa";
    SYREN, SYREN_ID, Syren, "syren";
    PELARGON, PELARGON_ID, Pelargon, "pelargon";
    APPLEN, APPLEN_ID, Applen, "applen";
    CITRONER, CITRONER_ID, Citroner, "citroner";
    LJUSSTAKAR, LJUSSTAKAR_ID, Ljusstakar, "ljusstakar";
    DISKMEDEL, DISKMEDEL_ID, Diskmedel, "diskmedel";
    BLOMSTERVAS, BLOMSTERVAS_ID, Blomstervas, "blomstervas";
    GARDIN, GARDIN_ID, Gardin, "gardin";
    LOPARE, LOPARE_ID, Lopare, "lopare";
    HERBARIUM, HERBARIUM_ID, Herbarium, "herbarium";
    KRUS, KRUS_ID, Krus, "krus";
    UGN, UGN_ID, Ugn, "ugn";
    BALE, BALE_ID, Bale, "bale";
    KNAP, KNAP_ID, Knap, "knap";
    TINA, TINA_ID, Hummertina, "tina";
    KRANS, KRANS_ID, Livboj, "krans";
    KOKBOK, KOKBOK_ID, Kokböcker, "kokbok";
    TVATT, TVATT_ID, Gårdstvätt, "tvatt";
    CYKEL, CYKEL_ID, Cykel, "cykel";
    FITTERS, FITTERS_ID, Fitters, "fitters";
}

// From the two post centres in farm/linen.py. Keep wind on the same
// shallow line as the six cloth contacts, including the horizon profile.
pub(in crate::world) const WASH_LINE: Vec3 = Vec3::new(0., 0.10815, 1.46045);

// Six relief views per model fill tiles 0–449. The remaining tiles are
// reserved for buildings and trees. Later models keep their vertex shading.
const PROJECTED: usize = 450 / 6;

pub(super) fn part(model: u16, group: u16) -> Option<&'static Part<MeshView<'static>>> {
    CATALOG
        .get(usize::from(model))?
        .pack
        .parts
        .get(usize::from(group))
}

// A coffee cup stays below a pixel of silhouette error long before a
// boathouse does. Measure the whole object once, keeping the same threshold
// for all its materials. Large scenery retains the existing ranges.
pub(super) fn detail_range(model: u16, group: u16, size: Vec3, width: f32) -> f32 {
    let limit = (width * 9.5).clamp(19., 64.);
    let Some(asset) = CATALOG.get(usize::from(model)) else {
        return limit;
    };
    let Some(part) = asset.pack.parts.get(usize::from(group)) else {
        return limit;
    };
    let scale = (size / Vec3::from_array(part.size)).max_element();
    // At 1440p with a 90 degree vertical FoV the focal length is 720 px.
    // The original half-cell and 0.75 pixel outline budget apply at mid range.
    let focal = scale * (720. / 0.75);
    let interior = Vec3::from_array(asset.pack.size).max_element() * (0.5 / 38.);
    if interior * focal >= limit {
        return limit;
    }
    (interior.max(*asset.outline) * focal).clamp(1.5, limit)
}

// Rims in the source models are measured up from the base. Both levels and
// all material groups use that same pivot, including the thin leaf veins.
fn stem_origin(model: u16) -> Option<f32> {
    let (plant, lip) = match usize::from(model) {
        BASILIKA_ID => (&BASILIKA, 0.118),
        PELARGON_ID => (&PELARGON, 0.134),
        SYREN_ID => (&SYREN, 0.185),
        BLOMSTERVAS_ID => (&BLOMSTERVAS, 0.236),
        _ => return None,
    };
    Some(lip - plant.pack.size[2] * 0.5)
}

pub(super) fn append(profiles: &mut Profiles, model: u16, group: u16, near: bool) {
    append_mesh(
        profiles,
        model,
        group,
        if near { Level::Near } else { Level::Mid },
    );
}

pub(super) enum Level<'a> {
    Near,
    Mid,
    Distant(&'a MeshView<'static>),
}

pub(super) fn append_mesh(profiles: &mut Profiles, model: u16, group: u16, level: Level<'_>) {
    let Some(part) = part(model, group) else {
        unreachable!("registered material group")
    };
    let center = Vec3::from_array(part.center);
    let size = Vec3::from_array(part.size);
    let full = CATALOG
        .get(usize::from(model))
        .map(|m| Vec3::from_array(m.pack.size))
        .unwrap_or_else(|| unreachable!("registered model"));
    let stem = stem_origin(model);
    // The angled desk lamp sits less than a metre above the drawings.
    // Resolve its small pool on the receiving vertices, in model space.
    // The electric volume handles spill at the scale of the workshop.
    let task = if usize::from(model) == FITTERS_ID {
        FITTERS
            .pack
            .parts
            .iter()
            .find(|p| p.paint[3] == 2.)
            .map(|p| Vec3::from_array(p.center))
    } else {
        None
    };

    let (mesh, near, transfer) = match level {
        Level::Near => (&part.near, true, false),
        Level::Mid => (&part.far, false, false),
        Level::Distant(mesh) => (mesh, false, true),
    };
    let base =
        u16::try_from(profiles.vertices.len()).unwrap_or_else(|_| unreachable!("local profile"));
    profiles.vertices.extend(mesh.vertices().map(|v| {
        let local = (Vec3::from_array(v.point) - center) / size;
        // The shared vertex shader applies the inverse-transpose of the
        // unit profile's transform. Undo this normalization for normals.
        let normal = (Vec3::from_array(v.normal) * size).normalize();
        let mut vertex = Vertex::new(local, normal);
        // The 918 mm beech top masks the drawers and lower shelf.
        if let Some(bulb) = task
            && v.point[2] + FITTERS.pack.size[2] * 0.5 > 0.914
        {
            let r = bulb - Vec3::from_array(v.point);
            let l = r.normalize_or_zero();
            let axis = Vec3::new(0.46, 0.209, 1.).normalize();
            let cone = ((l.dot(axis) - 0.59) * 2.85).clamp(0., 1.);
            let cosine = l.dot(Vec3::from_array(v.normal)).max(0.);
            vertex.bevel[0] = 0.46 * cosine * cone * cone / (0.17 + r.length_squared());
            vertex.bevel[2] = 15.;
        }
        if let Some(origin) = stem {
            // Free length squared keeps both position and slope fixed at
            // the lip. Tag 12 in the unused UV lane enables the kitchen jet.
            let free = v.point[2] - origin;
            if free > 0.0001 {
                vertex.bevel[0] = (0.66 * free * free).min(0.055);
                vertex.bevel[2] = 12.;
            }
        }
        if usize::from(model) == BALE_ID {
            // Both finishes wrap one spindle. Keep their authored metres
            // through all levels, including the unprojected distant mesh.
            vertex.bevel[0] = v.point[0];
            vertex.bevel[1] = v.point[1];
            vertex.bevel[2] = 13.;
        } else if usize::from(model) == TVATT_ID && part.paint[3] == 24. {
            let p = WASH_LINE + Vec3::from_array(v.point);
            vertex.bevel[0] = p.x;
            vertex.bevel[1] = (2.15 + 0.01375 * p.x * p.x - p.z).max(0.);
            vertex.bevel[2] = 14.;
        } else if transfer && usize::from(model) < PROJECTED && vertex.bevel[2] != 12. {
            // The three free bevel lanes address one of six object-space
            // projections independently per vertex. Keep the stem wind tag.
            let n = Vec3::from_array(v.normal);
            let p = Vec3::from_array(v.point) / full + 0.5;
            let (axis, uvw, sign) = if n.x.abs() >= n.y.abs().max(n.z.abs()) {
                (0, Vec3::new(p.y, p.z, p.x), n.x)
            } else if n.y.abs() >= n.z.abs() {
                (2, Vec3::new(p.z, p.x, p.y), n.y)
            } else {
                (4, p, n.z)
            };
            let tile = model * 6 + axis + u16::from(sign < 0.);
            let height = if sign < 0. { 1. - uvw.z } else { uvw.z };
            vertex.bevel = [
                uvw.x,
                uvw.y,
                32. + 2. * f32::from(tile) + height.clamp(0., 1.),
                0.,
            ];
        }
        vertex.bevel[3] = if near {
            2. + v.ambient
        } else {
            -2. - v.ambient
        };
        vertex
    }));
    profiles
        .indices
        .extend(mesh.triangles().flatten().map(|id| base + id));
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
            shape: Shape::Imported(id, number),
        });
    }
    for shape in supports(&model.pack, center, rot, scale, [0.; 4]) {
        let Some(fixture) = Fixture::new(
            shape.center.into(),
            shape.size.into(),
            shape.rotation.into(),
            shape.uses_round_proxy(),
        ) else {
            unreachable!("validated model proxy");
        };
        scene.fixtures.push(fixture);
    }
}

pub(super) fn supports(
    pack: &Pack<MeshView<'_>>,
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
    fn small_parts_share_a_subpixel_switch_in_world_metres() {
        for id in [KOPP_ID, BRYGGARE_ID, BLANDARE_ID, PELARGON_ID] {
            let model = CATALOG.get(id).unwrap_or_else(|| unreachable!());
            let error = model.pack.outline_error_m();
            let mut distance = None::<f32>;
            for (group, part) in (0u16..).zip(&model.pack.parts) {
                let size = Vec3::from_array(part.size);
                let m = u16::try_from(id).unwrap_or_default();
                let d = detail_range(m, group, size, size.max_element());
                assert!((1.5..19.).contains(&d) && 720. * error / d <= 0.751);
                assert_eq!(*distance.get_or_insert(d), d);
                let larger = detail_range(m, group, size * 2., size.max_element() * 2.);
                assert!(larger >= d && 1440. * error / larger <= 0.8);
            }
        }
    }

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
    fn harbour_trim_uses_distant_geometry_without_consuming_atlas_tiles() {
        assert_eq!(BALE_ID, PROJECTED);
        for id in [KNAP_ID, TINA_ID, KRANS_ID] {
            let model = CATALOG.get(id).unwrap_or_else(|| unreachable!());
            assert!(model.pack.proxies.is_empty());
            let mut triangles = 0;
            for (group, level) in (0u16..).zip(model.distance.iter()) {
                let mesh = level
                    .as_ref()
                    .unwrap_or_else(|| unreachable!("missing harbour profile"));
                let mut profile = Profiles::default();
                append_mesh(
                    &mut profile,
                    u16::try_from(id).unwrap_or_else(|_| unreachable!()),
                    group,
                    Level::Distant(mesh),
                );
                triangles += mesh.triangles().len();
                assert!(
                    profile
                        .vertices
                        .iter()
                        .all(|v| v.bevel[2] == 0. && v.bevel[3] <= -2.)
                );
            }
            assert!(triangles > 0 && triangles < 450);
        }
    }

    #[test]
    fn bale_keeps_one_winding_frame_and_baked_shading_at_all_distances() {
        let id = u16::try_from(BALE_ID).unwrap_or_else(|_| unreachable!());
        assert_eq!(BALE.pack.parts.len(), 2);
        assert_eq!(BALE.pack.proxies.len(), 1);
        let mut budget = 0;
        for ((group, part), horizon) in (0u16..).zip(&BALE.pack.parts).zip(BALE.distance.iter()) {
            assert_eq!(part.paint[3], 27.);
            let horizon = horizon
                .as_ref()
                .unwrap_or_else(|| unreachable!("missing bale profile"));
            budget += horizon.triangles().len();
            for (level, mesh) in [
                (Level::Near, &part.near),
                (Level::Mid, &part.far),
                (Level::Distant(horizon), horizon),
            ] {
                let mut profile = Profiles::default();
                let sign = if matches!(level, Level::Near) {
                    1.
                } else {
                    -1.
                };
                append_mesh(&mut profile, id, group, level);
                assert_eq!(profile.vertices.len(), mesh.vertices().len());
                for (vertex, source) in profile.vertices.iter().zip(mesh.vertices()) {
                    let [x, y, _] = source.point;
                    assert_eq!(vertex.bevel, [x, y, 13., sign * (2. + source.ambient)]);
                }
            }
        }
        assert!(budget <= 256);
    }

    #[test]
    fn linen_tracks_the_rope_with_rigid_clips_at_all_distances() {
        assert_eq!(TVATT.pack.proxies.len(), 6);
        let id = u16::try_from(TVATT_ID).unwrap_or_else(|_| unreachable!());
        for ((group, part), horizon) in (0u16..).zip(&TVATT.pack.parts).zip(TVATT.distance.iter()) {
            let horizon = horizon.as_ref().unwrap_or(&part.far);
            let size = Vec3::from_array(part.size);
            let range = detail_range(id, group, size, size.max_element());
            for level in [Level::Near, Level::Mid, Level::Distant(horizon)] {
                // A suspended hem is subpixel at the changeover. Limit its
                // separation from the line to one pixel at 720 px focal.
                let tolerance = match level {
                    Level::Near => 0.001,
                    Level::Mid => range / 720.,
                    Level::Distant(_) => range * 1.95 / 720.,
                };
                let mut profile = Profiles::default();
                append_mesh(&mut profile, id, group, level);
                let mut pinned = false;
                let mut free = false;
                for v in &profile.vertices {
                    let [x, drop, tag, _] = v.bevel;
                    if part.paint[3] == 24. {
                        assert_eq!(tag, 14.);
                        assert!(x.abs() < 3.8 && (0.0..1.73).contains(&drop));
                        pinned |= drop < tolerance;
                        free |= drop > 0.34;
                    } else {
                        assert_eq!([x, drop, tag], [0.; 3]);
                    }
                }
                if part.paint[3] == 24. {
                    assert!(pinned && free, "fabric {group} must reach the line");
                }
            }
        }
    }

    #[test]
    fn flower_tips_bend_from_the_rim_at_both_detail_levels() {
        for (id, model, rim) in [
            (BASILIKA_ID, &BASILIKA, 0.118),
            (PELARGON_ID, &PELARGON, 0.134),
            (SYREN_ID, &SYREN, 0.185),
            (BLOMSTERVAS_ID, &BLOMSTERVAS, 0.236),
            (CITRONER_ID, &CITRONER, f32::INFINITY),
            (BRYGGARE_ID, &BRYGGARE, f32::INFINITY),
        ] {
            let id = u16::try_from(id).unwrap_or_else(|_| unreachable!());
            for near in [true, false] {
                let mut largest = 0_f32;
                let mut fixed = 0;
                for (group, part) in (0u16..).zip(&model.pack.parts) {
                    let mut profile = Profiles::default();
                    append(&mut profile, id, group, near);
                    for v in profile.vertices {
                        let z = v.position[2] * part.size[2]
                            + part.center[2]
                            + model.pack.size[2] * 0.5;
                        if z <= rim {
                            assert_eq!((v.bevel[0], v.bevel[2]), (0., 0.));
                            fixed += 1;
                        } else if z > rim + 0.001 {
                            assert_eq!(v.bevel[2], 12.);
                            assert!(v.bevel[0] > 0.);
                        }
                        if v.bevel[2] == 12. {
                            largest = largest.max(v.bevel[0]);
                        }
                    }
                }
                assert!(fixed > 0);
                assert_eq!(largest > 0.01, rim.is_finite());
            }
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
        // A clear windscreen must keep a closed contact from both sides,
        // including the central panes between the narrow uprights.
        let panes = TRACTOR
            .pack
            .parts
            .iter()
            .find(|part| matches!(part.paint, [_, _, _, 29.]))
            .unwrap_or_else(|| unreachable!("missing tractor glazing"));
        assert!(panes.near.triangles().len() >= 8 && panes.far.triangles().len() > 0);
        let scene = Scene::at(Place::Appelbacken);
        let site = Site::build(&scene);
        let course = site.course(&scene.obstacles);
        let t = course.clearance([7., -16.5, 29.], [7., -16.5, 24.], 0.);
        assert!((0.41..0.49).contains(&t), "{t}");
        for side in [-1., 1.] {
            let t = course.clearance([7.3 + side * 2.4, -16.8, 26.1], [7.3, -16.8, 26.1], 0.02);
            assert!((0.60..0.72).contains(&t), "{side} has entry at {t}");
        }
    }
}
