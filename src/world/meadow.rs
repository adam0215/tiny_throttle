//! Ground cover is indexed by the same heightfield triangles as flight.
//! Each cell stores four elevations, a biome and sixteen planting sites.
//! Occupancy and patch bounds are baked once. The flight pass only submits
//! immutable visible ranges, and the vertex shader opens individual shoots.
use super::{
    Place,
    blueprint::{Scene, Site},
    foliage::distance,
    land::Patches,
    surfaces::unorm,
};
use bytemuck::{Pod, Zeroable};
use frottle_flight::HeightField;
use frottle_frame::{Bounds, Cluster, Frustum, Part};
use glam::{Quat, Vec2, Vec3, vec2};
use std::{cell::RefCell, sync::Arc};
use wgpu::{util::DeviceExt, *};

const EDGE: usize = Site::GRID - 1;
const TILE: usize = 4;
const BAND: usize = 4 * TILE;
const _: () = assert!(EDGE.is_multiple_of(BAND));
const CLOSE: f32 = 16.;
const RANGE: f32 = 40.;
// Continue individual clustered heads until a typical oat is 7 pixels tall.
const GRAIN_RANGE: f32 = distance(0.8, 7.2);
const PANICLE: f32 = distance(0.032, 5.);
// Two independently seeded shoots per live slot. The first eight survive
// into the next range. Pebbles use a separate vertex prefix in meadow.wgsl.
const SHOOTS: u16 = 32;
const PEBBLE_VERTICES: u16 = 13;
const DETAIL: u32 = SHOOTS as u32 * 6 + 6 * 9;
const DISTANT: u32 = 8 * 6;
const STALK_BASE: u16 = PEBBLE_VERTICES + SHOOTS * 4;
const STALK_VERTICES: u16 = 64;
const STALK_INDICES: u32 = (6 + 4 + 8 * 4) * 3;
const FULL: u32 = DETAIL + STALK_INDICES * SHOOTS as u32;
const SEAM: u32 = 1;
const OATS: u32 = 2;
const REEDS: u32 = 3;
const REED_BASE: u16 = STALK_BASE + SHOOTS * STALK_VERTICES;
const BLADES: u16 = 11;
const REED_INDICES: u32 = BLADES as u32 * 18 + 5 * 5 * 6;
const ALL: u32 = 0xffff;
const TIDAL: u32 = 1 << 31;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Bed {
    origin_pitch: [f32; 3],
    elevation: [f32; 4],
    pigment: [u8; 4],
    seed: u32, // Tidal bit, 7 random bits, 4-bit crop and 20 bits of local detail.
    live: u32, // Occupancy in the low word, four corner growths in the high word.
}

// Most tramlines are narrower than a planting cell. Keep a phase and
// two signed gradients instead of snapping flattened stems to two metres.
// The remaining random bits still vary the clumps along a straight run.
fn wheel_phase(place: Place, centre: Vec2) -> u32 {
    let Some(u) = place.tracks(centre) else {
        return 128 | (32 << 8) | (32 << 14);
    };
    let slope = |axis| {
        let a = place.tracks(centre - axis).unwrap_or(u);
        let b = place.tracks(centre + axis).unwrap_or(u);
        u32::from(unorm((32. + 224. * (b - a)).clamp(0., 63.) / 255.))
    };
    let phase = u32::from(unorm(u - u.floor()));
    phase | (slope(Vec2::X) << 8) | (slope(Vec2::Y) << 14)
}

// One connected stem, two curling flags and eight nodding spikelets. Match
// the vertex numbers in meadow.wgsl. All three ranges share one index prefix.
fn planting_indices() -> Vec<u16> {
    let mut indices = Vec::with_capacity((FULL + REED_INDICES) as usize);
    for i in 0..SHOOTS {
        let a = PEBBLE_VERTICES + i * 4;
        indices.extend([a, a + 1, a + 2, a, a + 2, a + 3]);
    }
    for a in 0..6 {
        let b = (a + 1) % 6;
        indices.extend([a, b, a + 6, b, b + 6, a + 6, a + 6, b + 6, 12]);
    }
    for i in 0..SHOOTS {
        let stem = STALK_BASE + i * STALK_VERTICES;
        for offset in [0, 2, 4, 8, 12] {
            let a = stem + offset;
            indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
        }
        for branch in 0..8 {
            let b = stem + 16 + branch * 6;
            indices.extend([
                b,
                b + 1,
                b + 2,
                b + 2,
                b + 1,
                b + 3,
                b + 2,
                b + 3,
                b + 4,
                b + 4,
                b + 3,
                b + 5,
            ]);
        }
    }
    // A fan of folded blades followed by a five-sided stem and catkin.
    // All parts share a root and a gust. A bare rush omits the catkin.
    for leaf in 0..BLADES {
        for row in 0..3 {
            let a = REED_BASE + leaf * 8 + row * 2;
            indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
        }
    }
    for row in 0..5 {
        let first = REED_BASE + BLADES * 8 + row * 5;
        for column in 0..5 {
            let a = first + column;
            let b = first + (column + 1) % 5;
            indices.extend([a, b, a + 5, b, b + 5, a + 5]);
        }
    }
    indices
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

// Adjacent beds share terrain vertices. Use the same quantised
// density as the ground shader, but still sample narrow ruts at the centre.
pub(super) fn plant(site: &Site, scene: &Scene) -> (Seeds, Option<Patches>) {
    use rayon::prelude::*;

    let (land, live) = rayon::join(
        || Patches::bake(site),
        || {
            HeightField::new(&site.heights, Site::GRID, site.pitch)
                .map(|field| occupancy(site, field))
        },
    );
    let mut markers = Seeds::default();
    markers.seams(scene);
    let (Some(terrain), Some(live)) = (&land, live) else {
        return (markers, land);
    };

    let growth: Vec<_> = terrain.growth().map(|q| q.saturating_add(8) / 17).collect();
    let mut bands: Vec<_> = (0..EDGE)
        .into_par_iter()
        .step_by(BAND)
        .map(|row| Seeds::band(site, &live, &growth, row))
        .collect();
    bands.push(markers);
    (Seeds::join(bands), land)
}

impl Seeds {
    // Preserve row and marker order when different bands finish first.
    // Patch ranges are local until we know the exact count in earlier bands.
    fn join(bands: Vec<Self>) -> Self {
        let mut seeds = Self {
            beds: Vec::with_capacity(bands.iter().map(|b| b.beds.len()).sum()),
            patches: Vec::with_capacity(bands.iter().map(|b| b.patches.len()).sum()),
        };
        for mut band in bands {
            let base = seeds.count();
            for patch in &mut band.patches {
                let [start, end, _] = &mut patch.payload;
                *start += base;
                *end += base;
            }
            seeds.beds.append(&mut band.beds);
            seeds.patches.append(&mut band.patches);
        }
        seeds
    }

    fn seams(&mut self, scene: &Scene) {
        // Designated seams can grow through elevated surfaces such as paving,
        // so their roots need no second terrain query or hardcoded world ID.
        let mut start = self.count();
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        let mut kind = SEAM;
        for marker in scene.batch.surfaces().filter(|s| s.is_tuft()) {
            let head = marker.reed_head();
            let next = if head.is_some() { REEDS } else { SEAM };
            let axis = marker.rotation * Vec3::Z * marker.size.z;
            let root = marker.center - axis * 0.5;
            let width = marker.size.x.max(marker.size.y);
            let half = Vec3::splat(width + 0.23) + axis.abs();
            if self.count() > start
                && (kind != next
                    || self.count() - start == 24
                    || (root.clamp(lo, hi) - root).length_squared() > 100.)
            {
                self.patch(start, lo, hi, kind, RANGE);
                start = self.count();
                lo = Vec3::splat(f32::INFINITY);
                hi = -lo;
            }
            kind = next;
            lo = lo.min(root - half);
            hi = hi.max(root + half);
            let [r, g, b, _] = marker.paint;
            self.beds.push(Bed {
                origin_pitch: root.with_z(-width).to_array(),
                elevation: [root.z, axis.x, axis.y, axis.z],
                pigment: [r, g, b, 1.].map(unorm),
                seed: (root.x.to_bits().rotate_left(11) ^ root.y.to_bits()) & !TIDAL,
                live: head.map_or(u32::MAX, |has_head| ALL | (u32::from(has_head) << 16)),
            });
        }
        self.patch(start, lo, hi, kind, RANGE);
    }

    fn count(&self) -> u32 {
        u32::try_from(self.beds.len()).unwrap_or_else(|_| unreachable!("finite terrain and scene"))
    }

    fn patch(&mut self, start: u32, lo: Vec3, hi: Vec3, kind: u32, limit_m: f32) {
        let end = self.count();
        if start == end {
            return;
        }
        let bounds = Bounds::new(lo.into(), hi.into())
            .unwrap_or_else(|| unreachable!("authored terrain patch"));
        self.patches.push(Part {
            bounds,
            detail_m: PANICLE,
            limit_m,
            payload: [start, end, kind],
        });
    }

    fn band(site: &Site, live: &[u32], growth: &[u8], first: usize) -> Self {
        // The farm can cover every cell. Leave room for sparser shoreline
        // strips to grow without reserving the entire grid of dry land.
        let cells = BAND * EDGE;
        let mut seeds = Self {
            beds: Vec::with_capacity(if site.place == Place::Appelbacken {
                cells
            } else {
                cells / 4
            }),
            patches: Vec::with_capacity(cells / (TILE * TILE)),
        };
        let waterline = site.place.water().map_or(f32::NEG_INFINITY, |w| w.level);
        let pitch = site.pitch;
        let xy = |x: usize, y: usize| vec2(x as f32 - 256., y as f32 - 256.) * pitch;
        let height = |x, y| {
            site.heights
                .get(y * Site::GRID + x)
                .copied()
                .unwrap_or_default()
        };
        for row in (first..first + BAND).step_by(TILE) {
            for column in (0..EDGE).step_by(TILE) {
                let start = seeds.count();
                let mut low = f32::INFINITY;
                let mut high = f32::NEG_INFINITY;
                let mut range = RANGE;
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
                        let (rgba, litter, grain) = site.place.planting(m);
                        let seed = u32::try_from(x).unwrap_or_default().wrapping_mul(0x71a47d9)
                            ^ u32::try_from(y)
                                .unwrap_or_default()
                                .wrapping_mul(0x95d3acfb);
                        let corners = sow(growth, x, y);
                        if rgba[3] < 0.087 && corners == 0 && (seed >> 28) > 4 {
                            continue;
                        }
                        let stage = if litter > 0.27 {
                            8
                        } else {
                            u32::from(unorm(grain)) >> 5
                        };
                        let seed = if (1..=7).contains(&stage) {
                            range = GRAIN_RANGE;
                            (seed & 0xff00_0000) | (stage << 20) | wheel_phase(site.place, m)
                        } else if site.place == Place::Appelbacken {
                            (seed & !(15 << 20)) | (stage << 20)
                        } else {
                            seed
                        };
                        low = low.min(a);
                        high = high.max(b);
                        seeds.beds.push(Bed {
                            origin_pitch: p.extend(pitch).into(),
                            elevation: h,
                            pigment: rgba.map(unorm),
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
                seeds.patch(start, lo, hi, if range > RANGE { OATS } else { 0 }, range);
            }
        }
        seeds
    }

    pub(super) fn upload(self, device: &Device) -> Option<Meadow> {
        if self.beds.is_empty() {
            return None;
        }
        let indices = planting_indices();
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
            patches: self.patches.into(),
            clusters,
            scratch: RefCell::new(Plants {
                ranges: scratch,
                counts: [0; 3],
            }),
        })
    }
}

pub(super) struct Meadow {
    vertices: Buffer,
    indices: Buffer,
    patches: Arc<[Part<[u32; 3]>]>,
    clusters: Arc<[Cluster]>,
    scratch: RefCell<Plants>,
}

#[derive(Default)]
struct Plants {
    ranges: Box<[[u32; 3]]>,
    counts: [usize; 3],
}

pub(super) struct Selection {
    patches: Arc<[Part<[u32; 3]>]>,
    clusters: Arc<[Cluster]>,
    scratch: Plants,
}

impl Selection {
    pub(super) fn collect(&mut self, mut frustum: Frustum) {
        // Ground cover has independent shader fades, even at full detail.
        frustum.set_full_detail(false);
        self.scratch.counts = frustum
            .collect_three(
                &self.patches,
                &self.clusters,
                &mut self.scratch.ranges,
                CLOSE / PANICLE,
            )
            .unwrap_or_else(|_| unreachable!("one range per meadow tile"));
    }
}

impl Meadow {
    pub(super) fn selection(&self) -> Selection {
        Selection {
            patches: self.patches.clone(),
            clusters: self.clusters.clone(),
            scratch: self.scratch.take(),
        }
    }

    pub(super) fn draw(&self, pass: &mut RenderPass<'_>, selected: Selection) {
        self.scratch.replace(selected.scratch);
        let scratch = self.scratch.borrow();
        let [near, middle, far] = scratch.counts;
        if near + middle + far == 0 {
            return;
        }
        pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint16);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        let (close, rest) = scratch.ranges.split_at(near);
        let (tufts, distant) = rest.split_at(middle);
        for (ranges, count) in [
            (close, FULL),
            (tufts, DETAIL),
            (distant.split_at(far).0, DISTANT),
        ] {
            for [first, last, kind] in merged(ranges) {
                if kind == REEDS {
                    pass.draw_indexed(FULL..FULL + REED_INDICES, 0, first..last);
                    continue;
                }
                let end = match kind {
                    SEAM => 12,
                    OATS => count,
                    _ => count.min(DETAIL),
                };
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
    fn individual_stalks_share_an_index_prefix_with_their_distant_silhouette() {
        let indices = planting_indices();
        assert_eq!(indices.len(), (FULL + REED_INDICES) as usize);
        let (indices, reeds) = indices.split_at(FULL as usize);
        assert!(
            reeds
                .iter()
                .all(|n| (REED_BASE..REED_BASE + 8 * BLADES + 30).contains(n))
        );
        let (short, stalks) = indices.split_at(DETAIL as usize);
        assert!(short.iter().all(|&n| n < STALK_BASE));
        assert!(
            short
                .split_at(DISTANT as usize)
                .0
                .iter()
                .all(|&n| (PEBBLE_VERTICES..PEBBLE_VERTICES + 32).contains(&n))
        );
        let (_, pebble) = short.split_at(usize::from(SHOOTS) * 6);
        for id in 0..PEBBLE_VERTICES {
            assert!(pebble.contains(&id));
        }
        assert!(pebble.iter().all(|&id| id < PEBBLE_VERTICES));
        let (stems, rest) = stalks.as_chunks::<{ STALK_INDICES as usize }>();
        assert!(rest.is_empty());
        for (i, section) in (0..SHOOTS).zip(stems) {
            let start = STALK_BASE + i * STALK_VERTICES;
            for v in start..start + STALK_VERTICES {
                assert!(section.contains(&v), "unreferenced vertex {v}");
            }
        }
    }

    #[test]
    fn flattened_stems_follow_the_same_pass_as_the_terrain() -> Result<(), &'static str> {
        assert_eq!(size_of::<Bed>(), 40);
        let farm = Place::Appelbacken;
        for centre in [vec2(-270., -240.), vec2(-279., -213.), vec2(-93., 17.)] {
            let packed = wheel_phase(farm, centre);
            let slope = |shift: u32| ((packed >> shift & 63) as f32 - 32.) / 448.;
            let gradient = vec2(slope(8), slope(14));
            for x in [-1., 0., 1.] {
                for y in [-1., 0., 1.] {
                    let offset = vec2(x, y);
                    let phase = (packed & 255) as f32 / 255. + gradient.dot(offset);
                    let pass = farm.tracks(centre + offset).ok_or("missing wheel pass")?;
                    let error = pass - phase;
                    let gap = (error - error.round()).abs() * 15.86;
                    assert!(gap < 0.075, "drift {gap} m near {centre}");
                }
            }
        }
        Ok(())
    }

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
    fn growth_at_shared_corners_matches_the_biome() -> Result<(), &'static str> {
        for place in Place::ALL {
            if place == Place::Blueprint {
                continue;
            }

            let site = Site::build(&Scene::at(place));
            let land = Patches::bake(&site).ok_or("missing terrain")?;
            let metres = |n: usize| (n as f32 - 256.) * site.pitch;
            assert_eq!(land.growth().len(), Site::GRID * Site::GRID);
            for (i, density) in land.growth().enumerate() {
                let x = metres(i % Site::GRID);
                let y = metres(i / Site::GRID);
                assert_eq!(density, unorm(place.biome(x, y)[3]), "{place:?} {x} {y}");
            }
        }
        Ok(())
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
        let (seeds, _) = plant(&site, &scene);
        assert!(seeds.beds.len() > EDGE * EDGE / 2);

        let mut next = 0;
        for patch in &seeds.patches {
            let [first, end, _] = patch.payload;
            assert_eq!(first, next);
            assert!(first < end);
            next = end;
        }
        assert_eq!(next, seeds.count());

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
    fn both_reed_fans_and_brown_seed_heads_are_anchored_to_the_bank() {
        let scene = Scene::at(Place::Appelbacken);
        let (seeds, _) = plant(&Site::default(), &scene);
        let mut counts = [0; 2];
        for bed in &seeds.beds {
            let [_, y, pitch] = bed.origin_pitch;
            if pitch >= 0. {
                continue;
            }
            let [z, _, _, h] = bed.elevation;
            let Some(slot) = counts.get_mut((bed.live >> 16) as usize) else {
                continue;
            };
            assert!(y.abs() < 85. && z >= 9.81 && h > 0.3);
            *slot += 1;
        }
        let [fans, heads] = counts;
        assert!(fans > 90 && heads > 15, "{fans} fans and {heads} heads");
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
        let (seeds, _) = plant(&Site::default(), &scene);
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
