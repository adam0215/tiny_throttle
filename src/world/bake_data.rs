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
mod probes;
mod reflections;
mod volume;
pub(super) use interior::foot_mask;
pub(super) use reflections::{LIMIT, Reflections};
use volume::Volume;
mod sun;
use super::{
    blueprint::Scene,
    mesh::{Surface, asset, contact, traffic},
};
use field::{Grid, Solid};
use frottle_workers::bake::Cache;
use glam::Vec3;
use std::{
    fmt,
    hash::{DefaultHasher, Hasher},
    sync::atomic::{AtomicU32, Ordering},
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
    pub write_failures: u32,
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
        )?;
        if self.write_failures != 0 {
            write!(out, " · {} cache writes failed", self.write_failures)?;
        }
        Ok(())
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
pub fn prewarm(quality: Quality, settings: super::StudioSettings) -> Result<[Report; 2], String> {
    let cache = Cache::local()
        .ok_or("Prewarming requires a home directory and disk caching. Set TT_CACHE=1.")?;
    let reports = frottle_workers::bake::prepare(move || {
        let scene = Scene::at(settings.place);
        std::array::from_fn(|_| {
            let start = Instant::now();
            // Match flight startup. Drop the textures before reloading the
            // published files, keeping only the shared scene and the reports.
            let (mut report, (material, hit)) = rayon::join(
                || for_settings(&scene, settings, quality).report,
                super::surfaces::detail,
            );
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
        return Err(format!(
            "Could not verify the lighting cache in {}. Check write access and concurrent scene edits.",
            cache.directory().display()
        ));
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

#[derive(Default)]
struct Stages<'a> {
    base: u32,
    cache: Option<&'a Cache>,
    hits: AtomicU32,
    reads: AtomicU32,
    write_failures: AtomicU32,
}

struct Field<'a> {
    stages: &'a Stages<'a>,
    slot: u32,
    key: u64,
    size: usize,
    bytes: Option<Vec<u8>>,
}

impl Stages<'_> {
    fn read(&self, slot: u32, key: u64, size: usize) -> Field<'_> {
        let slot = self.base + slot;
        let bytes = self.cache.and_then(|cache| cache.read(slot, key, size));
        self.reads.fetch_add(1, Ordering::Relaxed);
        if bytes.is_some() {
            self.hits.fetch_add(1, Ordering::Relaxed);
        }
        Field {
            stages: self,
            slot,
            key,
            size,
            bytes,
        }
    }
}

impl Field<'_> {
    fn resolve(self, build: impl FnOnce() -> Vec<u8>) -> Vec<u8> {
        if let Some(data) = self.bytes {
            return data;
        }
        let bytes = build();
        debug_assert_eq!(bytes.len(), self.size);
        // Keep the baked field usable and report one count across parallel jobs.
        if let Some(cache) = self.stages.cache
            && cache.write(self.slot, self.key, &bytes).is_err()
        {
            self.stages.write_failures.fetch_add(1, Ordering::Relaxed);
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
    let stages = Stages {
        base: stage_base(scene.place, clock) + if quality == Quality::Quick { 0 } else { 100 },
        cache,
        ..Stages::default()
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
        let lamps = lamps::field(grid.volume, &solids, &stages);
        solids.retain(|s| !s.lamp);
        lamps
    } else {
        vec![0]
    };
    let ground = || {
        let footprints = if scene.place.water().is_some() {
            // Slot zero precedes the lighting stages and the 64 visibility
            // tiles. Clock and illumination edits never move rain shadows.
            let tracks = if matches!(
                scene.place,
                super::Place::Appelbacken | super::Place::Varvet
            ) {
                let key = traffic::key(&scene.batch, scene.place);
                stages
                    .read(0, key, traffic::BYTES)
                    .resolve(|| traffic::bake(&scene.batch, scene.place))
            } else {
                Vec::new()
            };
            contact::atlas(&physical, scene.place, &tracks)
        } else {
            Vec::new()
        };
        let shadow_interest = shadow_features(&surfaces, scene.place);

        (
            footprints,
            Reflections::plan(scene.place, &surfaces),
            shadow_interest,
        )
    };
    let layout = || bricks::Layout::new(&solids, quality, grid);
    let daylight = || daylight(grid, quality, &solids, &surfaces, &physical, sun, &stages);
    let ((bricks, (footprints, reflections, shadow_interest)), light) =
        rayon::join(|| rayon::join(layout, ground), daylight);
    let Daylight {
        charts,
        direction,
        irradiance,
        floor,
        atlas,
        occlusion_key,
        brick_key,
    } = light;
    let count = grid.probes();

    // Neither atlas writes the other's texels. Both borrow the finished bounce.
    let yard = scene.place == super::Place::Varvet;
    let (mut near_light, mut faces) = rayon::join(
        || {
            stages
                .read(5, brick_key, bricks.size())
                .resolve(|| bricks.build(grid, &solids, &irradiance))
        },
        || {
            atlas.resolve(|| {
                let occlusion = stages
                    .read(6, occlusion_key, charts.texels * 4)
                    .resolve(|| charts.occlusion(&physical, yard));
                charts.build(grid, &irradiance, &direction, &occlusion, &bricks)
            })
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
    // The directional charts retain their 11-bit addresses. Varvet's
    // distance field shares their sampler and follows the last chart row.
    let mut chart_height = charts.height;
    let floor = if yard {
        debug_assert_eq!(charts.size, apron::WIDTH);
        faces.extend_from_slice(&floor);
        chart_height += apron::HEIGHT;
        Vec::new()
    } else {
        floor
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
        quality,
        hits: stages.hits.into_inner(),
        stages: stages.reads.into_inner(),
        write_failures: stages.write_failures.into_inner(),
    };
    Bake {
        addresses,
        reflections,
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

struct Daylight<'a> {
    direction: Vec<u8>,
    irradiance: Vec<u8>,
    floor: Vec<u8>,
    charts: charts::Layout,
    atlas: Field<'a>,
    occlusion_key: u64,
    brick_key: u64,
}

fn daylight<'a>(
    grid: Grid,
    quality: Quality,
    solids: &[Solid],
    surfaces: &[Surface],
    physical: &[(usize, Surface)],
    sun: Vec3,
    stages: &'a Stages<'_>,
) -> Daylight<'a> {
    let charts = charts::Layout::new(surfaces, quality, grid.volume);
    let mut contacts = DefaultHasher::new();
    contacts.write(b"directional-face-ao-v6");
    let yard = grid.place == super::Place::Varvet;
    if yard {
        contacts.write(b"oriented-contacts-v1");
    }
    contacts.write_u32(grid.volume.span.to_bits());
    contacts.write_u32(charts.size);
    contacts.write_u32(charts.height);
    // The address table reserves six slots per draw instance, even when
    // the instance shares all its occluders with other material groups.
    contacts.write_usize(surfaces.len());
    for &(id, s) in physical {
        contacts.write_usize(id);
        contacts.write(bytemuck::bytes_of(&s.center.to_array()));
        contacts.write(bytemuck::bytes_of(&s.size.to_array()));
        contacts.write(bytemuck::bytes_of(&s.rotation.to_array()));
        contacts.write_u8(u8::from(s.uses_round_proxy()));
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
    material.write(b"diffuse-v9");
    let columns = light::columns(grid);
    material.write(bytemuck::cast_slice(&columns));
    for solid in solids {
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
    let feet = if grid.place == super::Place::Koket {
        composite.write(b"interior-planes-v4");
        composite.write_u64(contacts.finish());
        let feet = interior::feet(surfaces);
        for plane in &feet {
            composite.write_usize(plane.len());
            composite.write(bytemuck::cast_slice(plane));
        }
        Some(feet)
    } else {
        None
    };

    let count = grid.probes();
    let floor_bytes = grid.pixels() * 4;
    let mut local = DefaultHasher::new();
    local.write(b"near-field-v7");
    local.write_u64(material.finish());
    local.write_u32(bricks::intervals(quality));
    local.write(bytemuck::cast_slice(grid.place.starts()));
    let brick_key = local.finish();
    local.write(b"packed-atlas-v5");
    local.write_u64(contacts.finish());

    // Fetch independently. A composite hit never needs its intermediate tiles.
    let ((visibility, bounce), (ground, atlas)) = rayon::join(
        || {
            rayon::join(
                || stages.read(1, shapes.finish(), 5 * count),
                || stages.read(2, material.finish(), 4 * count),
            )
        },
        || {
            rayon::join(
                || (!yard).then(|| stages.read(4, composite.finish(), floor_bytes)),
                || {
                    stages.read(
                        7,
                        local.finish(),
                        (charts.size * charts.height * 4) as usize,
                    )
                },
            )
        },
    );
    let mut direction = visibility.resolve(|| field::visibility(grid, solids, stages));
    let irradiance = bounce.resolve(|| {
        let (_, sky) = direction.split_at(4 * count);
        light::bounce(grid, &columns, solids, sky, sun, quality)
    });
    direction.truncate(4 * count);
    let floor = if let Some(ground) = ground {
        ground.resolve(|| {
            if let Some(feet) = &feet {
                return interior::contacts(grid.floor, physical, surfaces, feet);
            }
            let contact = stages
                .read(3, floor_key.finish(), floor_bytes)
                .resolve(|| field::floor(grid, solids));
            light::compose(grid, &irradiance, contact)
        })
    } else {
        // The water atlas already carries the regular contact map.
        // Reuse both floor slots for geometry and traffic on the quay.
        apron::bake(stages, contacts.clone(), physical)
    };
    Daylight {
        direction,
        irradiance,
        floor,
        charts,
        atlas,
        brick_key,
        occlusion_key: contacts.finish(),
    }
}

#[cfg(test)]
mod tests;
