//! The sun is resolved independently. Small objects also mask diffuse light.
//! In a kitchen one broad outdoor footprint cannot distinguish a table from
//! the floor below. Store accessibility on four planes in the same RGBA map.
use crate::world::{mesh::Surface, surfaces::unorm};
use glam::{Vec2, Vec3};

// Keep the channel order in sync with interior.wgsl. All units are metres.
const PLANES: [f32; 4] = [0., 0.75, 0.925, 0.18];
const SPAN: f32 = 10.;

pub(super) fn contacts(side: u32, parts: &[(usize, Surface)]) -> Vec<u8> {
    let pitch = SPAN / side as f32;
    let limit = Vec2::splat(side as f32);
    let at = |p: Vec2| {
        ((p / SPAN + 0.5) * limit)
            .clamp(Vec2::ZERO, limit)
            .as_uvec2()
    };
    let mut bytes = vec![255; 4 * (side * side) as usize];
    for (_, part) in parts {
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
                    let gap = if part.cylinder {
                        let radial = ((local.truncate() / half.truncate()).length() - 1.)
                            * half.x.min(half.y);
                        Vec2::new(radial, local.z - half.z).max(Vec2::ZERO).length()
                    } else {
                        (local - half).max(Vec3::ZERO).length()
                    };
                    if gap < reach
                        && let Some(slot) = p.get_mut(channel)
                    {
                        let shade = (1. - gap / reach).powi(2) * 0.78;
                        *slot = (*slot).min(unorm(1. - shade));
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
        let map = contacts(256, &batch.surfaces().enumerate().collect::<Vec<_>>());
        let points = map.as_chunks::<4>().0;
        let [floor, table, counter, shelf] =
            *points.get(128 * 256 + 128).ok_or("short contact map")?;
        assert_eq!([floor, counter, shelf], [255; 3]);
        assert!(table < 80);
        assert_eq!(points.get(128 * 256 + 149), Some(&[255; 4]));
        Ok(())
    }
}
