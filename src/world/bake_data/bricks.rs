//! Sparse near-field correction to the broad indirect volume. The fixed-size
//! address table occupies the first texels of the face atlas.
use super::{
    Quality, Volume,
    field::{Grid, Solid, pack},
};
use glam::{UVec3, Vec3, Vec4};
use rayon::prelude::*;

#[cfg(test)]
pub(super) const CELLS: usize = 48 * 48 * 12;
const CELL: f32 = 4.;

const REACH: f32 = 1.2;

// A sphere around a cell reaches its corners but greatly overestimates
// the overlap at a flat wall. The axis from the solid to the centre is a
// separating axis too. Project the whole cell onto it before rejecting.
fn gap_to_cell(origin: Vec3, s: &Solid) -> f32 {
    let outer = (s.lo - origin - CELL).max(origin - s.hi).max(Vec3::ZERO);
    let p = origin + CELL * 0.5;
    let axis = p - s.closest(p);
    let separation = axis.length_squared() - (CELL * 0.5) * axis.abs().element_sum();
    outer.length().max(separation / axis.length().max(0.00001))
}

// Bound the contribution of the narrow occluders that request refinement.
// One alpha step in the UNORM atlas is the smallest change worth doubling
// the sample rate for. Keep the sum so several fine branches can qualify
// together, and still evaluate all neighbours on the coarser grid.
fn needs_detail(origin: Vec3, nearby: &[usize], solids: &[Solid]) -> bool {
    let mut visibility = 0.;
    for s in nearby.iter().filter_map(|&i| solids.get(i)) {
        if s.lamp {
            return true;
        }
        if s.opacity <= 0.72 || s.half.max_element() >= 9. || s.half.min_element() >= 1.25 {
            continue;
        }
        let d = gap_to_cell(origin, s);
        let gain = (1. - d / REACH).max(0.).powi(2);
        visibility += gain * s.radius * s.opacity / (s.radius + d);
        if 0.35 * visibility >= 1. / 255. {
            return true;
        }
    }
    false
}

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

pub(super) fn intervals(quality: Quality) -> u32 {
    if quality == Quality::Quick { 4 } else { 8 }
}

impl Layout {
    pub(super) fn new(solids: &[Solid], quality: Quality, grid: Grid) -> Self {
        let intervals = intervals(quality);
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
                if gap_to_cell(grid.volume.origin_of(id), s) <= REACH + 0.0001 {
                    bins.add(id, i);
                }
            });
        }
        let training = grid.place == crate::world::Place::Blueprint;
        let starts = grid.place.starts().iter().copied().map(Vec3::from_array);
        if !training {
            for at in starts.clone() {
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
                .clone()
                .any(|at| (origin + 2. - at).abs().max_element() <= 9.);
            let fine = training || near_launch || needs_detail(origin, &nearby, solids);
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
                | crate::world::Place::Koket
        );
        // A slab usually contains a complete 2×2×3 tile. A brick on a
        // boundary visits both slabs, with disjoint output rows in each.
        let depth = 1 + 3 * self.intervals;
        let stride = (width * height * 4) as usize;
        let mut slabs = vec![Vec::new(); self.dims[2].div_ceil(depth) as usize];
        for slot in &self.slots {
            let z = slot.position.z;
            for slab in z / depth..=(z + slot.intervals) / depth {
                if let Some(jobs) = slabs.get_mut(slab as usize) {
                    jobs.push(slot);
                }
            }
        }
        tex.par_chunks_mut(stride * depth as usize)
            .zip(slabs)
            .enumerate()
            .for_each(|(i, (out, slots))| {
                let first = u32::try_from(i).unwrap_or_default() * depth;
                let pixels = out.as_chunks_mut::<4>().0;
                for slot in slots {
                    let origin = slot.origin;
                    let n = slot.intervals;
                    let edge = n + 1;
                    let spacing = CELL / n as f32;
                    let bin = &slot.nearby;
                    let base = slot.position;
                    // Tests independently recompute both sides of every shared face.
                    let skip = if cfg!(test) { UVec3::ZERO } else { slot.skip };
                    // Evaluate the topography once per column, not once per texel.
                    let mut columns = [Vec4::ZERO; 81];
                    if terrain {
                        for (i, column) in
                            columns.iter_mut().take((edge * edge) as usize).enumerate()
                        {
                            let k = u32::try_from(i).unwrap_or_default();
                            let p = origin + UVec3::new(k % edge, k / edge, 0).as_vec3() * spacing;
                            let h = grid.place.ground(p.x, p.y);
                            if h > 0. && h >= origin.z - REACH && h <= origin.z + CELL + REACH {
                                let [r, g, b, _] = grid.place.biome(p.x, p.y);
                                let tint = Vec3::new(r, g, b);
                                *column = (tint * tint * 0.038).extend(h);
                            }
                        }
                    }
                    let start = skip.z.max(first.saturating_sub(base.z));
                    let end = edge.min(first + depth - base.z);
                    for z in start..end {
                        for y in skip.y..edge {
                            let row = (base.x
                                + width * (base.y + y + height * (base.z + z - first)))
                                as usize;
                            let Some(dst) = pixels.get_mut(row..row + edge as usize) else {
                                continue;
                            };
                            for (x, pixel) in (0..).zip(dst).skip(skip.x as usize) {
                                let p = origin + UVec3::new(x, y, z).as_vec3() * spacing;
                                let mut delta = Vec4::ZERO;
                                if terrain
                                    && let Some(column) = columns.get((x + y * edge) as usize)
                                    && column.w > 0.
                                {
                                    let falloff =
                                        (1. - (p.z - column.w).abs() / REACH).max(0.).powi(2);
                                    delta += column.truncate().extend(0.103) * falloff;
                                }
                                for &j in bin {
                                    let Some(s) = solids.get(j) else { continue };
                                    // Discard distant probes before either quaternion rotation.
                                    if (s.lo - p).max(p - s.hi).max_element() > REACH + 0.001 {
                                        continue;
                                    }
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
                                        let [r, g, b, _] = rgb
                                            .get(grid.nearest(nearest))
                                            .copied()
                                            .unwrap_or_default();
                                        let incoming =
                                            Vec3::new(f32::from(r), f32::from(g), f32::from(b))
                                                / 255.;
                                        let visibility =
                                            gain * s.radius * s.opacity / (s.radius + d);
                                        delta +=
                                            (s.color * incoming * 0.16).extend(0.35) * visibility;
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
            });
        tex
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, vec3};

    #[test]
    fn thin_branches_can_jointly_resolve_a_contact() {
        let half = vec3(0.1, 0.1, 0.75);
        let branch = |y| {
            let center = vec3(5.04, y, 2.);
            Solid {
                center,
                half,
                rotation: Quat::IDENTITY,
                opacity: 1.,
                lo: center - half,
                hi: center + half,
                color: Vec3::ONE,
                lamp: false,
                radius: 0.2,
            }
        };
        let solids = [branch(1.8), branch(2.2)];
        assert!((gap_to_cell(Vec3::ZERO, &solids[0]) - 0.94).abs() < 0.0001);
        assert!(!needs_detail(Vec3::ZERO, &[0], &solids));
        assert!(needs_detail(Vec3::ZERO, &[0, 1], &solids));
    }

    #[test]
    fn projected_cell_bound_includes_every_corner_next_to_a_tilted_beam() {
        let rotation = Quat::from_rotation_y(0.95) * Quat::from_rotation_z(1.08);
        let half = vec3(0.37, 3.6, 0.17);
        let extent = (rotation * Vec3::X).abs() * half.x
            + (rotation * Vec3::Y).abs() * half.y
            + (rotation * Vec3::Z).abs() * half.z;
        let s = Solid {
            center: Vec3::ZERO,
            half,
            rotation,
            opacity: 1.,
            lo: -extent,
            hi: extent,
            color: Vec3::ONE,
            lamp: false,
            radius: 0.74,
        };
        for x in -2..=1 {
            for y in -2..=1 {
                for z in -2..=1 {
                    let origin = vec3(x as f32, y as f32, z as f32) * CELL;
                    let min = gap_to_cell(origin, &s);
                    for i in 0..=124u32 {
                        let p = origin + UVec3::new(i % 5, i / 5 % 5, i / 25).as_vec3();
                        assert!(p.distance(s.closest(p)) + 0.0001 >= min);
                    }
                }
            }
        }
    }
}
