//! Sparse near-field correction to the broad indirect volume. The fixed-size
//! address table occupies the first texels of the face atlas.
use super::{
    Quality, Volume,
    field::{Grid, Solid, pack},
};
use glam::{UVec3, Vec3, Vec4};

#[cfg(test)]
pub(super) const CELLS: usize = 48 * 48 * 12;
const CELL: f32 = 4.;

const REACH: f32 = 1.2;

impl Volume {
    fn cell(self, p: Vec3) -> UVec3 {
        ((p - self.origin).max(Vec3::ZERO) / CELL)
            .as_uvec3()
            .min(self.cells() - UVec3::ONE)
    }

    pub(super) fn origin_of(self, id: usize) -> Vec3 {
        let i = u32::try_from(id).unwrap_or_default();
        let cells = self.cells();
        self.origin
            + UVec3::new(
                i % cells.x,
                (i / cells.x) % cells.y,
                i / (cells.x * cells.y),
            )
            .as_vec3()
                * CELL
    }

    pub(super) fn count(self) -> usize {
        self.cells().element_product() as usize
    }

    pub(super) fn index_at(self, p: Vec3) -> usize {
        let c = self.cell(p);
        let d = self.cells();
        (c.x + d.x * (c.y + d.y * c.z)) as usize
    }

    pub(super) fn visit(self, min: Vec3, max: Vec3, mut action: impl FnMut(usize)) {
        if max.cmplt(self.origin).any() || min.cmpgt(self.origin + self.extent()).any() {
            return;
        }
        let lo = self.cell(min);
        let hi = self.cell(max);
        let dims = self.cells();
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                let row = dims.x * (y + dims.y * z);
                for x in lo.x..=hi.x {
                    action((row + x) as usize);
                }
            }
        }
    }
}

// One flat index per possible cell, one vector only for occupied cells.
// An 800 m field can contain close to a million empty addresses.
pub(super) struct Bins {
    map: Vec<u32>,
    rows: Vec<(usize, Vec<usize>)>,
}

impl Bins {
    pub(super) fn new(volume: Volume) -> Self {
        Self {
            map: vec![0; volume.count()],
            rows: Vec::new(),
        }
    }

    fn reserve(&mut self, cell: usize) -> Option<&mut Vec<usize>> {
        let address = self.map.get_mut(cell)?;
        if *address == 0 {
            self.rows.push((cell, Vec::new()));
            *address = u32::try_from(self.rows.len()).unwrap_or_default();
        }
        Some(&mut self.rows.get_mut((*address as usize).checked_sub(1)?)?.1)
    }
    pub(super) fn add(&mut self, cell: usize, item: usize) {
        if let Some(bin) = self.reserve(cell) {
            bin.push(item);
        }
    }

    pub(super) fn occupied(&self) -> impl Iterator<Item = (usize, &[usize])> {
        self.rows.iter().map(|(id, bin)| (*id, bin.as_slice()))
    }

    pub(super) fn at(&self, id: usize) -> Option<&[usize]> {
        let index = (*self.map.get(id)? as usize).checked_sub(1)?;
        Some(&self.rows.get(index)?.1)
    }
}

struct Slot {
    origin: Vec3,
    cell: usize,
    position: UVec3,
    skip: UVec3,
    cut_below: bool,
    intervals: u32,
    nearby: Vec<usize>,
}

/// A tile joins up to 2 × 2 × 3 consecutive cells of one resolution.
/// Within a tile, neighbouring bricks share their boundary samples. Across
/// tiles each brick still has its own complete trilinear footprint.
#[derive(Clone, Copy)]
struct Tile {
    first: usize,
    span: UVec3,
    intervals: u32,
}

impl Tile {
    fn members(self, dims: UVec3) -> impl Iterator<Item = (usize, UVec3)> {
        (0..self.span.z).flat_map(move |z| {
            (0..self.span.y).flat_map(move |y| {
                (0..self.span.x).map(move |x| {
                    let i = x + dims.x * (y + dims.y * z);
                    (self.first + i as usize, UVec3::new(x, y, z))
                })
            })
        })
    }

    fn extent(self) -> UVec3 {
        self.span * self.intervals + 1
    }
}

fn arrange(slots: &mut [Slot], map: &[u32], dims: UVec3, intervals: u32) -> [u32; 3] {
    let index = |cell| (*map.get(cell)? as usize).checked_sub(1);
    let mut tiles = Vec::new();
    for first in 0..map.len() {
        let Some(slot) = index(first).and_then(|i| slots.get(i)) else {
            continue;
        };
        if slot.position != UVec3::MAX {
            continue;
        }
        let mut tile = Tile {
            first,
            span: UVec3::ONE,
            intervals: slot.intervals,
        };
        let i = u32::try_from(first).unwrap_or_else(|_| unreachable!());
        let start = UVec3::new(i % dims.x, i / dims.x % dims.y, i / (dims.x * dims.y));
        for axis in [UVec3::X, UVec3::Y, UVec3::Z, UVec3::Z] {
            let next = Tile {
                span: tile.span + axis,
                ..tile
            };
            if (start + next.span).cmple(dims).all()
                && next.members(dims).all(|(id, offset)| {
                    index(id).and_then(|j| slots.get(j)).is_some_and(|s| {
                        s.position == UVec3::MAX
                            && s.intervals == tile.intervals
                            && (offset.z == 0 || !s.cut_below)
                    })
                })
            {
                tile = next;
            }
        }
        for (id, offset) in tile.members(dims) {
            let s = index(id)
                .and_then(|j| slots.get_mut(j))
                .unwrap_or_else(|| unreachable!());
            s.position = offset * tile.intervals;
            s.skip = offset.min(UVec3::ONE);
        }
        tiles.push(tile);
    }

    // One row fits either single or double fine bricks without a gap.
    let side = (intervals + 1) * (2 * intervals + 1) * if intervals == 8 { 1 } else { 3 };
    tiles.sort_by_cached_key(|tile| {
        let UVec3 { x, y, z } = tile.extent();
        std::cmp::Reverse((z, y, x))
    });
    let mut corner = UVec3::ZERO;
    let mut row = 0;
    let mut layer = 0;
    for tile in tiles {
        let extent = tile.extent();
        if corner.x + extent.x > side {
            corner.x = 0;
            corner.y += row;
            row = 0;
        }
        if corner.y + extent.y > side {
            corner = UVec3::new(0, 0, corner.z + layer);
            row = 0;
            layer = 0;
        }
        for (id, _) in tile.members(dims) {
            let s = index(id)
                .and_then(|j| slots.get_mut(j))
                .unwrap_or_else(|| unreachable!());
            s.position += corner;
        }
        corner.x += extent.x;
        row = row.max(extent.y);
        layer = layer.max(extent.z);
    }
    [side, side, (corner.z + layer).max(1)]
}

pub(super) struct Layout {
    slots: Vec<Slot>,
    pub dims: [u32; 3],
    pub intervals: u32,
    pub used: usize,
}

impl Layout {
    pub(super) fn new(solids: &[Solid], quality: Quality, grid: Grid) -> Self {
        let intervals = if quality == Quality::Quick { 4 } else { 8 };
        let mut bins = Bins::new(grid.volume);
        let mut cuts = vec![false; grid.volume.cells().z as usize];
        for (i, s) in solids.iter().enumerate() {
            if s.hi.z < 0. {
                continue;
            }
            let mut min = s.lo - REACH;
            // Do not turn the entire interior of a quay or distant island
            // into high-frequency probes. The top still receives refinement.
            if s.half.max_element() > 15. && s.half.min_element() > 2. && s.rotation.w == 1. {
                if s.center.z <= 0. {
                    continue;
                }
                min.z = s.hi.z - REACH;
                // The artificial cutoff through a solid can break continuity.
                if let Some(cut) = cuts.get_mut(grid.volume.cell(min).z as usize) {
                    *cut = true;
                }
            }
            grid.volume.visit(min, s.hi + REACH, |id| {
                let p = grid.volume.origin_of(id) + CELL * 0.5;
                if p.distance_squared(s.closest(p)) <= (REACH + CELL * 0.867).powi(2) {
                    bins.add(id, i);
                }
            });
        }
        let training = grid.place == crate::world::Place::Blueprint;
        let starts = grid.place.starts().map(Vec3::from_array);
        if !training {
            for at in starts {
                grid.volume.visit(at - 3., at + 3., |id| {
                    let _ = bins.reserve(id);
                });
            }
        }
        let mut slots = Vec::with_capacity(bins.rows.len());
        let mut used = 0;
        for (cell, nearby) in bins.rows {
            let origin = grid.volume.origin_of(cell);
            let near_launch = starts
                .iter()
                .any(|at| (origin + 2. - *at).abs().max_element() <= 9.);
            let fine = training
                || near_launch
                || nearby.iter().filter_map(|&i| solids.get(i)).any(|s| {
                    s.lamp
                        || (s.opacity > 0.72
                            && s.half.max_element() < 9.
                            && s.half.min_element() < 1.25)
                });
            let n = if fine { intervals } else { intervals / 2 };
            slots.push(Slot {
                cell,
                origin,
                nearby,
                intervals: n,
                position: UVec3::MAX,
                skip: UVec3::ZERO,
                cut_below: cuts
                    .get(grid.volume.cell(origin).z as usize)
                    .copied()
                    .unwrap_or_default(),
            });
            used += ((n + 1) as usize).pow(3);
        }
        let dims = arrange(&mut slots, &bins.map, grid.volume.cells(), intervals);
        slots.sort_unstable_by_key(|s| s.cell);
        Self {
            dims,
            slots,
            intervals,
            used,
        }
    }

    pub(super) fn write_table(&self, atlas: &mut [u8]) {
        for slot in &self.slots {
            if let Some(pixel) = atlas.as_chunks_mut::<4>().0.get_mut(slot.cell) {
                let UVec3 { x, y, z } = slot.position;
                assert!(x < 256 && y < 256 && z < 2048);
                *pixel = (x | (y << 8) | (z << 16) | (slot.intervals << 28)).to_le_bytes();
            }
        }
    }

    pub(super) fn size(&self) -> usize {
        self.dims.into_iter().map(|n| n as usize).product::<usize>() * 4
    }

    pub(super) fn build(&self, grid: Grid, solids: &[Solid], indirect: &[u8]) -> Vec<u8> {
        let mut tex = vec![0; self.size()];
        let [width, height, _] = self.dims;
        let rgb = indirect.as_chunks::<4>().0;
        let panels = super::partitions::Partitions::new(grid.volume, solids);
        let terrain = matches!(
            grid.place,
            crate::world::Place::Appelbacken
                | crate::world::Place::Skaret
                | crate::world::Place::Solgapet
        );
        for slot in &self.slots {
            let origin = slot.origin;
            let n = slot.intervals;
            let edge = n + 1;
            let spacing = CELL / n as f32;
            let bin = &slot.nearby;
            let base = slot.position;
            // Tests independently recompute both sides of every shared face.
            let skip = if cfg!(test) { UVec3::ZERO } else { slot.skip };
            // Evaluate the topography once per column, not once per texel.
            let mut heights = [0_f32; 81];
            if terrain {
                for (i, z) in heights.iter_mut().take((edge * edge) as usize).enumerate() {
                    let k = u32::try_from(i).unwrap_or_default();
                    let p = origin + UVec3::new(k % edge, k / edge, 0).as_vec3() * spacing;
                    *z = grid.place.ground(p.x, p.y);
                }
            }
            let min = base.x + width * (base.y + height * base.z);
            for z in skip.z..edge {
                for y in skip.y..edge {
                    let row = (min + width * (y + height * z)) as usize;
                    let Some(dst) = tex.as_chunks_mut::<4>().0.get_mut(row..row + edge as usize)
                    else {
                        continue;
                    };
                    for (x, pixel) in (0..).zip(dst).skip(skip.x as usize) {
                        let p = origin + UVec3::new(x, y, z).as_vec3() * spacing;
                        let mut delta = Vec4::ZERO;
                        if terrain && let Some(&height) = heights.get((x + y * edge) as usize) {
                            let falloff = (1. - (p.z - height).abs() / REACH).max(0.).powi(2);
                            if height > 0. && falloff > 0. {
                                let [r, g, b, _] = grid.place.biome(p.x, p.y);
                                let tint = Vec3::new(r, g, b);
                                delta += (tint * tint * 0.038).extend(0.103) * falloff;
                            }
                        }
                        for &j in bin {
                            let Some(s) = solids.get(j) else { continue };
                            let nearest = s.closest(p);
                            let d2 = p.distance_squared(nearest);
                            if d2 >= REACH * REACH {
                                continue;
                            }
                            let d = d2.sqrt();
                            let gain = (1. - d / REACH).powi(2);
                            if s.lamp {
                                if !panels.blocked(p, nearest) {
                                    delta += (s.color * (0.14 * gain)).extend(0.);
                                }
                            } else {
                                let [r, g, b, _] =
                                    rgb.get(grid.nearest(nearest)).copied().unwrap_or_default();
                                let incoming =
                                    Vec3::new(f32::from(r), f32::from(g), f32::from(b)) / 255.;
                                let visibility = gain * s.radius * s.opacity / (s.radius + d);
                                delta += (s.color * incoming * 0.16).extend(0.35) * visibility;
                            }
                        }
                        let value = pack(delta.truncate() * 2., delta.w / (1. + delta.w));
                        #[cfg(test)]
                        if UVec3::new(x, y, z).cmplt(slot.skip).any() {
                            assert_eq!(*pixel, value, "shared brick face at {p}");
                        }
                        *pixel = value;
                    }
                }
            }
        }
        tex
    }
}
