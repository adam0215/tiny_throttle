//! Diffuse transport over a sparse set of local surface-to-probe links.
//! Each iteration reflects only the preceding bounce. No paths or rays.
use super::{
    Quality,
    field::{Grid, Solid, pack},
};
use crate::world::Place;
use glam::Vec3;

struct Link {
    receiver: usize,
    source: usize,
    tint: Vec3,
}

pub(super) fn bounce(
    grid: Grid,
    solids: &[Solid],
    sky: &[u8],
    sun: Vec3,
    quality: Quality,
) -> Vec<u8> {
    let count = grid.probes();
    let depth = super::sun::Sun::raster(sun, grid.floor, solids, grid.volume);
    let mut links = Vec::new();
    let mut weights = vec![0f32; count];
    let mut light = Vec::with_capacity(count);
    let width = grid.width as usize;
    let mut floor_light = Vec::with_capacity(width * width);
    for y in 0..width {
        for x in 0..width {
            let mut at = grid.ground(x, y);
            let floor = match grid.place {
                Place::Blueprint => Vec3::new(0.012, 0.030, 0.058),
                Place::Varvet => Vec3::new(0.009, 0.021, 0.030),
                place @ (Place::Appelbacken | Place::Skaret) => {
                    at.z = place.ground(at.x, at.y);
                    if at.z < 0. {
                        at.z = 0.;
                        Vec3::new(0.009, 0.021, 0.030)
                    } else {
                        let [r, g, b, _] = place.biome(at.x, at.y);
                        let c = Vec3::new(r, g, b);
                        c * c * 0.157
                    }
                }
            };
            let visible = sky
                .get(grid.nearest(at))
                .map_or(1., |v| f32::from(*v) / 255.);
            let direct = if depth.visible(at) { sun.z.max(0.) } else { 0. };
            floor_light.push((at.z, floor * (0.48 + 0.32 * visible + 0.45 * direct)));
        }
    }
    for layer in 0..grid.layers {
        let z = grid.volume.height * ((layer as f32 + 0.5) / grid.layers as f32).powi(2);
        light.extend(
            floor_light
                .iter()
                .map(|(h, tint)| *tint / (1. + (z - h).abs() * 0.16)),
        );
    }

    for solid in solids {
        let reach = if solid.lamp {
            3.
        } else {
            (solid.radius + 3.).min(7.)
        };
        grid.stamp(solid, reach, |i, p, step| {
            let nearest = solid.closest(p);
            let d = p.distance(nearest);
            if d >= reach || (!solid.lamp && d < 0.01) {
                return;
            }
            let Some(target) = light.get_mut(i) else {
                return;
            };
            let falloff = (1. - d / reach).powi(2);
            if solid.lamp {
                *target += solid.color * (0.13 * falloff / (1. + 2. * d * d));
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
            if weight > 0.01 && source != i {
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
    drop(weights);
    let mut previous = light.clone();
    let mut next = vec![Vec3::ZERO; count];
    let bounces = if quality == Quality::Quick { 1 } else { 3 };
    for _ in 0..bounces {
        next.fill(Vec3::ZERO);
        for link in &links {
            if let (Some(incident), Some(out)) =
                (previous.get(link.source), next.get_mut(link.receiver))
            {
                *out += link.tint * *incident;
            }
        }
        for (sum, add) in light.iter_mut().zip(&next) {
            *sum += *add;
        }
        std::mem::swap(&mut previous, &mut next);
    }

    let mut bytes = Vec::with_capacity(count * 4);
    for (rgb, &ambient) in light.into_iter().zip(sky) {
        bytes.extend(pack(rgb, f32::from(ambient) / 255.));
    }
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
