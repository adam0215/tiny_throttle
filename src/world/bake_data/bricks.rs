//! Sparse near-field correction to the broad indirect volume. Brick corners
//! are duplicated, so ordinary trilinear filtering works across cell faces.
//! The fixed-size address table occupies the first texels of the face atlas.
use super::{
    Quality,
    field::{Grid, Solid, pack},
};
use glam::{UVec3, Vec3, Vec4};

pub(super) const CELLS: usize = 48 * 48 * 12;
const ORIGIN: Vec3 = Vec3::new(-80., -96., 0.);
const CELL: f32 = 4.;
const ROW: u32 = 24;
const REACH: f32 = 1.2;

fn cell(p: Vec3) -> UVec3 {
    ((p - ORIGIN).max(Vec3::ZERO) / CELL)
        .as_uvec3()
        .min(UVec3::new(47, 47, 11))
}

fn index(x: u32, y: u32, z: u32) -> usize {
    (x + 48 * (y + 48 * z)) as usize
}

pub(super) fn visit(min: Vec3, max: Vec3, mut action: impl FnMut(usize)) {
    let lo = cell(min);
    let hi = cell(max);
    for z in lo.z..=hi.z {
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                action(index(x, y, z));
            }
        }
    }
}

pub(super) struct Layout {
    bins: Vec<Vec<usize>>,
    pub dims: [u32; 3],
    pub intervals: u32,
    pub used: usize,
}

impl Layout {
    pub(super) fn new(solids: &[Solid], quality: Quality) -> Self {
        let intervals = if quality == Quality::Quick { 4 } else { 8 };
        let mut bins = vec![Vec::new(); CELLS];
        for (i, s) in solids.iter().enumerate() {
            visit(s.lo - REACH, s.hi + REACH, |id| {
                if let Some(bin) = bins.get_mut(id) {
                    bin.push(i);
                }
            });
        }
        let count = bins.iter().filter(|v| !v.is_empty()).count();
        let layers = u32::try_from(count).unwrap_or(0).div_ceil(ROW * ROW).max(1);
        let dims = [ROW, ROW, layers].map(|n| n * (intervals + 1));
        Self {
            bins,
            dims,
            intervals,
            used: count * ((intervals + 1) as usize).pow(3),
        }
    }

    fn cells(&self) -> impl Iterator<Item = (usize, UVec3, &[usize])> {
        self.bins
            .iter()
            .enumerate()
            .filter(|(_, bin)| !bin.is_empty())
            .zip(0u32..)
            .map(|((id, bin), i)| {
                (
                    id,
                    UVec3::new(i % ROW, (i / ROW) % ROW, i / (ROW * ROW)),
                    bin.as_slice(),
                )
            })
    }

    pub(super) fn write_table(&self, atlas: &mut [u8]) {
        for (cell, slot, _) in self.cells() {
            if let Some(pixel) = atlas.as_chunks_mut::<4>().0.get_mut(cell) {
                *pixel = slot
                    .extend(self.intervals)
                    .to_array()
                    .map(|n| u8::try_from(n).unwrap_or_default());
            }
        }
    }

    pub(super) fn size(&self) -> usize {
        self.dims.into_iter().map(|n| n as usize).product::<usize>() * 4
    }

    pub(super) fn build(&self, grid: Grid, solids: &[Solid], indirect: &[u8]) -> Vec<u8> {
        let n = self.intervals;
        let edge = n + 1;
        let spacing = CELL / n as f32;
        let mut tex = vec![0; self.size()];
        let [width, height, _] = self.dims;
        let rgb = indirect.as_chunks::<4>().0;
        for (id, slot, bin) in self.cells() {
            let i = u32::try_from(id).unwrap_or_default();
            let origin = ORIGIN + UVec3::new(i % 48, (i / 48) % 48, i / (48 * 48)).as_vec3() * CELL;
            let base = slot * edge;
            let min = base.x + width * (base.y + height * base.z);
            for z in 0..edge {
                for y in 0..edge {
                    let row = (min + width * (y + height * z)) as usize;
                    let Some(dst) = tex.as_chunks_mut::<4>().0.get_mut(row..row + edge as usize)
                    else {
                        continue;
                    };
                    for (x, pixel) in (0..).zip(dst) {
                        let p = origin + UVec3::new(x, y, z).as_vec3() * spacing;
                        let mut delta = Vec4::ZERO;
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
                                delta += (s.color * (0.14 * gain)).extend(0.);
                            } else {
                                let [r, g, b, _] =
                                    rgb.get(grid.nearest(nearest)).copied().unwrap_or_default();
                                let incoming =
                                    Vec3::new(f32::from(r), f32::from(g), f32::from(b)) / 255.;
                                let visibility = gain * s.radius / (s.radius + d);
                                delta += (s.color * incoming * 0.16).extend(0.35) * visibility;
                            }
                        }
                        *pixel = pack(delta.truncate() * 2., delta.w / (1. + delta.w));
                    }
                }
            }
        }
        tex
    }
}
