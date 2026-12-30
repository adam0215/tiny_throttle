//! Static boundary conditions in metres. The game, Studio, acoustic sampler
//! and headless flights share this field. Bridges shelter a wave without
//! displacing the water beneath them. Solid pilings cast a downstream wake.
use super::{Settings, Site, channel};
use frottle_flight::{Fixture, WaterCell};
use frottle_workers::bake::Cache;
use glam::{Mat3, Quat, Vec2, Vec3};
use std::hash::{DefaultHasher, Hasher};

const EDGE: usize = Site::GRID;
const AREA: usize = EDGE * EDGE;
const CENTRE: f32 = (EDGE / 2) as f32;
const MAX_SHORE: f32 = 16.;
const TILE: usize = 64;

#[derive(Default)]
pub(in crate::world) struct Shore {
    pub cells: Vec<WaterCell>,
    pub atlas: Vec<u8>,
    pub harbour: super::harbour::Harbour,
}

#[derive(Default, Copy, Clone)]
struct Shoreline {
    depth: f32,
    structure: f32,
    shelter: f32,
    obstruction_top: f32,
    overhang_base: f32,
    distance: f32,
}

fn index(x: usize, y: usize) -> usize {
    y * EDGE + x
}
fn uv(i: usize) -> Vec2 {
    Vec2::new((i % EDGE) as f32, (i / EDGE) as f32)
}
fn at(field: &[Shoreline], i: usize) -> Shoreline {
    field.get(i).copied().unwrap_or_default()
}
fn pos(i: usize, pitch: f32) -> Vec2 {
    (uv(i) - Vec2::splat(CENTRE)) * pitch
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Finite fixture bounds clipped to the grid"
)]
fn mark(field: &mut [Shoreline], pitch: f32, level: f32, f: &Fixture) {
    let (p, size, rotation, round) = f.pose();
    let rotation = Quat::from_array(rotation);
    let half = Vec3::from_array(size) * 0.5;
    let extent = Mat3::from_quat(rotation).abs() * half;
    let center = Vec3::from_array(p);
    let bottom = center.z - extent.z - level;
    if bottom > 9. || center.z + extent.z < level - 0.15 {
        return;
    }
    let c = center.truncate() / pitch + Vec2::splat(CENTRE);
    let span = extent.truncate() / pitch + Vec2::splat(1.);
    let lo = (c - span).max(Vec2::ZERO);
    let hi = (c + span).min(Vec2::splat(2. * CENTRE));
    if lo.x > hi.x || lo.y > hi.y {
        return;
    }
    let inverse = rotation.conjugate();
    for row in lo.y as usize..=hi.y as usize {
        for col in lo.x as usize..=hi.x as usize {
            let k = index(col, row);
            let Some(cell) = field.get_mut(k) else {
                continue;
            };
            let p = pos(k, pitch);
            let d = inverse * (p.extend(level) - center);
            let edge = if round {
                d.truncate().length() - half.x
            } else {
                (d.truncate().abs() - half.truncate()).max_element()
            };
            let cover = (1. - edge / pitch).clamp(0., 1.);
            if bottom <= 0.06 && d.z.abs() < half.z + 0.12 {
                cell.structure = cell.structure.max(cover);
                cell.distance = cell.distance.min(edge.abs());
                cell.obstruction_top = cell
                    .obstruction_top
                    .max((center.z + extent.z - level) * cover);
            } else if bottom > 0.06 && cover > 0.2 {
                cell.overhang_base = cell.overhang_base.min(bottom);
            }
            cell.shelter = cell.shelter.max(cover * (1. - bottom.max(0.) * 0.092));
        }
    }
}

fn shore_distances(field: &mut [Shoreline], pitch: f32) {
    let diag = pitch * std::f32::consts::SQRT_2;
    for reverse in [false, true] {
        let step = if reverse { 1_isize } else { -1 };
        for j in 0..AREA {
            let k = if reverse { AREA - j - 1 } else { j };
            let mut d = at(field, k).distance;
            if d < 0.01 {
                continue;
            }
            let edge = EDGE.cast_signed();
            let x = (k % EDGE).cast_signed();
            for (dx, dy, w) in [
                (step, 0, pitch),
                (0, step, pitch),
                (-1, step, diag),
                (1, step, diag),
            ] {
                if !(0..edge).contains(&(x + dx)) {
                    continue;
                }
                let Some(i) = k.checked_add_signed(dx + dy * edge) else {
                    continue;
                };
                if let Some(neighbour) = field.get(i) {
                    d = d.min(w + neighbour.distance);
                }
            }
            if let Some(cell) = field.get_mut(k) {
                cell.distance = d;
            }
        }
    }
}

fn slope(field: &[Shoreline], k: usize, pitch: f32, key: fn(Shoreline) -> f32) -> Vec2 {
    let west = k - usize::from(!k.is_multiple_of(EDGE));
    let east = k + usize::from(!(k + 1).is_multiple_of(EDGE));
    let south = k.saturating_sub(EDGE);
    let north = (k + EDGE).min(AREA - 1);
    Vec2::new(
        key(at(field, east)) - key(at(field, west)),
        key(at(field, north)) - key(at(field, south)),
    ) / (pitch * 2.)
}

// Resolve the upwind fetch in eight directions, combining the broad lobe
// of swell with shorter cross waves. Cache tiles include their upstream halo.
fn response(field: &[Shoreline], k: usize, pitch: f32, s: Settings) -> [u8; 8] {
    let c = at(field, k);
    if c.depth < -0.5 {
        return [0, 128, 0, 0, 128, 128, 0, 0];
    }
    let mut swell = 0.;
    let mut cross = 0.;
    let mut echo = 0.;
    let mut open = 0.;
    let x = k % EDGE;
    let y = k / EDGE;
    for (dx, dy) in [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ] {
        let axis = Vec2::new(dx as f32, dy as f32).normalize();
        let mut light = 1_f32;
        for r in [1, 2, 3, 5, 8, 12, 17, 23] {
            let (Some(u), Some(v)) = (x.checked_add_signed(r * dx), y.checked_add_signed(r * dy))
            else {
                break;
            };
            if u >= EDGE || v >= EDGE {
                break;
            }
            let b = at(field, index(u, v));
            let obstruction = if b.depth <= 0. {
                1.
            } else {
                b.structure.max(0.52 * b.shelter)
            };
            light = light.min(1. - obstruction * (1. - r as f32 / 32.));
        }
        open += light;
        let facing = axis.dot(Vec2::new(-0.8, -0.6));
        swell += light * facing.max(0.).powi(3);
        cross += light * axis.dot(Vec2::new(0.385, -0.923)).max(0.).powi(3);
        echo += (1. - light) * (-facing).max(0.).powi(3);
    }
    let exposure = 0.589 * (swell * 0.82 + cross * 0.18);
    let impact = (1. - c.distance / 5.).max(0.);
    let shallow = (1. - c.depth / 1.26).clamp(0., 1.);
    let damping = 1. - c.structure * 0.65 - c.shelter * 0.23;
    // An opening to windward alone cannot sustain an ocean swell in a
    // basin. Short fetch across the wave front attenuates coherent trains.
    // The bank is also a phase screen. Use metre-scale group variation
    // here so camera, audio and impact tests see exactly the same motion.
    let p = pos(k, pitch);
    let spreading = (open * 0.125_f32).powi(2);
    let bay = 0.18 + 0.82 * spreading;
    let group = (p.x * 0.095 + p.y * 0.193).sin();
    let turn = (p.x * 0.308 - p.y * 0.081).cos();
    let skew = (p.x * 0.23 + p.y * 0.261 + 2. * turn).sin();
    let spread = 0.78 + 0.15 * group - 0.069 * turn;
    let amplitude =
        s.wind * (0.14 + 0.86 * exposure) * damping * (1. - shallow * 0.19) * bay * spread;
    let phase = 0.22 * impact
        + 0.11 * (swell - cross)
        + 0.32 * shallow
        + 0.29 * group
        + 0.22 * turn
        + 0.17 * skew;
    let reflection = 0.32 * echo * (0.27 + 0.73 * impact);
    let gradient = slope(field, k, pitch, |c| c.distance).normalize_or_zero();
    let mut drift = Vec2::from_array(s.drift);
    if let Some(center) = s.channel {
        let y = pos(k, pitch).y;
        drift.x = 0.5 * (center(y + 1.) - center(y - 1.)) * drift.y;
    }
    drift -= gradient * drift.dot(gradient).min(0.) * impact;
    drift += gradient.perp() * c.structure * 0.068;
    drift *= 1. - 0.45 * c.shelter;
    [
        channel(amplitude),
        channel(0.5 + 0.5 * phase),
        channel(reflection),
        channel(c.distance / MAX_SHORE),
        channel(0.5 + drift.x * 0.5),
        channel(0.5 + drift.y * 0.5),
        channel(c.structure),
        channel(c.shelter),
    ]
}

// The longest fetch ray samples 23 grid points past its starting cell.
// A change across a tile boundary must invalidate both sides of that ray.
fn tile_key(field: &[Shoreline], pitch: f32, s: Settings, x: usize, y: usize) -> u64 {
    const HALO: usize = 23;
    let mut key = DefaultHasher::new();
    key.write(b"shore-5");
    key.write_usize(x);
    key.write_usize(y);
    for f in [s.level, s.wind, s.drift[0], s.drift[1], pitch] {
        key.write_u32(f.to_bits());
    }
    for v in y.saturating_sub(HALO)..(y + TILE + HALO).min(EDGE) {
        let bounds = index(x.saturating_sub(HALO), v)..index((x + TILE + HALO).min(EDGE), v);
        for c in field.get(bounds).unwrap_or_default() {
            for a in [c.depth, c.structure, c.distance, c.shelter] {
                key.write_u32(a.to_bits());
            }
        }
    }
    key.finish()
}

fn tiles(field: &[Shoreline], pitch: f32, s: Settings, region: u32) -> Vec<[u8; 8]> {
    use rayon::prelude::*;

    let mut data = vec![[0; 8]; AREA];
    let Some(cache) = Cache::local() else {
        data.par_iter_mut()
            .with_min_len(EDGE * 4)
            .enumerate()
            .for_each(|(i, cell)| *cell = response(field, i, pitch, s));
        return data;
    };

    // Each worker owns complete rows in the result and disjoint cache slots.
    // The last column and band contain just the far edge of the survey.
    const COLUMNS: usize = EDGE.div_ceil(TILE);
    const { assert!(COLUMNS * COLUMNS <= 100) }
    let (rows, _) = data.as_chunks_mut::<EDGE>();
    let (failures, first_error) = rows
        .par_chunks_mut(TILE)
        .enumerate()
        .map(|(row, band)| {
            let y = row * TILE;
            let mut failed = 0_usize;
            let mut first = None;
            for x in (0..EDGE).step_by(TILE) {
                let cols = x..(x + TILE).min(EDGE);
                let slot = 50000
                    + region * 100
                    + u32::try_from(row * COLUMNS + x / TILE).unwrap_or_else(|_| unreachable!());
                let hash = tile_key(field, pitch, s, x, y);
                let length = band.len() * cols.len() * 8;
                let block = cache.read(slot, hash, length).unwrap_or_else(|| {
                    let mut out = Vec::with_capacity(length);
                    for v in y..y + band.len() {
                        for u in cols.clone() {
                            out.extend(response(field, index(u, v), pitch, s));
                        }
                    }
                    if let Err(error) = cache.write(slot, hash, &out) {
                        first.get_or_insert(error);
                        failed += 1;
                    }
                    out
                });
                for (line, bytes) in band.iter_mut().zip(block.chunks_exact(cols.len() * 8)) {
                    if let Some(target) = line.get_mut(cols.clone()) {
                        bytemuck::cast_slice_mut(target).copy_from_slice(bytes);
                    }
                }
            }
            (failed, first)
        })
        .reduce(|| (0, None), |(a, x), (b, y)| (a + b, x.or(y)));
    if let Some(error) = first_error {
        eprintln!("Shore cache unavailable · {failures} tiles · {error}");
    }
    data
}

impl Shore {
    /// Flight keeps the sampled water and acoustic echoes. The GPU and
    /// the sparse wall index now own everything needed from these pages.
    pub(in crate::world) fn uploaded(&mut self) {
        self.atlas = Vec::new();
        self.harbour.boundary = Vec::new();
    }

    pub(in crate::world) fn build(site: &Site) -> Self {
        let Some(s) = site.place.water() else {
            return Self::default();
        };
        let mut field = vec![Shoreline::default(); AREA];
        for (i, c) in field.iter_mut().enumerate() {
            let p = pos(i, site.pitch);
            c.overhang_base = 16.;
            c.depth = site.heights.get(i).map_or(5., |z| s.level - z);
            if let Some(bank) = s.channel
                && (p.x - bank(p.y)).abs() > 9.
            {
                c.depth = -8.;
            }
            c.distance = if c.depth <= 0. { 0. } else { MAX_SHORE };
        }
        for f in &site.parts {
            mark(&mut field, site.pitch, s.level, f);
        }
        shore_distances(&mut field, site.pitch);
        let packed = tiles(&field, site.pitch, s, site.place as u8 as u32);
        let mut cells = Vec::with_capacity(AREA);
        let mut atlas = vec![[0_u8; 4]; AREA * 4];
        for (i, (c, channels)) in field.iter().zip(packed).enumerate() {
            let [mut amp, phase, mut echo, distance, u, v, obstacle, cover] = channels;
            // Long swell still enters beneath the pier. The shelter term
            // mainly removes wind chop. Keep the exposed sea unchanged.
            if site.place == crate::world::Place::Skaret && c.depth > -0.5 {
                let fetch = f32::from(amp) / 255.;
                let shoal = ((c.depth + 0.12) / 0.64).clamp(0., 1.);
                amp = channel(fetch + (1. - fetch) * 0.43 * shoal);
                echo /= 3;
            }
            let convert = |b: u8| f32::from(b) * (1. / 255.);
            let signed = |b: u8| convert(b) * 2. - 1.;
            cells.push(WaterCell {
                depth_m: c.depth,
                amplitude: convert(amp),
                phase_m: signed(phase),
                reflected: convert(echo),
                current_mps: [signed(u), signed(v)],
                shore_m: convert(distance) * MAX_SHORE,
            });
            let dz = slope(&field, i, site.pitch, |c| c.depth);
            let dir = slope(&field, i, site.pitch, |c| c.distance).normalize_or_zero();
            let z = (c.depth * 0.0625 + 0.5).clamp(0., 1.);
            let extra = (z * 255.).fract();
            let up = |a: f32| channel(0.5 + 0.25 * a);
            let address = i % EDGE + (i / EDGE) * EDGE * 2;
            let layers = [
                (
                    0,
                    [
                        channel(z - extra / 255.),
                        channel(extra),
                        up(dz.x),
                        up(dz.y),
                    ],
                ),
                (EDGE, [amp, phase, echo, distance]),
                (2 * AREA, [u, v, obstacle, cover]),
                (
                    2 * AREA + EDGE,
                    [
                        channel(dir.x * 0.5 + 0.5),
                        channel(dir.y * 0.5 + 0.5),
                        channel(c.obstruction_top / 16.),
                        channel(c.overhang_base / 16.),
                    ],
                ),
            ];
            for (offset, rgba) in layers {
                if let Some(pixel) = atlas.get_mut(address + offset) {
                    *pixel = rgba;
                }
            }
        }
        Self {
            harbour: super::harbour::Harbour::build(site, &cells),
            cells,
            atlas: atlas.into_flattened(),
        }
    }
}

#[test]
fn cache_follows_the_last_wave_sample_across_the_tile_edge() -> Result<(), &'static str> {
    let place = crate::world::Place::Varvet;
    let water = place.water().ok_or("missing harbour")?;
    let open = Shoreline {
        depth: 2.,
        distance: MAX_SHORE,
        ..Default::default()
    };
    let mut field = vec![open; AREA];
    let read = |field: &[Shoreline]| {
        (
            tile_key(field, place.pitch(), water, TILE, TILE),
            response(field, index(TILE, TILE), place.pitch(), water),
        )
    };

    let before = read(&field);
    field
        .get_mut(index(TILE - 24, TILE))
        .ok_or("far bank")?
        .depth = -1.;
    assert_eq!(read(&field), before);
    field
        .get_mut(index(TILE - 23, TILE))
        .ok_or("near bank")?
        .depth = -1.;
    let after = read(&field);
    assert_ne!(after.0, before.0);
    assert_ne!(after.1, before.1);
    Ok(())
}
