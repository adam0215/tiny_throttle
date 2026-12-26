//! The sun is resolved independently. Small objects also mask diffuse light.
//! In a kitchen one broad outdoor footprint cannot distinguish a table from
//! the floor below. Store accessibility on four planes in the same RGBA map.
use crate::world::{mesh::Surface, surfaces::unorm};
use glam::{Vec2, Vec3};

// Keep the channel order in sync with interior.wgsl. All units are metres.
const PLANES: [f32; 4] = [0., 0.75, 0.925, 0.18];
const SPAN: f32 = 10.;

// The contact map shades the receiver under a prop. The foot of the
// prop also loses most of the incident hemisphere. Encode how much of
// the lowest 24 mm lies in this swatch, including bands of a second
// material on the same upright vessel. A suspended swatch gets zero.
pub(in crate::world) fn foot_mask(s: Surface) -> u8 {
    if (s.rotation * Vec3::Z).z < 0.999 {
        return 0;
    }
    let bottom = s.center.z - 0.5 * s.size.z;
    for z in PLANES {
        let gap = bottom - z;
        if (-0.002..0.024).contains(&gap) {
            return unorm(1. - gap / 0.024);
        }
    }
    0
}

// The outer penumbra depends on the full body. Only the smaller foot
// blocks the last light beneath it. Measure the profile once per receiver
// so a model change also invalidates the contact cache.
pub(super) fn feet(draw: &[Surface], parts: &[(usize, Surface)]) -> Vec<f32> {
    parts
        .iter()
        .map(|&(i, s)| {
            let bottom = s.center.z - 0.5 * s.size.z;
            if s.cylinder
                && (s.rotation * Vec3::Z).z > 0.999
                && PLANES.iter().any(|z| (bottom - z).abs() < 0.002)
                && let Some(swatch) = draw.get(i)
            {
                return crate::world::mesh::asset::foot_radius(*swatch, s);
            }
            0.
        })
        .collect()
}

pub(super) fn contacts(side: u32, parts: &[(usize, Surface)], feet: &[f32]) -> Vec<u8> {
    let pitch = SPAN / side as f32;
    let limit = Vec2::splat(side as f32);
    let at = |p: Vec2| {
        ((p / SPAN + 0.5) * limit)
            .clamp(Vec2::ZERO, limit)
            .as_uvec2()
    };
    let mut bytes = vec![255; 4 * (side * side) as usize];
    debug_assert_eq!(parts.len(), feet.len());
    for ((_, part), &foot) in parts.iter().zip(feet) {
        let q = part.rotation;
        let half = part.size * 0.5;
        let extent = (q * Vec3::X).abs() * half.x
            + (q * Vec3::Y).abs() * half.y
            + (q * Vec3::Z).abs() * half.z;
        let reach = (0.012 + extent.truncate().min_element().min(extent.z) * 1.8).min(0.23);
        let min = part.center - extent;
        let max = part.center + extent;
        let lo = at(min.truncate() - reach);
        let hi = at(max.truncate() + reach + pitch);
        if lo.cmpge(hi).any() {
            continue;
        }
        for (channel, height) in PLANES.into_iter().enumerate() {
            if max.z < height + 0.002 || min.z >= height + reach {
                continue;
            }
            let grounded = foot > 0. && (min.z - height).abs() < 0.002;
            for y in lo.y..hi.y {
                let v = (y as f32 + 0.5) * pitch - 0.5 * SPAN;
                let start = (y * side + lo.x) as usize * 4;
                let end = (y * side + hi.x) as usize * 4;
                let Some(row) = bytes.get_mut(start..end) else {
                    continue;
                };
                for (p, x) in row.as_chunks_mut::<4>().0.iter_mut().zip(lo.x..) {
                    let u = (x as f32 + 0.5) * pitch - 0.5 * SPAN;
                    let local = (q.conjugate() * (Vec3::new(u, v, height) - part.center)).abs();
                    let mut contact = 0.;
                    let gap = if part.cylinder {
                        let radius = half.x.min(half.y);
                        let r = (local.truncate() / half.truncate()).length();
                        if grounded {
                            // Soften the contact over a little more than one texel.
                            let width = (1.4 * pitch).max(0.012);
                            let t = ((r - foot) * radius / width).clamp(0., 1.);
                            contact = 1. - t * t * (3. - 2. * t);
                        }
                        let radial = (r - 1.) * radius;
                        Vec2::new(radial, local.z - half.z).max(Vec2::ZERO).length()
                    } else {
                        (local - half).max(Vec3::ZERO).length()
                    };
                    if gap < reach
                        && let Some(slot) = p.get_mut(channel)
                    {
                        let shade = (1. - gap / reach).powi(2) * 0.78;
                        *slot = (*slot).min(unorm(1. - shade - 0.204 * contact));
                    }
                }
            }
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::mesh::Batch;

    #[test]
    fn the_cup_has_a_dark_contact_inside_its_flared_sides() -> Result<(), &'static str> {
        use crate::world::{Place, blueprint::Scene, mesh::asset};
        let scene = Scene::at(Place::Koket);
        let draw = scene.batch.surfaces().collect::<Vec<_>>();
        let supports = asset::receivers(&draw);
        let radii = feet(&draw, &supports);
        let map = contacts(1024, &supports, &radii);
        let ((_, cup), &radius) = supports
            .iter()
            .zip(&radii)
            .find(|((_, s), _)| {
                s.cylinder && s.center.distance(Vec3::new(3.364, 2.765, 0.967)) < 0.034
            })
            .ok_or("missing round cup")?;
        assert!(
            (0.023..0.025).contains(&(radius * cup.size.x * 0.5)),
            "{radius}"
        );
        // art/kitchenware.py puts a 24 mm radius foot on a cup with a
        // 39 mm collision radius. Sample the worktop towards the pilot.
        let pixels = map.as_chunks::<4>().0;
        let access = |radius: f32| {
            let at = (((cup.center.truncate() - Vec2::Y * radius) / SPAN + 0.5) * 1024.).as_uvec2();
            pixels
                .get(at.y as usize * 1024 + at.x as usize)
                .map(|px| px[2])
                .ok_or("short contact map")
        };
        let core = access(0.018)?;
        let skirt = access(0.041)?;
        assert!(core < 22 && skirt > core + 24, "{core} vs {skirt}");
        Ok(())
    }

    #[test]
    fn woodwork_shades_only_the_surface_it_touches() -> Result<(), &'static str> {
        let mut batch = Batch::default();
        let top = PLANES[1];
        batch.block(
            Vec3::new(0., 0., top - 0.02),
            Vec3::new(2.4, 1., 0.04),
            [0.7; 4],
        );
        batch.cylinder(
            Vec3::new(0., 0., top + 0.07),
            Vec3::new(0.17, 0.17, 0.14),
            glam::Quat::IDENTITY,
            [0.5; 4],
        );
        let parts = batch.surfaces().enumerate().collect::<Vec<_>>();
        let map = contacts(256, &parts, &[0., 0.]);
        let points = map.as_chunks::<4>().0;
        let [floor, table, counter, shelf] =
            *points.get(128 * 256 + 128).ok_or("short contact map")?;
        assert_eq!([floor, counter, shelf], [255; 3]);
        assert!(table < 80);
        assert_eq!(points.get(128 * 256 + 149), Some(&[255; 4]));
        Ok(())
    }
}
