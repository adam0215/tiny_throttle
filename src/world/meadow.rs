//! Ground cover is indexed by the same heightfield triangles as flight.
//! Each cell stores four elevations, a biome and sixteen planting sites.
//! Occupancy and patch bounds are baked once. The flight pass only submits
//! immutable visible ranges, and the vertex shader opens individual shoots.
use super::blueprint::{Scene, Site};
use bytemuck::{Pod, Zeroable};
use frottle_flight::HeightField;
use frottle_frame::{Bounds, Cluster, Frustum, Part};
use glam::{Quat, Vec2, Vec3, vec2};
use std::cell::RefCell;
use wgpu::{util::DeviceExt, *};

const EDGE: usize = Site::GRID - 1;
const TILE: usize = 4;
const CLOSE: f32 = 16.;
const RANGE: f32 = 40.;
// Two independently seeded shoots per live slot. The first eight survive
// into the next range. Pebbles use a separate vertex prefix in meadow.wgsl.
const SHOOTS: u16 = 32;
const DETAIL: u32 = SHOOTS as u32 * 6 + 12;
const DISTANT: u32 = 8 * 6;
const ALL: u32 = 0xffff;
const TIDAL: u32 = 1 << 31;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Bed {
    origin_pitch: [f32; 3],
    elevation: [f32; 4],
    pigment: [u8; 4],
    seed: u32, // MSB marks tidal ground.
    live: u32, // Occupancy in the low word, four corner growths in the high word.
}

pub(super) fn layout() -> VertexBufferLayout<'static> {
    const ATTR: [VertexAttribute; 4] = vertex_attr_array![
        0=>Float32x3,1=>Float32x4,2=>Unorm8x4,3=>Uint32x2
    ];
    VertexBufferLayout {
        array_stride: size_of::<Bed>() as u64,
        step_mode: VertexStepMode::Instance,
        attributes: &ATTR,
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "saturated UNORM8 colour and density"
)]
fn pigment(rgba: [f32; 4]) -> [u8; 4] {
    rgba.map(|x| (x.clamp(0., 1.) * 255.).round() as u8)
}

// Encode the biome at terrain vertices once. Adjacent beds agree on each edge,
// while the full-precision centre sample retains narrow gullies and wheel ruts.
fn corners(site: &Site) -> Vec<u8> {
    let mut density = Vec::with_capacity(Site::GRID * Site::GRID);
    let metres = |n: usize| (n as f32 - 256.) * site.pitch;
    for y in 0..Site::GRID {
        for x in 0..Site::GRID {
            let growth = site.place.biome(metres(x), metres(y))[3];
            let q = pigment([growth, 0., 0., 0.])[0];
            density.push(q.saturating_add(8) / 17);
        }
    }
    density
}

fn sow(grid: &[u8], x: usize, y: usize) -> u32 {
    let start = y * Site::GRID + x;
    [0, 1, Site::GRID, Site::GRID + 1]
        .into_iter()
        .rev()
        .fold(0, |packed, offset| {
            let growth = grid.get(start + offset).copied().unwrap_or_default();
            (packed << 4) | u32::from(growth)
        })
}

fn occupancy(site: &Site, field: HeightField<'_>) -> Vec<u32> {
    let pitch = site.pitch;
    let mut live = vec![ALL; EDGE * EDGE];
    let cell = |p: Vec3| {
        (p.truncate() / pitch + Vec2::splat(256.))
            .clamp(Vec2::ZERO, Vec2::splat(EDGE as f32))
            .as_uvec2()
    };
    for object in &site.parts {
        let bounds = object.bounds();
        let lower = Vec3::from_array(bounds.min);
        let upper = Vec3::from_array(bounds.max);
        let a = cell(lower - 0.14);
        let b = cell(upper + 0.14);
        let (origin, size, rotation, _) = object.pose();
        let origin = Vec3::from_array(origin);
        let inverse = Quat::from_array(rotation).inverse();
        let margin = Vec3::splat(0.103 + 0.091 * pitch).with_z(0.22);
        let extent = Vec3::from_array(size) * 0.5 + margin;
        for row in a.y..=(b.y.min(511)) {
            for column in a.x..=(b.x.min(511)) {
                let Some(bits) = live.get_mut(row as usize * EDGE + column as usize) else {
                    continue;
                };
                if *bits == 0 {
                    continue;
                }
                let at = vec2(column as f32 - 256., row as f32 - 256.) * pitch;
                let mid = at + pitch * 0.5;
                let z = field.sample(mid.x, mid.y).0;
                if lower.z > z + pitch + 0.42 || upper.z < z - pitch - 0.06 {
                    continue;
                }
                for i in 0..16u32 {
                    let p = at + (vec2((i & 3) as f32, (i >> 2) as f32) + 0.5) * (pitch * 0.25);
                    let h = field.sample(p.x, p.y).0;
                    let local = inverse * (p.extend(h + 0.152) - origin);
                    if local.abs().cmple(extent).all() {
                        *bits &= !(1 << i);
                    }
                }
            }
        }
    }
    live
}

#[derive(Default)]
pub(super) struct Seeds {
    beds: Vec<Bed>,
    patches: Vec<Part<[u32; 3]>>,
}

impl Seeds {
    pub(super) fn bake(site: &Site, scene: &Scene) -> Self {
        let mut seeds = Self::default();
        if let Some(field) = HeightField::new(&site.heights, Site::GRID, site.pitch) {
            seeds.cover(site, field);
        }
        // Designated seams can grow through elevated surfaces such as paving,
        // so their roots need no second terrain query or hardcoded world ID.
        let mut start = seeds.count();
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        for marker in scene.batch.surfaces().filter(|s| s.is_tuft()) {
            let axis = marker.rotation * Vec3::Z * marker.size.z;
            let root = marker.center - axis * 0.5;
            let width = marker.size.x.max(marker.size.y);
            let half = Vec3::splat(width + 0.23) + axis.abs();
            if seeds.count() > start
                && (seeds.count() - start == 24
                    || (root.clamp(lo, hi) - root).length_squared() > 100.)
            {
                seeds.patch(start, lo, hi, true);
                start = seeds.count();
                lo = Vec3::splat(f32::INFINITY);
                hi = -lo;
            }
            lo = lo.min(root - half);
            hi = hi.max(root + half);
            let [r, g, b, _] = marker.paint;
            seeds.beds.push(Bed {
                origin_pitch: root.with_z(-width).to_array(),
                elevation: [root.z, axis.x, axis.y, axis.z],
                pigment: pigment([r, g, b, 1.]),
                seed: (root.x.to_bits().rotate_left(11) ^ root.y.to_bits()) & !TIDAL,
                live: u32::MAX,
            });
        }
        seeds.patch(start, lo, hi, true);
        seeds
    }

    fn count(&self) -> u32 {
        u32::try_from(self.beds.len()).unwrap_or_else(|_| unreachable!("finite terrain and scene"))
    }

    fn patch(&mut self, start: u32, lo: Vec3, hi: Vec3, explicit: bool) {
        let end = self.count();
        if start == end {
            return;
        }
        let bounds = Bounds::new(lo.into(), hi.into())
            .unwrap_or_else(|| unreachable!("authored terrain patch"));
        self.patches.push(Part {
            bounds,
            detail_m: CLOSE,
            limit_m: RANGE,
            payload: [start, end, u32::from(explicit)],
        });
    }

    fn cover(&mut self, site: &Site, field: HeightField<'_>) {
        let live = occupancy(site, field);
        let growth = corners(site);
        let waterline = site.place.water().map_or(f32::NEG_INFINITY, |w| w.level);
        let pitch = site.pitch;
        let xy = |x: usize, y: usize| vec2(x as f32 - 256., y as f32 - 256.) * pitch;
        let height = |x, y| {
            site.heights
                .get(y * Site::GRID + x)
                .copied()
                .unwrap_or_default()
        };
        for row in (0..EDGE).step_by(TILE) {
            for column in (0..EDGE).step_by(TILE) {
                let start = self.count();
                let mut low = f32::INFINITY;
                let mut high = f32::NEG_INFINITY;
                for y in row..row + TILE {
                    for x in column..column + TILE {
                        let Some(&bits) = live.get(y * EDGE + x) else {
                            continue;
                        };
                        if bits == 0 {
                            continue;
                        }
                        let h = [
                            height(x, y),
                            height(x + 1, y),
                            height(x, y + 1),
                            height(x + 1, y + 1),
                        ];
                        let a = h.into_iter().fold(f32::INFINITY, f32::min);
                        let b = h.into_iter().fold(f32::NEG_INFINITY, f32::max);
                        let tidal = a <= waterline + 0.055
                            && site
                                .shore
                                .cells
                                .get(y * Site::GRID + x)
                                .is_some_and(|c| c.depth_m > -3.4);
                        if (tidal && b <= waterline + 0.041) || b - a > pitch * 0.806 {
                            continue;
                        }
                        let p = xy(x, y);
                        let m = p + pitch * 0.5;
                        let rgba = site.place.biome(m.x, m.y);
                        let seed = u32::try_from(x).unwrap_or_default().wrapping_mul(0x71a47d9)
                            ^ u32::try_from(y)
                                .unwrap_or_default()
                                .wrapping_mul(0x95d3acfb);
                        let corners = sow(&growth, x, y);
                        if rgba[3] < 0.087 && corners == 0 && (seed >> 28) > 4 {
                            continue;
                        }
                        low = low.min(a);
                        high = high.max(b);
                        self.beds.push(Bed {
                            origin_pitch: p.extend(pitch).into(),
                            elevation: h,
                            pigment: pigment(rgba),
                            seed: (seed & !TIDAL) | if tidal { TIDAL } else { 0 },
                            live: if site.place == super::Place::Appelbacken {
                                super::blueprint::appelbacken::wheel_clearance(p, pitch, bits)
                            } else {
                                bits
                            } | (corners << 16),
                        });
                    }
                }
                // Allow for the spread of a bent seed head and the rise
                // under its far edge before testing against an opaque wall.
                let lo = (xy(column, row) - 0.97).extend(low - 0.077);
                let hi = (xy(column + TILE, row + TILE) + 0.97).extend(high + 1.36);
                self.patch(start, lo, hi, false);
            }
        }
    }

    pub(super) fn upload(self, device: &Device) -> Option<Meadow> {
        if self.beds.is_empty() {
            return None;
        }
        let mut indices = Vec::with_capacity(DETAIL as usize);
        for i in 0..SHOOTS {
            let a = 8 + i * 4;
            indices.extend([a, a + 1, a + 2, a, a + 2, a + 3]);
        }
        indices.extend([0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0, 4]);
        let upload = |contents, usage| {
            device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Ground cover"),
                contents,
                usage,
            })
        };
        let clusters = Cluster::build(&self.patches).collect();
        let scratch = vec![[0; 3]; self.patches.len()].into_boxed_slice();
        Some(Meadow {
            vertices: upload(bytemuck::cast_slice(&self.beds), BufferUsages::VERTEX),
            indices: upload(bytemuck::cast_slice(&indices), BufferUsages::INDEX),
            patches: self.patches,
            clusters,
            scratch: RefCell::new(scratch),
        })
    }
}

pub(super) struct Meadow {
    vertices: Buffer,
    indices: Buffer,
    patches: Vec<Part<[u32; 3]>>,
    clusters: Vec<Cluster>,
    scratch: RefCell<Box<[[u32; 3]]>>,
}

impl Meadow {
    pub(super) fn draw(&self, pass: &mut RenderPass<'_>, frustum: &Frustum) {
        let mut scratch = self.scratch.borrow_mut();
        let [near, far] = frustum
            .collect_clustered(&self.patches, &self.clusters, &mut scratch)
            .unwrap_or_else(|_| unreachable!("one range per meadow tile"));
        if near + far == 0 {
            return;
        }
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint16);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        let (close, distant) = scratch.split_at(near);
        for (ranges, count) in [(close, DETAIL), (distant.split_at(far).0, DISTANT)] {
            for [first, last, explicit] in merged(ranges) {
                let end = if explicit == 0 { count } else { 12 };
                pass.draw_indexed(0..end, 0, first..last);
            }
        }
    }
}

// Frustum compaction fills the far partition backwards. Join either ordering
// without sorting or retaining hidden beds across an occluded row.
fn merged(ranges: &[[u32; 3]]) -> impl Iterator<Item = [u32; 3]> {
    let mut remaining = ranges.iter().copied().peekable();
    std::iter::from_fn(move || {
        let [mut start, mut end, kind] = remaining.next()?;
        while let Some([a, b, _]) =
            remaining.next_if(|&[a, b, k]| kind == k && (b == start || a == end))
        {
            start = start.min(a);
            end = end.max(b);
        }
        Some([start, end, kind])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Place, View};
    use glam::camera::rh::view;

    #[test]
    fn adjacent_patches_reuse_boundaries_and_contiguous_draws() {
        let mut line = vec![0; Site::GRID + 3];
        for (i, v) in line.iter_mut().enumerate() {
            *v = u8::try_from(i % 16).unwrap_or_default();
        }
        assert_eq!(sow(&line, 0, 0), 0x2110);
        assert_eq!(sow(&line, 1, 0), 0x3221);
        let tiles = [
            [2, 4, 0],
            [4, 7, 0],
            [7, 9, 1],
            [9, 10, 1],
            [14, 15, 0],
            [12, 14, 0],
        ];
        let expected = [[2, 7, 0], [7, 10, 1], [12, 15, 0]];
        let allocation = allocation_counter::measure(|| assert!(merged(&tiles).eq(expected)));
        assert_eq!(allocation.count_total, 0);
    }

    #[test]
    fn planted_sites_clear_the_barn_floor_and_track() -> Result<(), &'static str> {
        let scene = Scene::at(Place::Appelbacken);
        let site = Site::build(&scene);
        let field = HeightField::new(&site.heights, Site::GRID, site.pitch).ok_or("terrain")?;
        let bits = occupancy(&site, field);
        let at = |x: usize, y: usize| bits.get(y * EDGE + x).copied();
        assert_eq!(at(262, 256), Some(0), "centre of the barn");
        assert_eq!(at(225, 211), Some(0), "kart start");
        assert_eq!(at(300, 351), Some(ALL), "open field");
        let seeds = Seeds::bake(&site, &scene);
        assert!(seeds.beds.len() > EDGE * EDGE / 2);
        let chunks: Vec<_> = Cluster::build(&seeds.patches).collect();
        let mut scratch = vec![[0; 3]; seeds.patches.len()];
        let count = |eye: Vec3, slots: &mut [[u32; 3]]| {
            let vp = View::projection(1.31, 16. / 9.) * view::look_to_mat4(eye, Vec3::X, Vec3::Z);
            let f = Frustum::new(vp.transpose().to_cols_array_2d(), eye.into());
            f.collect_clustered(&seeds.patches, &chunks, slots)
        };
        let alloc = allocation_counter::measure(|| {
            let Ok([near, far]) = count(Vec3::new(-24., 0., 25.), &mut scratch) else {
                unreachable!()
            };
            assert!(near > 0 && far > 0);
            assert_eq!(count(Vec3::new(-24., 0., 195.), &mut scratch), Ok([0; 2]));
        });
        assert_eq!(alloc.count_total, 0);
        Ok(())
    }

    #[test]
    fn seams_follow_the_authored_root_instead_of_sampling_sea_level() -> Result<(), &'static str> {
        let mut scene = Scene::default();
        let root = Vec3::new(1.5, 2.1, 7.);
        let q = Quat::from_rotation_x(0.422);
        let axis = q * Vec3::Z * 0.428;
        scene.batch.tuft(
            root + axis * 0.5,
            Vec3::new(0.35, 0.31, 0.428),
            q,
            [0.25, 0.41, 0.16, 27.],
        );
        let seeds = Seeds::bake(&Site::default(), &scene);
        let [one] = seeds.beds.as_slice() else {
            return Err("authored tuft lost");
        };
        let [x, y, width] = one.origin_pitch;
        let [z, ax, ay, az] = one.elevation;
        assert!(Vec3::new(x, y, z).distance(root) < 0.00001);
        assert!(Vec3::new(ax, ay, az).distance(axis) < 0.00001);
        assert_eq!(width, -0.35);
        Ok(())
    }
}
