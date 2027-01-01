//! Camera-only levels. Neither the shadow caster nor the planar silhouette
//! may rotate with the eye. Both retain their original mesh ranges.
use super::{
    Instance, Part, Shape, Surface, asset,
    profiles::{self, Profiles},
};
use frottle_workers::assets::MeshView;
use glam::Vec3;

pub(super) fn data() -> &'static [u8] {
    include_bytes!("../scans/distance.bin")
}

pub(super) fn payload(model: usize) -> Option<&'static [u8]> {
    let offsets = data().get(4 * model..)?.first_chunk::<8>()?;
    let (a, b) = offsets.split_first_chunk::<4>()?;
    let start = u32::from_le_bytes(*a) as usize;
    let end = u32::from_le_bytes(b.try_into().ok()?) as usize;
    data().get(start..end)
}

pub(super) fn unpack(model: usize) -> Option<Vec<Option<MeshView<'static>>>> {
    asset::CATALOG
        .get(model)?
        .pack
        .distance_meshes(payload(model)?)
        .ok()
}

// Matching the tile order in scripts/pack-distance. Only complete buildings
// are eligible. Movable fixtures and individual Studio materials stay meshes.
const BUILDINGS: [usize; 5] = [
    asset::HANDEL_ID,
    asset::BASTU_ID,
    asset::BADHUS_ID,
    asset::KIOSK_ID,
    asset::MACHINERY_ID,
];

pub(super) fn building(run: &[Surface]) -> Option<(usize, Part<Instance>)> {
    let first = *run.first()?;
    let Shape::Imported(model, 0) = first.shape else {
        return None;
    };
    let slot = BUILDINGS.iter().position(|&n| n == usize::from(model))?;
    let pack = &asset::CATALOG.get(usize::from(model))?.pack;
    let first_part = pack.parts.first()?;
    let scale = first.size / Vec3::from_array(first_part.size);
    let center = first.center - first.rotation * (scale * Vec3::from_array(first_part.center));
    let size = scale * Vec3::from_array(pack.size);
    if scale.max_element() > scale.min_element() * 1.08 {
        return None;
    }
    for ((s, part), id) in run
        .get(..pack.parts.len())?
        .iter()
        .zip(&pack.parts)
        .zip(0_u16..)
    {
        let expected = center + first.rotation * (scale * Vec3::from_array(part.center));
        if s.shape != Shape::Imported(model, id)
            || !s.center.abs_diff_eq(expected, 0.001)
            || !s
                .size
                .abs_diff_eq(scale * Vec3::from_array(part.size), 0.001)
            || s.rotation != first.rotation
            || s.paint != part.paint
        {
            return None;
        }
    }
    let tile = 450. + 12. * slot as f32;
    let mut card = Surface {
        center,
        size,
        paint: [1., 1., 1., tile],
        shape: Shape::Gable,
        ..first
    }
    .part(0);
    // Discrete azimuths are visible on larger facades. Keep the 3D
    // building until its longest side spans at most ten pixels at 1440p.
    card.detail_m = 72. * size.max_element();
    if card.detail_m >= 800. {
        return None;
    }
    card.limit_m = 800.;
    Some((pack.parts.len(), card))
}

// Only the first two levels are shared with captures. Reuse an existing index
// range if the extra decimation misses its silhouette or savings target.
pub(super) fn third(shape: Shape, mesh: &mut Profiles) -> f32 {
    match shape {
        Shape::Leaves(_) | Shape::Needles => {
            mesh.card(if matches!(shape, Shape::Leaves(_)) {
                510.
            } else {
                511.
            });
            // The previous cut at 26 pixels visibly inflated the crown.
            // Keep the 3D fringe down to eight pixels in the middle axis.
            90. / profiles::SPRAY_RANGE
        }
        Shape::Stone(form) => {
            mesh.stone(form, 2);
            for v in &mut mesh.vertices {
                v.bevel[3] = -1.;
            }
            2.75
        }
        Shape::Cylinder => {
            mesh.low_round(false);
            2.6
        }
        Shape::Sphere => {
            mesh.low_round(true);
            3.8
        }
        Shape::Bough => {
            mesh.twig();
            2.5
        }
        Shape::Imported(id, group) => {
            let Some(asset) = asset::CATALOG.get(usize::from(id)) else {
                return 0.;
            };
            let Some(Some(extra)) = asset.distance.get(usize::from(group)) else {
                return 0.;
            };
            asset::append_mesh(mesh, id, group, asset::Level::Distant(extra));
            1.95
        }
        Shape::Block
        | Shape::Gable
        | Shape::Hex
        | Shape::Crown
        | Shape::Tuft
        | Shape::Reed { .. } => 0.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Place, blueprint::Scene};
    use glam::Quat;

    #[test]
    fn both_coastal_worlds_have_complete_impostor_candidates() {
        for place in [Place::Skaret, Place::Varvet] {
            let scene = Scene::at(place);
            let surfaces = &scene.batch.surfaces;
            let candidates = (0..surfaces.len())
                .filter_map(|start| building(surfaces.get(start..)?))
                .count();
            assert!(candidates > 0, "{place:?}");
        }
    }

    #[test]
    fn horizon_profiles_reduce_work_and_fit_the_source_bounds() {
        let (mut original, mut mid, mut distant) = (0, 0, 0);
        let mut optimized = 0;
        assert_eq!(asset::BALE_ID, 75);
        assert_eq!(asset::CATALOG.len(), 83);
        for (i, model) in asset::CATALOG.iter().enumerate() {
            let third = unpack(i).unwrap_or_else(|| unreachable!("missing {}", model.title));
            assert_eq!(third.len(), model.pack.parts.len());
            for (part, reduced) in model.pack.parts.iter().zip(third) {
                original += part.near.triangles().len();
                mid += part.far.triangles().len();
                if let Some(extra) = reduced {
                    optimized += 1;
                    assert!(extra.triangles().len() * 5 < part.far.triangles().len() * 4);
                    assert!(extra.vertices().all(|v| {
                        let p = (Vec3::from_array(v.point) - Vec3::from_array(part.center))
                            / Vec3::from_array(part.size);
                        p.abs().max_element() < 0.5001
                    }));
                    distant += extra.triangles().len();
                } else {
                    distant += part.far.triangles().len();
                }
            }
        }
        println!("{original} near, {mid} mid, {distant} distant, {optimized} new profiles");
        assert!(distant * 4 < mid * 3);
    }

    #[test]
    fn only_a_complete_unedited_structure_can_turn_into_one_card() {
        for id in BUILDINGS {
            let mut scene = Scene::default();
            asset::on_base(
                &mut scene,
                id,
                Vec3::ONE,
                Vec3::ONE,
                Quat::from_rotation_z(1.),
            );
            let items = &mut scene.batch.surfaces;
            let (n, card) = building(items).unwrap_or_else(|| unreachable!("complete structure"));
            assert_eq!(n, items.len());
            assert!(card.detail_m < card.limit_m);
            let edge = asset::CATALOG
                .get(id)
                .unwrap_or_else(|| unreachable!())
                .pack
                .size
                .into_iter()
                .fold(0., f32::max);
            assert!(720. * edge / card.detail_m <= 10.01);
            items.pop();
            assert!(building(items).is_none());
        }
        for shape in [
            Shape::Leaves(crate::world::foliage::Habit::Broadleaf),
            Shape::Needles,
        ] {
            let mut profile = Profiles::default();
            let factor = third(shape, &mut profile);
            assert!(720. / (profiles::SPRAY_RANGE * factor) <= 8.01);
            assert_eq!(profile.indices.len(), 6);
        }
    }
}
