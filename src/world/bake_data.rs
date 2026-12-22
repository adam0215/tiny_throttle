//! Static indirect light fields for the game and Studio. All bake work is
//! confined to scene preparation. Textures are RGBA8 linear, X fastest.
mod bricks;
mod charts;
mod field;
mod light;
mod sun;
use super::blueprint::Scene;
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
    pub dims: [u32; 3],
    pub floor_size: u32,
    pub brick_dims: [u32; 3],
    pub bricks: Vec<u8>,
    pub(super) shadow_interest: Vec<glam::Vec4>,
    pub chart_size: u32,
    pub charts: Vec<u8>,
    pub irradiance: Vec<u8>,
    pub direction: Vec<u8>,
    pub floor: Vec<u8>,
    pub report: Report,
}

pub fn bake(sun: Vec3, quality: Quality, cached: bool) -> Bake {
    for_scene(&Scene::new(), sun, quality, cached)
}

pub(super) fn for_scene(scene: &Scene, sun: Vec3, quality: Quality, cached: bool) -> Bake {
    let cache = if cached { Cache::local() } else { None };
    generate(scene, sun, quality, cache.as_ref())
}

struct Stages<'a> {
    cache: Option<&'a Cache>,
    report: Report,
}

impl Stages<'_> {
    fn resolve(
        &mut self,
        slot: u32,
        key: u64,
        size: usize,
        build: impl FnOnce() -> Vec<u8>,
    ) -> Vec<u8> {
        self.report.stages += 1;
        let slot = if self.report.quality == Quality::Quick {
            slot
        } else {
            slot + 100
        };
        if let Some(data) = self.cache.and_then(|cache| cache.read(slot, key, size)) {
            self.report.hits += 1;
            return data;
        }
        let bytes = build();
        debug_assert_eq!(bytes.len(), size);
        if let Some(cache) = self.cache {
            // The game can always run with an unwritable or absent cache.
            let _ = cache.write(slot, key, &bytes);
        }
        bytes
    }
}

fn generate(scene: &Scene, sun: Vec3, quality: Quality, cache: Option<&Cache>) -> Bake {
    let start = Instant::now();
    let mut stages = Stages {
        cache,
        report: Report {
            quality,
            ..Report::default()
        },
    };
    let grid = Grid::new(quality);
    let surfaces: Vec<_> = scene.batch.surfaces().collect();
    let solids: Vec<_> = surfaces.iter().copied().filter_map(Solid::new).collect();
    let bricks = bricks::Layout::new(&solids, quality);
    let charts = charts::Layout::new(&surfaces, quality);
    let mut contacts = DefaultHasher::new();
    contacts.write(b"directional-face-ao-v2");
    contacts.write_u32(charts.size);
    for s in &surfaces {
        contacts.write(bytemuck::bytes_of(&s.center.to_array()));
        contacts.write(bytemuck::bytes_of(&s.size.to_array()));
        contacts.write(bytemuck::bytes_of(&s.rotation.to_array()));
        contacts.write_u8(u8::from(s.cylinder));
    }

    // Geometry changes invalidate all stages. Material edits and sun changes
    // reuse the directional field. Only local geometry and lamps affect contact.
    let mut shapes = DefaultHasher::new();
    shapes.write(b"probe-layout-v2");
    shapes.write_u32(grid.width);
    shapes.write_u32(grid.layers);
    let mut floor_key = DefaultHasher::new();
    floor_key.write(b"contact-v1");
    floor_key.write_u32(grid.floor);
    let mut material = DefaultHasher::new();
    material.write(b"diffuse-v4");
    for solid in &solids {
        let extent = [solid.lo.to_array(), solid.hi.to_array()];
        let geometry = bytemuck::bytes_of(&extent);
        let color = solid.color.to_array();
        if !solid.lamp {
            shapes.write(geometry);
            shapes.write_u32(solid.radius.to_bits());
        }
        material.write(geometry);
        material.write_u8(u8::from(solid.lamp));
        material.write(bytemuck::bytes_of(&color));
        if solid.lo.z < field::FLOOR_REACH {
            floor_key.write(geometry);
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

    let count = grid.probes();
    let floor_bytes = grid.pixels() * 4;
    let mut direction = stages.resolve(1, shapes.finish(), 5 * count, || {
        field::visibility(grid, &solids)
    });
    let sky = direction.split_off(4 * count);
    let irradiance = stages.resolve(2, material.finish(), 4 * count, || {
        light::bounce(grid, &solids, &sky, sun, quality)
    });
    let contact = stages.resolve(3, floor_key.finish(), floor_bytes, || {
        field::floor(grid, &solids)
    });
    let floor = stages.resolve(4, composite.finish(), floor_bytes, || {
        light::compose(grid, &irradiance, contact)
    });
    let mut local = DefaultHasher::new();
    local.write(b"near-field-v1");
    local.write_u64(material.finish());
    local.write_u32(bricks.intervals);
    let near_light = stages.resolve(5, local.finish(), bricks.size(), || {
        bricks.build(grid, &solids, &irradiance)
    });
    let occlusion = stages.resolve(6, contacts.finish(), charts.texels * 4, || {
        charts.occlusion(&surfaces)
    });
    local.write_u64(contacts.finish());
    let faces = stages.resolve(
        7,
        local.finish(),
        (charts.size * charts.size * 4) as usize,
        || charts.build(grid, &irradiance, &direction, &occlusion, &bricks),
    );
    let report = Report {
        elapsed: start.elapsed(),
        probes: count + bricks.used,
        refined: bricks.used,
        bytes: direction.len() + irradiance.len() + floor.len() + near_light.len() + faces.len(),
        ..stages.report
    };
    // Rank projected cells by small fittings and luminous gate strips.
    // The full geometry is still drawn for every crop to retain distant casters.
    let shadow_interest = surfaces
        .iter()
        .map(|s| {
            let weight = if s.paint[3] == 2. {
                10.
            } else if s.size.min_element() < 0.1 {
                1.
            } else {
                0.35
            };
            s.center.extend(weight)
        })
        .collect();
    Bake {
        shadow_interest,
        dims: [grid.width, grid.width, grid.layers],
        floor_size: grid.floor,
        brick_dims: bricks.dims,
        bricks: near_light,
        chart_size: charts.size,
        charts: faces,
        irradiance,
        direction,
        floor,
        report,
    }
}

#[cfg(test)]
mod tests;
