//! Static indirect light fields for the game and Studio. All bake work is
//! confined to scene preparation. Textures are RGBA8 linear, X fastest.
mod apron;
mod bricks;
mod charts;
mod field;
mod interior;
mod lamps;
mod light;
mod partitions;
mod reflections;
mod volume;
pub(super) use reflections::{LIMIT, Reflections};
use volume::Volume;
mod sun;
use super::{
    blueprint::Scene,
    mesh::{asset, contact},
};
use field::{Grid, Solid};
use frottle_workers::bake::Cache;
use glam::Vec3;
use std::{
    fmt,
    hash::{DefaultHasher, Hasher},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    #[default]
    Quick,
    Quality,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Report {
    pub quality: Quality,
    pub hits: u32,
    pub stages: u32,
    pub elapsed: Duration,
    pub probes: usize,
    pub refined: usize,
    pub bytes: usize,
}

impl fmt::Display for Report {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "{:?} · {:.2} ms · {}/{} cached · {} probes ({} refined) · {:.2} MiB",
            self.quality,
            self.elapsed.as_secs_f64() * 1000.,
            self.hits,
            self.stages,
            self.probes,
            self.refined,
            self.bytes as f64 / 1048576.
        )
    }
}

pub struct Bake {
    pub(super) addresses: Vec<u32>,
    pub(super) reflections: Reflections,
    pub dims: [u32; 3],
    pub floor_size: u32,
    pub brick_dims: [u32; 3],
    pub bricks: Vec<u8>,
    pub(super) footprints: Vec<u8>,
    pub(super) shadow_interest: Vec<glam::Vec4>,
    pub chart_size: u32,
    pub chart_height: u32,
    pub charts: Vec<u8>,
    pub irradiance: Vec<u8>,
    pub direction: Vec<u8>,
    pub floor: Vec<u8>,
    pub report: Report,
}

impl Bake {
    /// One packed directional chart per signed axis, in authoring order.
    /// The brick addresses occupy the prefix of this same RGBA8 texture.
    pub(super) fn chart_table(&self, place: super::Place) -> &[[u8; 24]] {
        debug_assert!(self.chart_size.is_power_of_two());
        let prefix = Volume::new(place).count() * 4;
        let table = self.charts.get(prefix..).unwrap_or_default();
        table.as_chunks().0
    }
}

// The cache stores brick and face addresses as bytes before the lightmap.
// Let both shader stages read the packed words directly, with no UNORM
// round trip. LightIndex in transport.wgsl starts with two table offsets.
fn addresses(charts: &[u8], cells: usize, receivers: usize, lamps: Vec<u32>) -> Vec<u32> {
    let count = receivers * 6;
    let mut index = Vec::with_capacity(2 + count + cells + lamps.len());
    index.extend(
        [count, count + cells]
            .map(|n| u32::try_from(n).unwrap_or_else(|_| unreachable!("bounded chart atlas"))),
    );
    let (bricks, faces) = charts.as_chunks::<4>().0.split_at(cells);
    index.extend(faces.iter().take(count).copied().map(u32::from_le_bytes));
    // A dense preview can exhaust the descriptor area. Such receivers
    // must use the volume instead of indexing the next table.
    index.resize(2 + count, 0);
    index.extend(bricks.iter().copied().map(u32::from_le_bytes));
    index.extend(lamps);
    index
}

// A material group spans many independently modelled parts. Treating it
// as one fitting undercounts the detail on the two ends of long assemblies.
// Cast a vote in each outer third along the broad axis. A single extra
// vote per end is sufficient, even for thousands of hidden chain links.
pub(super) fn shadow_features(
    surfaces: &[super::mesh::Surface],
    place: super::Place,
) -> Vec<glam::Vec4> {
    let mut features = Vec::with_capacity(surfaces.len());
    for &s in surfaces {
        let weight = if s.paint[3] == 2. {
            10.
        } else if s.size.min_element() < 0.1 {
            1.
        } else {
            0.35
        };
        features.push(s.center.extend(weight));
        if place == super::Place::Varvet {
            // Reserve the extra weight for features lost on the far mesh.
            // Suppress small groups and favour dense fittings over sheets.
            let detail = s.fine_triangles().saturating_sub(512);
            if detail != 0 {
                let score = 0.5 * (detail as f32 / 192.).powi(2);
                let wide = if s.size.x >= s.size.y {
                    Vec3::X
                } else {
                    Vec3::Y
                };
                let delta = s.rotation * (wide * s.size / 3.);
                features.push((s.center - delta).extend(score));
                features.push((s.center + delta).extend(score));
            }
        }
    }
    features
}

/// Prewarm the same CPU assets as the renderer and verify them from disk.
/// The GPU's sun maps, environment captures and shader pipelines remain tied
/// to the active Metal device and are prepared when the renderer starts.
pub fn prewarm(
    quality: Quality,
    settings: super::StudioSettings,
) -> Result<[Report; 2], &'static str> {
    let reports = frottle_workers::bake::prepare(move || {
        std::array::from_fn(|_| {
            let start = Instant::now();
            let baked = for_settings(&Scene::at(settings.place), settings, quality);
            let mut report = baked.report;
            let (material, hit) = super::surfaces::detail();
            report.hits += u32::from(hit);
            report.stages += 1;
            report.elapsed = start.elapsed();
            report.bytes += material.len();
            report
        })
    })
    .finish();
    let [_, hot] = reports;
    if hot.hits != hot.stages {
        return Err(
            "Could not verify the lighting cache. Check the user cache directory and any concurrent scene edits.",
        );
    }
    Ok(reports)
}

pub fn bake(sun: Vec3, quality: Quality, cached: bool) -> Bake {
    for_scene(&Scene::new(), sun, quality, cached)
}

pub(super) fn for_scene(scene: &Scene, sun: Vec3, quality: Quality, cached: bool) -> Bake {
    let cache = if cached { Cache::local() } else { None };
    generate(scene, sun, quality, cache.as_ref())
}

struct Stages<'a> {
    base: u32,
    cache: Option<&'a Cache>,
    report: Report,
}

impl Stages<'_> {
    fn resolve(
        &mut self,
        slot: u32,
        key: u64,
        size: usize,
        build: impl FnOnce(&mut Self) -> Vec<u8>,
    ) -> Vec<u8> {
        self.report.stages += 1;
        let slot = self.base
            + if self.report.quality == Quality::Quick {
                slot
            } else {
                slot + 100
            };
        if let Some(data) = self.cache.and_then(|cache| cache.read(slot, key, size)) {
            self.report.hits += 1;
            return data;
        }
        let bytes = build(self);
        debug_assert_eq!(bytes.len(), size);
        if let Some(cache) = self.cache {
            // The game can always run with an unwritable or absent cache.
            let _ = cache.write(slot, key, &bytes);
        }
        bytes
    }
}

fn generate(scene: &Scene, sun: Vec3, quality: Quality, cache: Option<&Cache>) -> Bake {
    prepare_fields(scene, sun, quality, cache, false)
}

pub(super) fn for_settings(
    scene: &Scene,
    settings: super::StudioSettings,
    quality: Quality,
) -> Bake {
    prepare_fields(
        scene,
        settings.sun(),
        quality,
        Cache::local().as_ref(),
        settings.separate_lights(),
    )
}

fn stage_base(place: super::Place, clock: bool) -> u32 {
    // Reserve 100 slots per quality. Leave slot 500 and the shoreline
    // and drainage caches above 50,000 to their own producers.
    u32::from(place as u8) * 1000 + if clock { 200 } else { 0 }
}

fn prepare_fields(
    scene: &Scene,
    sun: Vec3,
    quality: Quality,
    cache: Option<&Cache>,
    clock: bool,
) -> Bake {
    let start = Instant::now();
    let mut stages = Stages {
        base: stage_base(scene.place, clock),
        cache,
        report: Report {
            quality,
            ..Report::default()
        },
    };
    let grid = Grid::for_place(scene.place, quality);
    let surfaces: Vec<_> = scene.batch.surfaces().collect();
    let physical = asset::receivers(&surfaces);
    let mut solids: Vec<_> = physical
        .iter()
        .filter_map(|&(_, s)| Solid::new(s))
        .collect();
    // A clock-driven scene keeps electric light separate from diffuse daylight.
    // The latter uses one reference sun for every hour, including midnight.
    let mut lamps = if clock {
        let lamps = lamps::field(grid.volume, &solids);
        solids.retain(|s| !s.lamp);
        lamps
    } else {
        vec![0]
    };
    let bricks = bricks::Layout::new(&solids, quality, grid);
    let charts = charts::Layout::new(&surfaces, quality, grid.volume);
    let yard = scene.place == super::Place::Varvet;
    let mut contacts = DefaultHasher::new();
    contacts.write(b"directional-face-ao-v4");
    if yard {
        contacts.write(b"oriented-contacts-v1");
    }
    contacts.write_u32(grid.volume.span.to_bits());
    contacts.write_u32(charts.size);
    contacts.write_u32(charts.height);
    // The address table reserves six slots per draw instance, even when
    // the instance shares all its occluders with other material groups.
    contacts.write_usize(surfaces.len());
    for &(id, s) in &physical {
        contacts.write_usize(id);
        contacts.write(bytemuck::bytes_of(&s.center.to_array()));
        contacts.write(bytemuck::bytes_of(&s.size.to_array()));
        contacts.write(bytemuck::bytes_of(&s.rotation.to_array()));
        contacts.write_u8(u8::from(s.cylinder));
    }

    // Geometry changes invalidate all stages. Material edits and sun changes
    // reuse the directional field. Only local geometry and lamps affect contact.
    let mut shapes = DefaultHasher::new();
    shapes.write(b"probe-layout-v5");
    shapes.write_u32(grid.volume.span.to_bits());
    shapes.write_u32(grid.volume.height.to_bits());
    shapes.write_u32(grid.width);
    shapes.write_u32(grid.layers);
    let mut floor_key = DefaultHasher::new();
    floor_key.write(b"contact-v4");
    floor_key.write_u32(grid.floor);
    let mut material = DefaultHasher::new();
    material.write(b"diffuse-v8");
    let columns = light::columns(grid);
    material.write(bytemuck::cast_slice(&columns));
    for solid in &solids {
        let color = solid.color.to_array();
        if !solid.lamp {
            solid.hash_shape(&mut shapes);
            shapes.write_u32(solid.radius.to_bits());
        }
        solid.hash_shape(&mut material);
        material.write_u8(u8::from(solid.lamp));
        material.write(bytemuck::bytes_of(&color));
        if solid.lo.z < field::FLOOR_REACH {
            solid.hash_shape(&mut floor_key);
            floor_key.write_u8(u8::from(solid.lamp));
            if solid.lamp {
                floor_key.write(bytemuck::bytes_of(&color));
            }
        }
    }
    let sun = sun.try_normalize().unwrap_or(Vec3::Z);
    material.write_u64(shapes.finish());
    material.write(bytemuck::bytes_of(&sun.to_array()));
    let mut composite = DefaultHasher::new();
    composite.write(b"ground-v1");
    composite.write_u64(floor_key.finish());
    composite.write_u64(material.finish());
    if scene.place == super::Place::Koket {
        composite.write(b"interior-planes-v1");
        composite.write_u64(contacts.finish());
    }

    let count = grid.probes();
    let floor_bytes = grid.pixels() * 4;
    let mut direction = stages.resolve(1, shapes.finish(), 5 * count, |stages| {
        field::visibility(grid, &solids, stages)
    });
    let sky = direction.split_off(4 * count);
    let irradiance = stages.resolve(2, material.finish(), 4 * count, |_| {
        light::bounce(grid, &columns, &solids, &sky, sun, quality)
    });
    // A cached composite already contains the intermediate contact term.
    // Only read that file when the sun or incident light actually changed.
    let floor = if yard {
        // The water atlas already supplies the generic footprint map.
        // Use the two floor cache slots for the shipyard's apron instead.
        Vec::new()
    } else {
        stages.resolve(4, composite.finish(), floor_bytes, |stages| {
            if scene.place == super::Place::Koket {
                return interior::contacts(grid.floor, &physical);
            }
            let contact = stages.resolve(3, floor_key.finish(), floor_bytes, |_| {
                field::floor(grid, &solids)
            });
            light::compose(grid, &irradiance, contact)
        })
    };
    let mut local = DefaultHasher::new();
    local.write(b"near-field-v6");
    local.write_u64(material.finish());
    local.write_u32(bricks.intervals);
    local.write(bytemuck::bytes_of(&scene.place.starts()));
    let mut near_light = stages.resolve(5, local.finish(), bricks.size(), |_| {
        bricks.build(grid, &solids, &irradiance)
    });
    local.write(b"packed-atlas-v5");
    local.write_u64(contacts.finish());
    let mut faces = stages.resolve(
        7,
        local.finish(),
        (charts.size * charts.height * 4) as usize,
        |stages| {
            let occlusion = stages.resolve(6, contacts.finish(), charts.texels * 4, |_| {
                charts.occlusion(&physical, yard)
            });
            charts.build(grid, &irradiance, &direction, &occlusion, &bricks)
        },
    );
    // Append after cache lookup. Changing lamp positions leaves the daylight
    // tiles and their persisted addresses intact.
    let mut brick_dims = bricks.dims;
    lamps::append(
        grid.volume.count(),
        &mut lamps,
        &mut brick_dims,
        &mut near_light,
    );
    let addresses = addresses(&faces, grid.volume.count(), surfaces.len(), lamps);
    // Keep 11-bit face addresses intact. The apron follows the last row
    // of charts, sharing their linear sampler and RGBA8 texture in flight.
    let mut chart_height = charts.height;
    if yard {
        debug_assert_eq!(charts.size, apron::WIDTH);
        faces.append(&mut apron::bake(&mut stages, contacts, &physical));
        chart_height += apron::HEIGHT;
    }
    let footprints = if scene.place.water().is_some() {
        contact::atlas(&physical)
    } else {
        Vec::new()
    };
    let report = Report {
        elapsed: start.elapsed(),
        probes: count + bricks.used,
        refined: bricks.used,
        bytes: direction.len()
            + irradiance.len()
            + floor.len()
            + near_light.len()
            + faces.len()
            + footprints.len()
            + addresses.len() * 4,
        ..stages.report
    };
    // Rank cells before flight. The full geometry is drawn for every
    // crop to retain distant casters, even when the camera moves.
    let shadow_interest = shadow_features(&surfaces, scene.place);
    Bake {
        addresses,
        reflections: Reflections::plan(scene.place, &surfaces),
        footprints,
        shadow_interest,
        dims: [grid.width, grid.width, grid.layers],
        floor_size: grid.floor,
        brick_dims,
        bricks: near_light,
        chart_size: charts.size,
        chart_height,
        charts: faces,
        irradiance,
        direction,
        floor,
        report,
    }
}

#[cfg(test)]
mod tests;
