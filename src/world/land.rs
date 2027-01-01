//! Patch-local heightfield. Shared edges always have metre-spaced samples,
//! even when neighbouring tiles choose different interior tessellations.
mod drainage;
use super::{View, blueprint::Site, surfaces::unorm};
use bytemuck::{Pod, Zeroable};
use frottle_frame::{Bounds, Frustum, Part};
use glam::Vec3;
use std::ops::Range;
use wgpu::{util::DeviceExt, *};

const EDGE: u32 = 32;
pub(super) const LOD_STEP: u32 = 4;
const TILES: u32 = 16;
const WIDTH: u32 = EDGE * TILES + 1;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal_silt: [i16; 4],
    biome: [u8; 4],
}

// The sign distinguishes standing grain from litter or sand. Decode before
// interpolation so field edges cannot mix the 8 bits of silt into the 7
// bits of cover. Neither sign ever produces the ambiguous SNORM16 minimum.
fn packed_soil(silt: u8, cover: f32) -> i16 {
    let bits = (i16::from(unorm(cover.abs()) >> 1) << 8) | i16::from(silt);
    if cover < 0. { -bits } else { bits }
}

pub(super) fn layout() -> VertexBufferLayout<'static> {
    const ATTR: [VertexAttribute; 3] = vertex_attr_array![0=>Float32x3,1=>Snorm16x4,2=>Unorm8x4];
    VertexBufferLayout {
        array_stride: size_of::<Vertex>() as u64,
        step_mode: VertexStepMode::Vertex,
        attributes: &ATTR,
    }
}

fn index(x: u32, y: u32) -> u32 {
    y * WIDTH + x
}

fn patch(out: &mut Vec<u32>, step: u32) {
    for y in (0..EDGE).step_by(step as usize) {
        for x in (0..EDGE).step_by(step as usize) {
            let a = index(x, y);
            let b = index(x + step, y);
            let c = index(x + step, y + step);
            let d = index(x, y + step);
            if step == 1 || (x > 0 && y > 0 && x + step < EDGE && y + step < EDGE) {
                out.extend([a, b, c, a, c, d]);
            } else {
                let centre = index(x + step / 2, y + step / 2);
                for (u, v, edge) in [
                    (a, b, y == 0),
                    (b, c, x + step == EDGE),
                    (c, d, y + step == EDGE),
                    (d, a, x == 0),
                ] {
                    if edge {
                        let corner = |i: u32| (u * (step - i) + v * i) / step;
                        for i in 0..step {
                            out.extend([centre, corner(i), corner(i + 1)]);
                        }
                    } else {
                        out.extend([centre, u, v]);
                    }
                }
            }
        }
    }
}

// Adjacent patches differ only by a translation of EDGE vertex indices.
// One reusable row fits in u16. Frustum compaction writes distant patches
// backwards, so the far row stores the same triangles in reverse tile order.
struct Row {
    start: u32,
    stride: u32,
    reverse: bool,
}

impl Row {
    fn bake(atlas: &mut Vec<u16>, step: u32, reverse: bool) -> Self {
        let start = u32::try_from(atlas.len()).unwrap_or_else(|_| unreachable!());
        let mut tile = Vec::new();
        patch(&mut tile, step);
        let stride = u32::try_from(tile.len()).unwrap_or_else(|_| unreachable!());
        for i in 0..TILES {
            let column = if reverse { TILES - 1 - i } else { i };
            atlas.extend(tile.iter().map(|k| {
                u16::try_from(k + column * EDGE).unwrap_or_else(|_| unreachable!("one terrain row"))
            }));
        }
        Self {
            start,
            stride,
            reverse,
        }
    }

    fn runs<'a>(&'a self, bases: &'a [i32]) -> impl Iterator<Item = (Range<u32>, i32)> + 'a {
        let step = if self.reverse {
            -(EDGE as i32)
        } else {
            EDGE as i32
        };
        bases.chunk_by(move |a, b| b - a == step).map(|run| {
            let count = u32::try_from(run.len()).unwrap_or_else(|_| unreachable!());
            let first = if self.reverse { TILES - count } else { 0 };
            let start = self.start + first * self.stride;
            let base = if self.reverse {
                run.last()
            } else {
                run.first()
            };
            (
                start..start + count * self.stride,
                *base.unwrap_or_else(|| unreachable!()),
            )
        })
    }
}

pub(super) struct Land {
    vertices: Buffer,
    indices: Buffer,
    tiles: Vec<Part<i32>>,
    levels: [Row; 3],
}

pub(super) struct Patches {
    vertices: Vec<Vertex>,
    tiles: Vec<Part<i32>>,
}

impl Patches {
    pub(super) fn bake(site: &Site) -> Option<Self> {
        use rayon::prelude::*;

        if site.heights.is_empty() {
            return None;
        }
        let pitch = site.pitch;
        let h = |x: u32, y: u32| {
            site.heights
                .get(index(x, y) as usize)
                .copied()
                .unwrap_or_default()
        };
        let xy = |x: u32| (x as f32 - 256.) * pitch;
        let sediment = drainage::bake(site);
        // The CPU height field, sediment and GPU vertices share row order.
        // Each normal only reads its neighbours in the finished height field.
        let vertices: Vec<_> = (0..WIDTH * WIDTH)
            .into_par_iter()
            .zip_eq(sediment.get(..(WIDTH * WIDTH) as usize)?)
            .with_min_len(WIDTH as usize * 4)
            .map(|(i, &silt)| {
                let (x, y) = (i % WIDTH, i / WIDTH);
                let dx = h(x.saturating_sub(1), y) - h((x + 1).min(WIDTH - 1), y);
                let dy = h(x, y.saturating_sub(1)) - h(x, (y + 1).min(WIDTH - 1));
                let normal = Vec3::new(dx, dy, 2. * pitch).normalize();
                let p = Vec3::new(xy(x), xy(y), h(x, y));
                let (biome, cover) = site.place.ground_cover(p, normal.z, f32::from(silt) / 255.);
                let packed = site.place.ground_normal(p, normal);
                let [nx, ny, nz] = (packed * 32767.).round().as_i16vec3().to_array();
                Vertex {
                    position: p.into(),
                    normal_silt: [nx, ny, nz, packed_soil(silt, cover)],
                    biome: biome.map(unorm),
                }
            })
            .collect();

        // The channel of a stream covers only part of its valley. Only an
        // open water plane can hide a whole tile at every possible trough.
        let ocean = site.place.water().filter(|s| s.channel.is_none());
        let submerged = ocean.map_or(f32::NEG_INFINITY, |s| s.level - super::water::EXCURSION);
        let curved = if ocean.is_some() { 278. } else { 163. };
        let mut tiles = Vec::new();
        for row in 0..TILES {
            for column in 0..TILES {
                let (x, y) = (column * EDGE, row * EDGE);
                let mut low = f32::INFINITY;
                let mut high = f32::NEG_INFINITY;
                let mut bend = 0_f32;
                let mut field = false;
                for v in y..=y + EDGE {
                    for u in x..=x + EDGE {
                        let z = h(u, v);
                        low = low.min(z);
                        high = high.max(z);
                        field |= vertices.get(index(u, v) as usize)?.normal_silt[3] < -255;
                        if u > x && u < x + EDGE && v > y && v < y + EDGE {
                            bend = bend
                                .max((2. * z - h(u - 1, v) - h(u + 1, v)).abs())
                                .max((2. * z - h(u, v - 1) - h(u, v + 1)).abs());
                        }
                    }
                }
                if high < submerged {
                    continue;
                }
                // The distant visual canopy can extend above the bare
                // heightfield. Never raise flight contacts or the light bake.
                let (top, detail) = if field {
                    (high + 0.84, 146.)
                } else {
                    (high, 54.)
                };
                let bounds = Bounds::new([xy(x), xy(y), low], [xy(x + EDGE), xy(y + EDGE), top])
                    .unwrap_or_else(|| unreachable!("finite authored heightfield"));
                tiles.push(Part {
                    bounds,
                    payload: i32::try_from(index(x, y)).ok()?,
                    detail_m: (bend * curved).clamp(detail, 312.),
                    limit_m: 3200.,
                });
            }
        }
        Some(Self { vertices, tiles })
    }

    pub(super) fn growth(&self) -> impl ExactSizeIterator<Item = u8> + '_ {
        self.vertices.iter().map(|v| v.biome[3])
    }

    pub(super) fn upload(self, device: &Device) -> Land {
        let Self { vertices, tiles } = self;
        let mut indices = Vec::new();
        let levels = [
            Row::bake(&mut indices, 1, false),
            Row::bake(&mut indices, LOD_STEP, false),
            Row::bake(&mut indices, LOD_STEP, true),
        ];
        let upload = |contents, usage| {
            device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Height patch atlas"),
                contents,
                usage,
            })
        };
        Land {
            vertices: upload(bytemuck::cast_slice(&vertices), BufferUsages::VERTEX),
            indices: upload(bytemuck::cast_slice(&indices), BufferUsages::INDEX),
            tiles,
            levels,
        }
    }
}

impl Land {
    pub(super) fn draw(&self, pass: &mut RenderPass<'_>, frustum: &Frustum) {
        self.draw_patches(pass, frustum, false);
    }

    pub(super) fn shadow(&self, pass: &mut RenderPass<'_>, projection: glam::Mat4) {
        let light = Frustum::new(projection.transpose().to_cols_array_2d(), [0.; 3]);
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint16);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        let detail = &self.levels[0];
        for tile in &self.tiles {
            if light.intersects(tile.bounds) {
                pass.draw_indexed(
                    detail.start..detail.start + detail.stride,
                    tile.payload,
                    0..1,
                );
            }
        }
    }

    pub(super) fn mirror(
        &self,
        pass: &mut RenderPass<'_>,
        view: &View,
        water: &super::water::Settings,
    ) {
        // The coarse row spans eight metres in the valley, wider than
        // the stream. Keep the same near bank in both views or the
        // reflected ray can see sky between the water and its edge.
        self.draw_patches(pass, &view.frustum(), water.channel.is_none());
    }

    fn draw_patches(&self, pass: &mut RenderPass<'_>, frustum: &Frustum, coarse: bool) {
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint16);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        let [detail, reduced, far] = &self.levels;
        let near = if coarse { reduced } else { detail };
        let mut offsets = [0; (TILES * TILES) as usize];
        let [close, distant] = frustum
            .collect(&self.tiles, &mut offsets)
            .unwrap_or_else(|_| unreachable!("one entry per patch"));
        let (front, tail) = offsets.split_at(close);
        for (range, base) in near.runs(front).chain(far.runs(tail.split_at(distant).0)) {
            pass.draw_indexed(range, base, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // CRC32 of the packed vertices and shore bytes verified against the
    // XXH64 pairs in Blood dfeed62's launch survey. The base offsets and
    // shared index rows come directly from its terrain culling tests.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    // Blood's packed ground vertices, draw order and four shore atlas
    // quadrants. The stream floor stays put as its stone obstructions change.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn shared_terrain_and_shore() -> Result<(), &'static str> {
        use crate::world::{Place, TestSite};

        for (place, count, bases, ground, water) in [
            (Place::Varvet, 63, 797029019, 0x6f5a9f7e, 0x484f53d3),
            (Place::Appelbacken, 256, 4153705809, 0x7075c8f2, 0xd743cccf),
            (Place::Skaret, 166, 272504328, 0x50e0d76e, 0x4057d79a),
            (Place::Koket, 256, 4153705809, 0xdf1adf0e, 0),
        ] {
            let site = TestSite::for_place(place);
            let land = Patches::bake(&site.site).ok_or("missing terrain")?;
            let offsets: Vec<_> = land.tiles.iter().map(|tile| tile.payload).collect();
            assert_eq!(offsets.len(), count, "{place:?}");
            assert_eq!(
                crc32fast::hash(bytemuck::cast_slice(&offsets)),
                bases,
                "{place:?}"
            );
            assert_eq!(
                crc32fast::hash(bytemuck::cast_slice(&land.vertices)),
                ground,
                "{place:?}"
            );
            assert_eq!(crc32fast::hash(&site.site.shore.atlas), water, "{place:?}");
        }

        let mut indices = Vec::new();
        for (step, reverse) in [(1, false), (LOD_STEP, false), (LOD_STEP, true)] {
            Row::bake(&mut indices, step, reverse);
        }
        assert_eq!(crc32fast::hash(bytemuck::cast_slice(&indices)), 1520894777);
        Ok(())
    }

    #[test]
    fn soil_weights_survive_snorm_vertex_fetch() {
        assert_eq!(size_of::<Vertex>(), 24);
        for silt in 0..=255_u8 {
            for cover in 0..=127_u8 {
                let packed = packed_soil(silt, f32::from(cover) / 127.);
                let value = f32::from(packed) / 32767.;
                let bits = (value * 32767.).round();
                assert_eq!(bits % 256., f32::from(silt));
                assert_eq!((bits / 256.).floor(), f32::from(cover));
            }
        }
    }

    #[test]
    fn standing_oats_keep_their_coverage_and_runoff_beyond_the_last_stalk() {
        let farm = crate::world::Place::Appelbacken;
        let p = Vec3::new(-270., -240., farm.ground(-270., -240.));
        let (_, cover) = farm.ground_cover(p, 1., 0.6);
        assert!(cover < -0.9, "unharvested oats, got {cover}");
        for silt in 0..=255_u8 {
            for weight in 1..=127_u8 {
                let packed = packed_soil(silt, -f32::from(weight) / 127.);
                assert!(packed < 0);
                let bits = packed.unsigned_abs();
                assert_eq!(bits & 255, u16::from(silt));
                assert_eq!(bits >> 8, u16::from(weight));
            }
        }
    }

    #[test]
    fn litter_and_sand_reach_their_closeups_but_leave_the_route_and_cliffs_clear() {
        use crate::world::Place::{Appelbacken, Skaret};
        let cover = |place: crate::world::Place, x, y| {
            let pitch = place.pitch();
            let dx = place.ground(x + pitch, y) - place.ground(x - pitch, y);
            let dy = place.ground(x, y + pitch) - place.ground(x, y - pitch);
            let up = Vec3::new(dx, dy, 2. * pitch).normalize().z;
            place
                .ground_cover(Vec3::new(x, y, place.ground(x, y)), up, 0.)
                .1
        };
        assert!(cover(Appelbacken, -194., 10.) > 0.9);
        assert_eq!(cover(Appelbacken, -62., -90.), 0.);
        assert!(cover(Skaret, -88., -18.) > 0.9);
        assert_eq!(
            Skaret.ground_cover(Vec3::new(-88., -18., 0.31), 0.42, 1.).1,
            0.
        );
        assert_eq!(Skaret.ground_cover(Vec3::new(-88., -18., 3.), 1., 1.).1, 0.);
    }

    #[test]
    fn row_draws_preserve_every_index_across_gaps_and_reversed_lods() {
        let mut atlas = Vec::new();
        for (step, reverse) in [(1, false), (4, false), (4, true)] {
            let row = Row::bake(&mut atlas, step, reverse);
            let mut offsets: Vec<_> = (0..TILES).map(|x| index(x * EDGE, 0) as i32).collect();
            offsets.extend([index(0, EDGE) as i32, index(2 * EDGE, EDGE) as i32]);
            if reverse {
                offsets.reverse();
            }
            let runs: Vec<_> = row.runs(&offsets).collect();
            assert_eq!(runs.len(), 3);
            let mut mesh = Vec::new();
            patch(&mut mesh, step);
            let expected = offsets
                .iter()
                .flat_map(|&base| mesh.iter().map(move |&i| i as i32 + base));
            let actual = runs.into_iter().flat_map(|(range, base)| {
                atlas
                    .get(range.start as usize..range.end as usize)
                    .unwrap_or_default()
                    .iter()
                    .map(move |&i| i32::from(i) + base)
            });
            assert!(actual.eq(expected));
        }
    }

    #[test]
    fn edges_stay_watertight_and_triangles_cover_one_tile() {
        for step in [1, 4] {
            let mut mesh = Vec::new();
            patch(&mut mesh, step);
            let mut area = 0.;
            for tri in mesh.as_chunks::<3>().0 {
                let [a, b, c] = tri.map(|k| Vec3::new((k % WIDTH) as f32, (k / WIDTH) as f32, 0.));
                let double = (b - a).cross(c - a).z;
                assert!(double > 0.);
                area += 0.5 * double;
            }
            assert_eq!(area, (EDGE * EDGE) as f32);
            for k in 0..=EDGE {
                for edge in [index(k, 0), index(k, EDGE), index(0, k), index(EDGE, k)] {
                    assert!(mesh.contains(&edge));
                }
            }
        }
    }
}
