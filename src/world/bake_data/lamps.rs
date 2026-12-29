//! Sparse one-metre irradiance samples, independent of solar time.
//! Each occupied four-metre cell owns its high edges for trilinear filtering.
use super::{Solid, Stages, Volume, bricks::Bins, field::pack, partitions::Partitions};
use glam::{UVec3, Vec3};
use rayon::prelude::*;
use std::hash::{DefaultHasher, Hasher};

// Broad horizontal diffusers have room for a downward reflector.
// The narrow axis rules out long LED strips and the sides of lanterns.
fn aperture(lamp: &Solid) -> f32 {
    let width = lamp.half.x.min(lamp.half.y);
    if lamp.hi.z - lamp.lo.z > width * 0.5 {
        return 0.;
    }
    ((width - 0.2) * 8.).clamp(0., 1.)
}

fn energy(lamp: &Solid, p: Vec3, walls: &Partitions) -> Vec3 {
    let source = lamp.closest(p);
    let delta = source - p;
    let d2 = delta.length_squared();
    let size = lamp.half.max_element().min(1.5);
    let radius = (4.5 + 6. * size).min(8.);
    let edge = (1. - d2 / (radius * radius)).max(0.);
    // At 20 m the pool under a workshop fitting spans a full bay.
    // Squared cosine bounds the cone without computing an angle.
    let beam = if delta.z > 0. && d2 < 32. * 32. {
        let cone = (4. * delta.z * delta.z / (0.25 + d2) - 3.).max(0.);
        let taper = 1. - (d2 / (32. * 32.)).powi(2);
        aperture(lamp) * (cone * taper).powi(2) * 60. / (100. + d2)
    } else {
        0.
    };
    if edge == 0. && beam == 0. {
        return Vec3::ZERO;
    }
    let blocked = if d2 <= 64. {
        walls.blocked(p, source)
    } else {
        walls.beam_blocked(p, source)
    };
    if blocked {
        return Vec3::ZERO;
    }
    // A shade favours the ground. Keep a little diffuse spill above it.
    // Small indicator bulbs should never flood a whole hangar.
    let down = (delta.z / (0.25 + d2).sqrt()).max(0.);
    let flux = (1.35 + size * 9.) * (0.23 + 0.77 * down);
    lamp.color * (flux * edge * edge / (1. + d2) + beam)
}

const TILE: usize = 5 * 5 * 5 * 4;

pub(super) fn field(volume: Volume, solids: &[Solid], stages: &Stages<'_>) -> Vec<u32> {
    let mut bins = Bins::new(volume);
    let mut key = DefaultHasher::new();
    key.write(b"electric-cells-v1");
    key.write(bytemuck::bytes_of(&volume.origin.to_array()));
    key.write_u32(volume.span.to_bits());
    key.write_u32(volume.height.to_bits());
    for (i, s) in solids.iter().enumerate() {
        if !s.lamp {
            if Partitions::casts_shadow(s) {
                key.write_u8(0);
                s.hash_shape(&mut key);
            }
            continue;
        }
        key.write_u8(1);
        s.hash_shape(&mut key);
        key.write(bytemuck::bytes_of(&s.color.to_array()));
        if aperture(s) > 0. {
            // A 30 degree half-angle at 32 m reaches at most 16 m sideways.
            volume.visit(
                s.lo - Vec3::new(16., 16., 32.),
                s.hi + Vec3::new(16., 16., 8.),
                |cell| bins.add(cell, i),
            );
        } else {
            volume.visit(s.lo - 8., s.hi + 8., |cell| bins.add(cell, i));
        }
    }
    let mut words = vec![0; volume.count()];
    let rows: Vec<_> = bins.occupied().collect();
    if rows.is_empty() {
        return words;
    }

    // Cache the texels alone. Rebuild all GPU addresses from the scene's
    // occupied cells, independent of the order in which the tiles finish.
    let bytes = stages
        .read(72, key.finish(), TILE * rows.len())
        .resolve(|| {
            let walls = Partitions::new(volume, solids);
            let mut bytes = vec![0; TILE * rows.len()];
            bytes
                .par_chunks_exact_mut(TILE)
                .zip(&rows)
                .with_min_len(16)
                .for_each(|(tile, &(cell, bin))| {
                    let origin = volume.origin_of(cell);
                    for (k, pixel) in (0u32..).zip(tile.as_chunks_mut::<4>().0) {
                        let p = origin + UVec3::new(k % 5, k / 5 % 5, k / 25).as_vec3();
                        let rgb: Vec3 = bin
                            .iter()
                            .filter_map(|&i| solids.get(i))
                            .map(|s| energy(s, p, &walls))
                            .sum();
                        *pixel = pack((0.5 * rgb).map(f32::sqrt), 0.);
                    }
                });
            bytes
        });
    for ((cell, _), tile) in rows.into_iter().zip(bytes.as_chunks::<TILE>().0) {
        if tile.iter().any(|&v| v != 0) {
            let start = u32::try_from(words.len())
                .unwrap_or_else(|_| unreachable!("lamp volume fits in GPU address space"));
            if let Some(slot) = words.get_mut(cell) {
                *slot = start;
                words.extend(
                    tile.as_chunks::<4>()
                        .0
                        .iter()
                        .copied()
                        .map(u32::from_le_bytes),
                );
            }
        }
    }
    words
}

/// Reuse the brick sampler for the lamp volume. The table keeps its existing
/// cell order. Each nonzero word now addresses the first texel of a 5³ tile.
pub(super) fn append(
    cells: usize,
    words: &mut Vec<u32>,
    dims: &mut [u32; 3],
    texels: &mut Vec<u8>,
) {
    let Some((table, field)) = words.split_at_mut_checked(cells) else {
        return; // manual sun. Electric light is already in the bake.
    };
    let [width, height, depth] = dims.map(|v| v as usize);
    let columns = width / 5;
    let layer = columns * (height / 5);
    let total = depth + 5 * (field.len() / 125).div_ceil(layer);
    let bytes = width * height * total * 4;
    texels.reserve_exact(bytes - texels.len());
    texels.resize(bytes, 0);
    for address in table.iter_mut().filter(|w| **w != 0) {
        let start = *address as usize - cells;
        let slot = start / 125;
        let x = 5 * (slot % columns);
        let y = 5 * (slot % layer / columns);
        let z = depth + 5 * (slot / layer);
        let tile = field
            .get(start..start + 125)
            .unwrap_or_else(|| unreachable!("complete lamp cube"));
        for (row, line) in tile.as_chunks::<5>().0.iter().enumerate() {
            let at = 4 * (x + width * (y + row % 5 + height * (z + row / 5)));
            texels
                .get_mut(at..at + 20)
                .unwrap_or_else(|| unreachable!("allocated lamp row"))
                .copy_from_slice(bytemuck::cast_slice(line));
        }
        *address = u32::try_from(x | y << 8 | z << 16)
            .unwrap_or_else(|_| unreachable!("brick texture dimensions"));
    }
    words.truncate(cells);
    dims[2] = u32::try_from(total).unwrap_or_else(|_| unreachable!("brick texture depth"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Place, blueprint::Scene, mesh::asset};

    #[test]
    fn lamp_tiles_keep_their_edges_across_rows_and_layers() -> Result<(), &'static str> {
        let mut dims = [11, 12, 1];
        let mut atlas = vec![47; 11 * 12 * 4];
        let mut words = vec![6, 0, 131, 256, 381, 506];
        words.extend(1..=625);
        append(6, &mut words, &mut dims, &mut atlas);
        assert_eq!(dims, [11, 12, 11]);
        assert_eq!(words.len(), 6);
        assert_eq!(words.get(1), Some(&0));
        assert!(atlas.iter().take(11 * 12 * 4).all(|&b| b == 47));

        for (i, &word) in words.iter().filter(|w| **w != 0).enumerate() {
            let at = word as usize;
            let (x, y, z) = (at & 255, (at >> 8) & 255, at >> 16);
            for k in 0..125 {
                let index = x + k % 5 + 11 * (y + k / 5 % 5 + 12 * (z + k / 25));
                let texel = atlas.as_chunks::<4>().0.get(index).ok_or("missing texel")?;
                assert_eq!(u32::from_le_bytes(*texel) as usize, 125 * i + k + 1);
            }
        }
        Ok(())
    }

    #[test]
    fn electric_tiles_depend_on_walls_and_bulbs_but_ignore_wall_paint() -> std::io::Result<()> {
        let root = std::env::temp_dir().join(format!("frottle-lamps-{}", std::process::id()));
        let cache = super::super::Cache::at(root.clone());
        let volume = Volume::new(Place::Blueprint);
        let run = |height, paint, bulb| {
            let mut scene = Scene::default();
            scene.batch.block(
                Vec3::new(0., 0., 5.),
                Vec3::splat(0.25),
                [bulb, 0.6, 0.7, 2.],
            );
            scene.batch.block(
                Vec3::Z * height,
                Vec3::new(8., 8., 0.25),
                [paint, 0., 0., 0.],
            );
            let solids: Vec<_> = scene.batch.surfaces().filter_map(Solid::new).collect();
            let stages = Stages {
                cache: Some(&cache),
                ..Stages::default()
            };
            let words = field(volume, &solids, &stages);
            (stages.hits.into_inner(), words)
        };
        let (cold, original) = run(2.5, 0.2, 1.);
        let (paint, repainted) = run(2.5, 0.9, 1.);
        let (wall, moved) = run(8.5, 0.9, 1.);
        let (bulb, dimmed) = run(8.5, 0.9, 0.1);
        assert_eq!([cold, paint, wall, bulb], [0, 1, 0, 0]);
        assert!(original == repainted && original != moved && moved != dimmed);
        std::fs::remove_dir_all(root)
    }

    #[test]
    fn high_bay_lights_reach_the_workshop_floor_but_stop_at_a_mezzanine() -> Result<(), &'static str>
    {
        let mut scene = Scene::default();
        let floor = Vec3::new(8., 10., 7.);
        scene.batch.cylinder(
            floor + Vec3::Z * 19.73,
            Vec3::new(0.768, 0.768, 0.062),
            glam::Quat::IDENTITY,
            [1., 0.8, 0.5, 2.],
        );
        scene
            .batch
            .block(floor + Vec3::Z * 2., Vec3::new(8., 8., 0.25), [0.6; 4]);
        let solids: Vec<_> = scene.batch.surfaces().filter_map(Solid::new).collect();
        let lamp = solids.first().ok_or("missing fixture")?;
        let volume = Volume::new(Place::Varvet);
        let open = Partitions::new(volume, &[]);
        let under = energy(lamp, floor, &open);
        assert!((0.05..0.25).contains(&under.x), "{under:?}");
        assert!(energy(lamp, floor + Vec3::X * 10., &open).x < under.x * 0.25);
        assert_eq!(
            energy(lamp, floor, &Partitions::new(volume, &solids)),
            Vec3::ZERO
        );
        Ok(())
    }

    #[test]
    fn every_course_has_local_light_and_dark_space() {
        for place in Place::ALL {
            let scene = Scene::at(place);
            let draw: Vec<_> = scene.batch.surfaces().collect();
            let solids: Vec<_> = asset::receivers(&draw)
                .into_iter()
                .filter_map(|(_, s)| Solid::new(s))
                .collect();
            let volume = Volume::new(place);
            let words = field(volume, &solids, &Stages::default());
            let cells = words
                .iter()
                .take(volume.count())
                .filter(|&&w| w != 0)
                .count();
            eprintln!(
                "{place:?} {} bulbs in {cells} cells",
                solids.iter().filter(|s| s.lamp).count()
            );
            assert!(cells > 0 && cells < volume.count() / 2, "{place:?}");
            assert_eq!(words.len(), volume.count() + cells * 125);
        }
    }

    #[test]
    fn shaded_fittings_cast_downward_and_stop_at_walls() -> Result<(), &'static str> {
        let mut scene = Scene::default();
        scene
            .batch
            .block(Vec3::new(0., 0., 3.), Vec3::splat(0.35), [1., 0.8, 0.5, 2.]);
        scene
            .batch
            .block(Vec3::new(1., 0., 3.), Vec3::new(0.2, 6., 6.), [0.6; 4]);
        let solids: Vec<_> = scene.batch.surfaces().filter_map(Solid::new).collect();
        let lamp = solids.first().ok_or("missing fixture")?;
        let walls = Partitions::new(Volume::new(Place::Blueprint), &solids);
        let sample = |d| energy(lamp, lamp.center + d, &walls);
        assert!(sample(-Vec3::Z).x > 3. * sample(Vec3::Z).x);
        assert!(sample(-Vec3::Z).y > sample(-Vec3::Z * 3.).y);
        assert_eq!(sample(Vec3::X * 2.), Vec3::ZERO);
        assert_eq!(sample(Vec3::Y * 9.), Vec3::ZERO);
        Ok(())
    }
}
