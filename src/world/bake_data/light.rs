//! Diffuse transport over a sparse set of local surface-to-probe links.
//! Each iteration reflects only the preceding bounce. No paths or rays.
use super::{
    Quality,
    field::{Grid, Solid, pack},
};
use crate::world::Place;
use glam::Vec3;
use rayon::prelude::*;

struct Link {
    receiver: usize,
    source: usize,
    tint: Vec3,
}

// Terrain does not enter the solid list. Feed the exact reflecting columns
// into the material key as well as the solver, so sculpting or repainting
// terrain cannot silently leave the old bounced colour in the cache.
pub(super) fn columns(grid: Grid) -> Vec<[f32; 4]> {
    let width = grid.width as usize;
    let mut surface = vec![[0.; 4]; width * width];
    surface
        .par_chunks_exact_mut(width)
        .enumerate()
        .for_each(|(y, row)| {
            for (x, pixel) in row.iter_mut().enumerate() {
                let p = grid.ground(x, y);
                let floor = match grid.place {
                    Place::Blueprint => [0.012, 0.030, 0.058, 0.],
                    place @ (Place::Varvet | Place::Appelbacken | Place::Skaret | Place::Koket) => {
                        let z = place.ground(p.x, p.y);
                        if z < 0. {
                            [0.009, 0.021, 0.030, 0.]
                        } else {
                            let [r, g, b, _] = place.biome(p.x, p.y);
                            let c = Vec3::new(r, g, b);
                            (c * c * 0.157).extend(z).to_array()
                        }
                    }
                };
                *pixel = floor;
            }
        });
    surface
}

pub(super) fn bounce(
    grid: Grid,
    columns: &[[f32; 4]],
    solids: &[Solid],
    sky: &[u8],
    sun: Vec3,
    quality: Quality,
) -> Vec<u8> {
    let count = grid.probes();
    let depth = super::sun::Sun::raster(sun, grid.floor, solids, grid.volume);
    let panels = super::partitions::Partitions::new(grid.volume, solids);
    let mut light = vec![Vec3::ZERO; count];
    let width = grid.width as usize;
    let mut floor_light = Vec::with_capacity(width * width);
    for (y, row) in columns.chunks_exact(width).enumerate() {
        for (x, &[r, g, b, z]) in row.iter().enumerate() {
            let at = grid.ground(x, y) + Vec3::Z * z;
            let floor = Vec3::new(r, g, b);
            let visible = sky
                .get(grid.nearest(at))
                .map_or(1., |v| f32::from(*v) / 255.);
            let direct = if depth.visible(at) { sun.z.max(0.) } else { 0. };
            floor_light.push((at.z, floor * (0.48 + 0.32 * visible + 0.45 * direct)));
        }
    }
    // Each layer owns its receivers. Gather in the same solid order so the
    // energy cap and all subsequent bounces keep the scalar rounding.
    let size = width * width;
    let links: Vec<_> = light
        .par_chunks_exact_mut(size)
        .enumerate()
        .map(|(index, layer)| {
            let start = size * index;
            let level = u32::try_from(index).unwrap_or_default();
            let z = grid.volume.height * ((level as f32 + 0.5) / grid.layers as f32).powi(2);
            for (dst, (h, tint)) in layer.iter_mut().zip(&floor_light) {
                *dst = *tint / (1. + (z - h).abs() * 0.16);
            }
            let mut links = Vec::new();
            let mut weights = vec![0f32; size];
            for solid in solids {
                let lamp_size = solid.half.max_element().min(1.8);
                let reach = if solid.lamp {
                    3. + 2. * lamp_size
                } else {
                    (solid.radius + 3.).min(7.)
                };
                grid.stamp_layer(solid, reach, level, |i, p, step, nearest, d| {
                    if d >= reach || (!solid.lamp && d < 0.01) {
                        return;
                    }
                    if panels.blocked(p, nearest) {
                        return;
                    }
                    let Some(target) = layer.get_mut(i) else {
                        return;
                    };
                    let falloff = (1. - d / reach).powi(2);
                    if solid.lamp {
                        let flux = 0.13 + 0.23 * lamp_size;
                        *target += solid.color * (flux * falloff / (1. + 1.4 * d * d));
                        return;
                    }

                    // Project the patch onto the probe and gather returning light
                    // just outside that patch. Reuse the links for all later bounces.
                    let normal = (p - nearest) / d.max(0.01);
                    let source = grid.nearest(nearest + normal * step * 0.65);
                    let visibility = sky.get(source).map_or(1., |v| f32::from(*v) / 255.);
                    let weight = falloff * solid.radius * solid.opacity / (solid.radius + d);
                    let tint = solid.color.min(Vec3::ONE) * weight;
                    let daylight = if depth.visible(nearest) {
                        Vec3::new(0.12, 0.09, 0.065) * normal.dot(sun).max(0.)
                    } else {
                        Vec3::ZERO
                    };
                    let ambient = Vec3::new(0.024, 0.032, 0.044);
                    *target += tint * (daylight + ambient) * visibility;
                    if weight > 0.01 && source != start + i {
                        if let Some(total) = weights.get_mut(i) {
                            *total += weight;
                        }
                        links.push(Link {
                            source,
                            receiver: i,
                            tint: tint * 0.23,
                        });
                    }
                });
            }

            // Bound the total reflected fraction per receiver. Several coincident
            // flanges must not amplify incident energy on each successive bounce.
            for link in &mut links {
                if let Some(weight) = weights.get(link.receiver) {
                    link.tint /= weight.max(2.) * 0.5;
                }
            }
            links
        })
        .collect();
    let mut previous = light.clone();
    let mut next = vec![Vec3::ZERO; count];
    let bounces = if quality == Quality::Quick { 1 } else { 4 };
    for _ in 0..bounces {
        next.par_chunks_exact_mut(size)
            .zip(light.par_chunks_exact_mut(size))
            .zip(&links)
            .for_each(|((values, sums), edges)| {
                values.fill(Vec3::ZERO);
                for link in edges {
                    if let (Some(incident), Some(out)) =
                        (previous.get(link.source), values.get_mut(link.receiver))
                    {
                        *out += link.tint * *incident;
                    }
                }
                for (sum, add) in sums.iter_mut().zip(values) {
                    *sum += *add;
                }
            });
        std::mem::swap(&mut previous, &mut next);
    }

    let mut bytes = vec![0; count * 4];
    bytes
        .as_chunks_mut::<4>()
        .0
        .par_iter_mut()
        .zip(&light)
        .zip(sky)
        .with_min_len(size)
        .for_each(|((pixel, &rgb), &ambient)| *pixel = pack(rgb, f32::from(ambient) / 255.));
    bytes
}

/// Upsample the lowest probe layer onto the contact map. Keeping this stage
/// separate avoids regenerating contact gradients for sun or palette edits.
pub(super) fn compose(grid: Grid, light: &[u8], mut contact: Vec<u8>) -> Vec<u8> {
    let width = grid.width as usize;
    let floor = grid.floor as usize;
    let layer: Vec<_> = light
        .as_chunks::<4>()
        .0
        .iter()
        .take(width * width)
        .map(|rgba| {
            let [r, g, b, a] = *rgba;
            glam::Vec4::new(f32::from(r), f32::from(g), f32::from(b), f32::from(a)) / 255.
        })
        .collect();

    let axes: Vec<_> = (0..floor)
        .map(|p| {
            let v = ((p as f32 + 0.5) * width as f32 / floor as f32 - 0.5)
                .clamp(0., (width - 1) as f32);
            let at = glam::Vec2::splat(v).as_uvec2().x as usize;
            (at, (at + 1).min(width - 1), v.fract())
        })
        .collect();
    let sample = |x, y| layer.get(y * width + x).copied().unwrap_or_default();
    for (row, &(y0, y1, fy)) in contact.chunks_exact_mut(4 * floor).zip(&axes) {
        for (pixel, &(x0, x1, fx)) in row.as_chunks_mut::<4>().0.iter_mut().zip(&axes) {
            let a = sample(x0, y0).lerp(sample(x1, y0), fx);
            let b = sample(x0, y1).lerp(sample(x1, y1), fx);
            let gi = a.lerp(b, fy);
            let [r, g, b, ao] = pixel;
            let spill = Vec3::new(f32::from(*r), f32::from(*g), f32::from(*b)) / 255.;
            let value = pack(gi.truncate() + spill, gi.w * f32::from(*ao) / 255.);
            pixel.copy_from_slice(&value);
        }
    }
    contact
}
