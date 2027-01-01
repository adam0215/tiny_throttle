//! Reconstruct one waterplane per authored boat, even after a Studio reload.
//! All material groups, LODs, pennants and the mirror share the same pose.
//! The keel stays on its mooring. Register flight proxies before spatial sorting.
mod waterline;
use super::{Batch, Shape, asset};
use frottle_flight::{Fixture, Mooring};
use glam::{Vec2, Vec3};
pub(in crate::world) use waterline::Outline;

pub(in crate::world) const CAPACITY: usize = 32;
// Shared by the camera and its reflection. The harbour test bounds
// the arc of every tagged mesh, including markers, lines and mastheads.
pub(in crate::world) const SWEEP_M: f32 = 0.48;
pub(in crate::world) type Poses = [[[f32; 4]; 2]; CAPACITY];
pub(in crate::world) const STEM: Vec3 = Vec3::new(2.191, 0., 0.618);
pub(in crate::world) const BUOY_SIZE: Vec3 = Vec3::new(0.716, 0.716, 0.895);
pub(in crate::world) const PAINTER_DIAMETER: f32 = 0.024;
const LINE: u32 = 1 << 29;

#[derive(Default)]
pub(in crate::world) struct Fleet {
    pub planes: Vec<Mooring>,
    pub tags: Vec<u32>,
    pub outlines: std::sync::Arc<[Outline]>,
}

pub(in crate::world) fn collect(batch: &Batch, parts: &mut [Fixture]) -> Fleet {
    let mut floats = Vec::new();
    let mut tags = vec![0; batch.surfaces.len()];
    let mut stems = Vec::<(Vec3, usize)>::new();
    for (i, s) in batch.surfaces().enumerate() {
        let (origin, span, count, lag, stem) = match s.shape {
            Shape::Imported(model, 0)
                if matches!(
                    usize::from(model),
                    asset::SNIPA_ID | asset::SEGLARE_ID | asset::FISKARE_ID
                ) =>
            {
                let Some(first) = asset::part(model, 0) else {
                    continue;
                };
                let Some(boat) = asset::CATALOG.get(usize::from(model)) else {
                    continue;
                };
                let scale = s.size / Vec3::from_array(first.size);
                let centre = s.center - s.rotation * (scale * Vec3::from_array(first.center));
                let span = scale * Vec3::from_array(boat.pack.size);
                let tender = usize::from(model) == asset::SNIPA_ID;
                let stem =
                    tender.then(|| centre.truncate().extend(0.) + s.rotation * (STEM * scale));
                (
                    centre.truncate(),
                    span.truncate() * Vec2::new(0.325, 0.42),
                    boat.pack.parts.len(),
                    if tender { 0.09 } else { 0.21 },
                    stem,
                )
            }
            // The ball and its two pole sections share a single pivot.
            Shape::Sphere if s.center.z == 0. && s.size == BUOY_SIZE => {
                (s.center.truncate(), Vec2::splat(0.235), 3, 0.035, None)
            }
            Shape::Cylinder if s.size.x == PAINTER_DIAMETER => {
                let foot = s.center - s.rotation * Vec3::Z * (s.size.z * 0.5);
                if let Some((_, slot)) = stems.iter().find(|(p, _)| p.distance_squared(foot) < 1e-6)
                    && let Some(tag) = tags.get_mut(i)
                {
                    *tag = key(*slot) | LINE;
                }
                continue;
            }
            Shape::Block
            | Shape::Cylinder
            | Shape::Sphere
            | Shape::Hex
            | Shape::Gable
            | Shape::Crown
            | Shape::Stone(_)
            | Shape::Bough
            | Shape::Tuft
            | Shape::Reed { .. }
            | Shape::Imported(..)
            | Shape::Leaves(_)
            | Shape::Needles => continue,
        };
        let Some(group) = tags.get_mut(i..i + count) else {
            continue;
        };
        // Studio can import arbitrary additional models. Beyond the uniform
        // capacity leave the entire assembly, including its contacts, static.
        if floats.len() + 1 >= CAPACITY {
            continue;
        }
        let axis = (s.rotation * Vec3::X).truncate().normalize_or_zero();
        let limit = if lag > 0.15 { 0.016 } else { 0.052 };
        let Some(mooring) = Mooring::new(
            origin.extend(0.).into(),
            (axis * span.x).into(),
            (axis.perp() * span.y).into(),
            lag,
            limit,
        ) else {
            continue;
        };
        group.fill(key(floats.len()));
        if let Some(stem) = stem {
            stems.push((stem, floats.len()));
        }
        if !parts.is_empty()
            && let Shape::Imported(model, 0) = s.shape
        {
            attach(
                parts,
                model,
                s,
                mooring,
                u8::try_from(floats.len()).unwrap_or_default(),
            );
        }
        floats.push(mooring);
    }
    let outlines = waterline::outlines(batch, &tags, &floats).into();
    Fleet {
        planes: floats,
        tags,
        outlines,
    }
}

// The scene packet carries both the meshes and their proxies, including
// the parent jetty transform. Match them within floating point roundoff.
fn attach(parts: &mut [Fixture], model: u16, s: super::Surface, mooring: Mooring, slot: u8) {
    let Some(boat) = asset::CATALOG.get(usize::from(model)) else {
        return;
    };
    let Some(first) = asset::part(model, 0) else {
        return;
    };
    let scale = s.size / Vec3::from_array(first.size);
    let centre = s.center - s.rotation * (scale * Vec3::from_array(first.center));
    for shape in asset::supports(&boat.pack, centre, s.rotation, scale, [0.; 4]) {
        if let Some(part) = parts.iter_mut().find(|f| {
            if f.mooring().is_some() {
                return false;
            }
            let (origin, size, rotation, round) = f.pose();
            Vec3::from_array(origin).distance_squared(shape.center) < 1e-7
                && Vec3::from_array(size).distance_squared(shape.size) < 1e-7
                && round == shape.uses_round_proxy()
                && glam::Quat::from_array(rotation).dot(shape.rotation).abs() > 0.99999
        }) {
            *part = mooring.attach(*part, slot);
        }
    }
}

pub(in crate::world) fn key(i: usize) -> u32 {
    assert!(i + 1 < CAPACITY, "mooring uniform full");
    u32::try_from(i + 1).unwrap_or_default() << 24
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{
        Place,
        blueprint::{Scene, Site},
    };

    #[test]
    fn harbour_moves_as_rigid_assemblies_with_four_tied_bows() -> Result<(), &'static str> {
        let scene = Scene::at(Place::Skaret);
        let site = Site::build(&scene);
        let field = site.course(&[]).water.ok_or("sea")?;
        let floats = field.moorings();
        let tags = &site.fleet.tags;
        for (i, line) in site.fleet.outlines.iter().enumerate() {
            assert!(line.valid(), "missing cut on hull {i}");
        }
        let mut travel = 0_f32;
        for (part, tag) in scene.batch.surfaces().zip(tags) {
            let slot = (tag >> 24) as usize & (CAPACITY - 1);
            if slot == 0 {
                continue;
            }
            let hull = floats.get(slot - 1).ok_or("unassigned boat")?;
            let pivot = Vec3::from_array(hull.pivot_m());
            let arm = (part.center - pivot).length() + 0.5 * part.size.length();
            travel = travel.max(hull.excursion_m(arm));
        }
        eprintln!("maximum swept travel for the visibility mask {travel:.4} m");
        assert!(travel > 0. && travel <= SWEEP_M);
        let expected = scene
            .batch
            .surfaces()
            .filter_map(|s| {
                if let Shape::Imported(model, 0) = s.shape
                    && matches!(
                        usize::from(model),
                        asset::SNIPA_ID | asset::SEGLARE_ID | asset::FISKARE_ID
                    )
                {
                    return asset::CATALOG
                        .get(usize::from(model))
                        .map(|boat| boat.pack.proxies.len());
                }
                None
            })
            .sum::<usize>();
        let attached = site.parts.iter().filter(|f| f.mooring().is_some()).count();
        eprintln!("{attached}/{expected} boat fixtures follow the waterplane");
        assert_eq!(attached, expected);
        assert_eq!(floats.len(), 24);
        assert_eq!(tags.iter().filter(|v| **v & LINE != 0).count(), 4);
        for boat in floats {
            let mut min = f32::INFINITY;
            let mut max = f32::NEG_INFINITY;
            for step in 0..120 {
                let ([_, _, height], [x, y]) = boat.plane(field, step as f32 / 30.);
                min = min.min(height);
                max = max.max(height);
                assert!(x.hypot(y) < 0.053 && height.abs() < 0.1);
            }
            assert!(
                max - min > 0.002,
                "{:?} {min}..{max}",
                boat.plane(field, 0.).0
            );
        }
        Ok(())
    }
}
