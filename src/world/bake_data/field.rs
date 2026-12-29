//! Conservative box rasterization. A quadratic height distribution keeps the
//! finest layers around gates, rails and the launch pad. Refine in all three
//! axes near surface transitions, then resolve into a trilinear texture.
use super::{super::mesh::Surface, Quality, Stages, Volume};
use crate::world::Place;
use glam::{Quat, Vec3, Vec4};
use rayon::prelude::*;
use std::hash::Hasher;

pub(super) const FLOOR_REACH: f32 = 3.;

#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub volume: Volume,
    pub place: Place,
    pub width: u32,
    pub layers: u32,
    pub floor: u32,
}

impl Grid {
    #[cfg(test)]
    pub(super) fn new(quality: Quality) -> Self {
        Self::for_place(Place::Blueprint, quality)
    }

    pub(super) fn for_place(place: Place, quality: Quality) -> Self {
        let volume = Volume::new(place);
        let (width, layers) = match (place, quality) {
            (Place::Blueprint, Quality::Quick) => (96, 24),
            (Place::Blueprint, Quality::Quality) => (160, 36),
            (Place::Appelbacken, Quality::Quality) => (224, 44),
            (_, Quality::Quick) => (112, 24),
            (_, Quality::Quality) => (192, 40),
        };
        let floor = if quality == Quality::Quick { 512 } else { 1024 };
        Self {
            volume,
            place,
            width,
            layers,
            floor,
        }
    }

    pub(super) fn probes(self) -> usize {
        (self.width * self.width * self.layers) as usize
    }

    pub(super) fn pixels(self) -> usize {
        (self.floor * self.floor) as usize
    }

    fn coords(self, p: Vec3) -> glam::UVec3 {
        let width = self.width as f32;
        let pos = (p - self.volume.origin).max(Vec3::ZERO);
        Vec3::new(
            pos.x * width / self.volume.span,
            pos.y * width / self.volume.span,
            (pos.z / self.volume.height).sqrt() * self.layers as f32,
        )
        .as_uvec3()
        .min(glam::UVec3::new(
            self.width - 1,
            self.width - 1,
            self.layers - 1,
        ))
    }

    /// Gather a trilinear footprint on the exposed side of a receiver. The
    /// caller normalizes by the surviving weight, so a thin shell never mixes
    /// a dark interior with the sunlit probes behind the surface.
    pub(super) fn interpolate(
        self,
        p: Vec3,
        normal: Vec3,
        mut accum: impl FnMut(usize, f32),
    ) -> f32 {
        let w = self.width as f32;
        let h = self.layers as f32;
        let q = (p - self.volume.origin).max(Vec3::ZERO);
        let point = (Vec3::new(
            q.x * w / self.volume.span,
            q.y * w / self.volume.span,
            (q.z / self.volume.height).sqrt() * h,
        ) - 0.5)
            .clamp(Vec3::ZERO, Vec3::new(w, w, h) - 1.);
        let f = point.fract();
        let lower = point.as_uvec3();
        let upper = point.ceil().as_uvec3();
        let step = self.volume.span / w;
        let mut total = 0.;
        let plane = normal.dot(q) - 0.12;
        for (z, tz) in [(lower.z, 1. - f.z), (upper.z, f.z)] {
            let nz = normal.z * self.volume.height * ((z as f32 + 0.5) / h).powi(2);
            for (y, ty) in [(lower.y, 1. - f.y), (upper.y, f.y)] {
                let nyz = normal.y * (y as f32 + 0.5) * step + nz;
                for (x, tx) in [(lower.x, 1. - f.x), (upper.x, f.x)] {
                    if normal.x * (x as f32 + 0.5) * step + nyz < plane {
                        continue;
                    }
                    let weight = tx * ty * tz;
                    total += weight;
                    accum((x + self.width * (y + self.width * z)) as usize, weight);
                }
            }
        }
        if total < 0.00001 {
            accum(self.nearest(p), 1.);
            total += 1.;
        }
        total
    }

    pub(super) fn ground(self, x: usize, y: usize) -> Vec3 {
        self.volume.origin
            + Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.) * (self.volume.span / self.width as f32)
    }

    pub(super) fn nearest(self, p: Vec3) -> usize {
        let c = self.coords(p);
        (c.x + self.width * (c.y + self.width * c.z)) as usize
    }

    pub(super) fn stamp_layer(
        self,
        solid: &Solid,
        reach: f32,
        layer: u32,
        visit: impl FnMut(usize, Vec3, Vec3, Vec3, f32),
    ) {
        self.stamp_region(
            solid,
            reach,
            Region {
                x: 0,
                y: 0,
                width: self.width,
            },
            layer..=layer,
            visit,
        );
    }

    fn stamp_region(
        self,
        solid: &Solid,
        reach: f32,
        region: Region,
        layers: std::ops::RangeInclusive<u32>,
        mut visit: impl FnMut(usize, Vec3, Vec3, Vec3, f32),
    ) {
        let step = self.volume.span / self.width as f32;
        let lo = glam::UVec3::new(region.x, region.y, *layers.start());
        let hi = glam::UVec3::new(
            region.x + region.width - 1,
            region.y + region.width - 1,
            *layers.end(),
        );
        let min = self.coords(solid.lo - reach).max(lo);
        let max = self.coords(solid.hi + reach).min(hi);
        if min.cmpgt(max).any() {
            return;
        }
        for z in min.z..=max.z {
            let layer = (z as f32 + 0.5) / self.layers as f32;
            let h = self.volume.height * layer * layer;
            let stride = Vec3::new(
                step,
                step,
                2. * self.volume.height * layer / self.layers as f32,
            );
            for y in min.y..=max.y {
                let row = region.width * (y - region.y + region.width * (z - lo.z));
                let world_y = self.volume.origin.y + (y as f32 + 0.5) * step;
                for x in (min.x..=max.x).step_by(4) {
                    let offset = Vec4::new(0.5, 1.5, 2.5, 3.5) + x as f32;
                    let px = self.volume.origin.x + offset * step;
                    let lanes = (max.x - x + 1).min(4);
                    let base = (row + x - region.x) as usize;
                    super::probes::visit(solid, reach, px, world_y, h, lanes, |i, p, q, d| {
                        visit(base + i, p, stride, q, d);
                    });
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Solid {
    pub center: Vec3,
    pub rotation: Quat,
    pub half: Vec3,
    pub opacity: f32,
    pub lo: Vec3,
    pub hi: Vec3,
    pub color: Vec3,
    pub lamp: bool,
    pub radius: f32,
}

impl Solid {
    pub(super) fn new(surface: Surface) -> Option<Self> {
        let [r, g, b, tag] = surface.paint;
        let lamp = tag == 2. || tag == 16.;
        // Match circular footprint area with a square of equal area.
        let mut size = surface.size.abs();
        if surface.uses_round_proxy() {
            let ratio = std::f32::consts::FRAC_PI_4.sqrt();
            size.x *= ratio;
            size.y *= ratio;
        }
        // Painted seams and bezels must not turn into occluding walls.
        let middle = size.element_sum() - size.max_element() - size.min_element();
        let structural_web =
            size.min_element() >= 0.06 && middle >= 0.22 && size.max_element() >= 1.;
        if !lamp && size.min_element() < 0.15 && !structural_web {
            return None;
        }
        let q = surface.rotation;
        let half = ((q * Vec3::X).abs() * size.x
            + (q * Vec3::Y).abs() * size.y
            + (q * Vec3::Z).abs() * size.z)
            * 0.5;
        let radius = (size.element_sum() - size.max_element() - size.min_element()).clamp(0.2, 6.);
        Some(Self {
            center: surface.center,
            rotation: q,
            half: size * 0.5,
            opacity: match tag {
                15. => 0.24,
                29. => 0.12,
                22. => 0.39,
                27. => 0.18,
                _ => 1.,
            },
            lo: surface.center - half,
            hi: surface.center + half,
            // Decode once per source. Match linear_rgb in materials.wgsl.
            color: Vec3::from_array([r, g, b].map(|c| {
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            })),
            lamp,
            radius,
        })
    }

    pub(super) fn hash_shape(&self, key: &mut impl Hasher) {
        key.write(bytemuck::bytes_of(&self.center.to_array()));
        key.write(bytemuck::bytes_of(&self.rotation.to_array()));
        key.write(bytemuck::bytes_of(&self.half.to_array()));
        key.write_u32(self.opacity.to_bits());
    }

    pub(super) fn closest(&self, p: Vec3) -> Vec3 {
        if self.rotation.w.abs() >= 0.9999999 {
            return p.clamp(self.lo, self.hi);
        }
        let local = self.rotation.conjugate() * (p - self.center);
        self.center + self.rotation * local.clamp(-self.half, self.half)
    }

    /// Approximate projected solid angle. The direction is away from the
    /// nearest surface. Nearby walls receive more weight than distant roofs.
    fn blocking(&self, delta: Vec3, d: f32, reach: f32) -> Vec4 {
        let attenuation = (1. - d / reach).max(0.);
        let w = attenuation * attenuation * self.radius / (self.radius + d);
        (delta / d.max(0.01)).extend(1.) * (w * self.opacity)
    }
}

pub(super) fn pack(rgb: Vec3, alpha: f32) -> [u8; 4] {
    let [r, g, b, a] = (rgb.extend(alpha).clamp(Vec4::ZERO, Vec4::ONE) * 255. + 0.5)
        .as_uvec4()
        .to_array();
    [r, g, b, a].map(|v| u8::try_from(v).unwrap_or(255))
}

#[derive(Clone, Copy)]
struct Region {
    x: u32,
    y: u32,
    width: u32,
}

impl Region {
    fn count(self, grid: Grid) -> usize {
        (self.width * self.width * grid.layers) as usize
    }

    fn write(self, grid: Grid, data: &[u8], output: &mut [u8]) {
        let (colors, alpha) = data.split_at(4 * self.count(grid));
        let (out, sky) = output.split_at_mut(4 * grid.probes());
        let w = self.width as usize;
        for (z, (rows, illumination)) in colors
            .chunks_exact(4 * w * w)
            .zip(alpha.chunks_exact(w * w))
            .enumerate()
        {
            let stride = grid.width as usize;
            let base = self.x as usize + (self.y as usize + z * stride) * stride;
            for (y, (row, open)) in rows
                .chunks_exact(4 * w)
                .zip(illumination.chunks_exact(w))
                .enumerate()
            {
                let at = base + y * stride;
                if let Some(target) = out.get_mut(4 * at..4 * (at + w)) {
                    target.copy_from_slice(row);
                }
                if let Some(target) = sky.get_mut(at..at + w) {
                    target.copy_from_slice(open);
                }
            }
        }
    }
}

fn support(s: &Solid) -> f32 {
    (s.radius * 2. + 2.).min(12.)
}

// Keep the global exact-hit file, while caching disjoint columns of local
// visibility. An edit near a boundary invalidates every touched column,
// including the full support of the colour-independent occlusion kernel.
pub(super) fn visibility(grid: Grid, solids: &[Solid], stages: &Stages<'_>) -> Vec<u8> {
    let count = if grid.place == Place::Blueprint { 1 } else { 8 };
    let side = grid.width / count;
    let mut bins = vec![Vec::<&Solid>::new(); (count * count) as usize];
    for s in solids.iter().filter(|s| !s.lamp) {
        let reach = support(s);
        let lo = grid.coords(s.lo - reach);
        let hi = grid.coords(s.hi + reach);
        for y in lo.y / side..=hi.y / side {
            for x in lo.x / side..=hi.x / side {
                if let Some(bin) = bins.get_mut((y * count + x) as usize) {
                    bin.push(s);
                }
            }
        }
    }
    if count == 1 {
        return evaluate(
            grid,
            bins.first().map_or(&[], Vec::as_slice),
            Region {
                x: 0,
                y: 0,
                width: side,
            },
        );
    }
    let tiles: Vec<_> = (0..count * count)
        .into_par_iter()
        .zip(bins)
        .map(|(i, bin)| {
            let region = Region {
                x: (i % count) * side,
                y: (i / count) * side,
                width: side,
            };
            let mut key = std::hash::DefaultHasher::new();
            key.write(b"local-visibility-v1");
            key.write_u32(i);
            key.write_u32(grid.width);
            key.write_u32(grid.layers);
            key.write_u32(grid.volume.span.to_bits());
            key.write_u32(grid.volume.height.to_bits());
            for s in &bin {
                s.hash_shape(&mut key);
            }
            let source = stages
                .read(8 + i, key.finish(), region.count(grid) * 5)
                .resolve(|| evaluate(grid, &bin, region));
            (region, source)
        })
        .collect();
    let mut output = vec![0; 5 * grid.probes()];
    for (region, source) in tiles {
        region.write(grid, &source, &mut output);
    }
    skylight(grid, solids, &mut output);
    output
}

// Five low-resolution orthographic projections measure visible sky. Unlike
// the local falloff, a high roof still shelters the centre of a tall hall.
// Rasterize each direction once, then walk contiguous rows of the field.
fn skylight(grid: Grid, solids: &[Solid], data: &mut [u8]) {
    let mut open = vec![Vec4::ZERO; grid.probes()];
    let step = grid.volume.span / grid.width as f32;
    let layer = (grid.width * grid.width) as usize;
    for (dir, w) in [
        (Vec3::Z, 0.32),
        (Vec3::new(1.3, 0., 1.), 0.17),
        (Vec3::new(-1.3, 0., 1.), 0.17),
        (Vec3::new(0., 1.3, 1.), 0.17),
        (Vec3::new(0., -1.3, 1.), 0.17),
    ] {
        let dir = dir.normalize();
        let depth = super::sun::Sun::raster(dir, grid.floor, solids, grid.volume);
        let energy = dir.extend(1.) * w;
        open.par_chunks_exact_mut(layer)
            .enumerate()
            .for_each(|(z, plane)| {
                let h = grid.volume.height * ((z as f32 + 0.5) / grid.layers as f32).powi(2);
                for (y, row) in plane.chunks_exact_mut(grid.width as usize).enumerate() {
                    let p = grid.ground(0, y) + Vec3::Z * h;
                    for (x, v) in row.iter_mut().enumerate() {
                        let sample = p + Vec3::X * (x as f32 * step);
                        if depth.visible(sample) {
                            *v += energy;
                        }
                    }
                }
            });
    }
    let (bent, sky) = data.split_at_mut(grid.probes() * 4);
    for ((ambient, dir), vis) in sky.iter_mut().zip(bent.as_chunks_mut::<4>().0).zip(open) {
        let [r, g, b, a] = dir.map(|v| f32::from(v) / 255.);
        let normal = Vec3::new(r, g, b) * 2. - 1.;
        let direction = (normal + vis.truncate() * 0.87).normalize_or_zero();
        *dir = pack(0.5 + direction * 0.5, a);
        let incoming = f32::from(*ambient) / 255. * (0.14 + 0.86 * vis.w);
        *ambient = pack(Vec3::ZERO, incoming)[3];
    }
}

fn evaluate(grid: Grid, solids: &[&Solid], region: Region) -> Vec<u8> {
    let mut moments = vec![Vec4::ZERO; region.count(grid)];
    for &solid in solids {
        let reach = support(solid);
        grid.stamp_region(
            solid,
            reach,
            region,
            0..=grid.layers - 1,
            |i, p, step, patch, distance| {
                let Some(sum) = moments.get_mut(i) else {
                    return;
                };
                if distance < 0.85 * step.max_element() {
                    let offset = step * 0.25;
                    for x in [-offset.x, offset.x] {
                        for y in [-offset.y, offset.y] {
                            for z in [-offset.z, offset.z] {
                                let tap = p + Vec3::new(x, y, z);
                                let delta = tap - solid.closest(tap);
                                *sum += solid.blocking(delta, delta.length(), reach) * 0.125;
                            }
                        }
                    }
                } else {
                    *sum += solid.blocking(p - patch, distance, reach);
                }
            },
        );
    }
    let mut bytes = Vec::with_capacity(region.count(grid) * 5);
    let mut sky = Vec::with_capacity(region.count(grid));
    for block in moments {
        let bent = (Vec3::Z + block.truncate() * 0.8).normalize_or_zero();
        let ao = 1. / (1. + 0.83 * block.w);
        let visible = 1. / (1. + 1.8 * (block.w * 0.52 - block.z * 0.48).max(0.));
        bytes.extend(pack(0.5 + 0.5 * bent, ao));
        let [_, _, _, a] = pack(Vec3::ZERO, visible);
        sky.push(a);
    }
    bytes.extend(sky);
    bytes
}

/// The floor resolves sub-probe contact shading and low emissive strips,
/// including the recessed runway lamps.
pub(super) fn floor(grid: Grid, solids: &[Solid]) -> Vec<u8> {
    let width = grid.floor;
    let step = grid.volume.span / width as f32;
    let mut field = vec![Vec4::ZERO; grid.pixels()];
    let uv = |p: Vec3| {
        ((p - grid.volume.origin) / step)
            .truncate()
            .max(glam::Vec2::ZERO)
            .as_uvec2()
            .min(glam::UVec2::splat(width - 1))
    };
    for solid in solids.iter().filter(|s| s.lo.z < FLOOR_REACH) {
        let min = uv(solid.lo - FLOOR_REACH);
        let max = uv(solid.hi + FLOOR_REACH);
        for y in min.y..=max.y {
            for x in min.x..=max.x {
                let p = grid.volume.origin + Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.) * step;
                let d = p.distance(solid.closest(p));
                if d >= FLOOR_REACH {
                    continue;
                }
                let falloff = (1. - d / FLOOR_REACH).powi(2);
                let Some(pixel) = field.get_mut((y * width + x) as usize) else {
                    continue;
                };
                if solid.lamp {
                    *pixel += (solid.color * (0.25 * falloff / (1. + 5. * d * d))).extend(0.);
                } else {
                    pixel.w += 1.8 * falloff / (1. + 3. * d);
                }
            }
        }
    }
    let mut bytes = Vec::with_capacity(grid.pixels() * 4);
    for value in field {
        bytes.extend(pack(value.truncate(), 1. / (1. + value.w)));
    }
    bytes
}
