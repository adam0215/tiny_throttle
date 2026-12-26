//! The sun is resolved independently. Small objects also mask diffuse light.
//! In a kitchen one broad outdoor footprint cannot distinguish a table from
//! the floor below. Store accessibility on four planes in the same RGBA map.
use crate::world::{
    mesh::{Surface, asset},
    surfaces::unorm,
};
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

// A cup's collision cylinder includes the lip, not just its foot. Trace
// the actual support edges of small fitted objects during scene preparation.
// The soft, wider lobe still comes from the same proxies as indirect light.
pub(super) type Feet = [Vec<[f32; 4]>; 4];

pub(super) fn feet(draw: &[Surface]) -> Feet {
    let mut result = Feet::default();
    for surface in draw {
        let Some((model, group)) = surface.imported() else {
            continue;
        };
        let radius = surface.size.length() * 0.5;
        if radius > 0.48 {
            continue;
        }
        let Some(part) = asset::CATALOG
            .get(usize::from(model))
            .and_then(|item| item.pack.parts.get(usize::from(group)))
        else {
            continue;
        };
        let scale = surface.size / Vec3::from_array(part.size);
        let origin = Vec3::from_array(part.center);
        for (height, edges) in PLANES.into_iter().zip(&mut result) {
            if (surface.center.z - height).abs() > radius + 0.003 {
                continue;
            }
            let points: Vec<_> = part
                .near
                .vertices
                .iter()
                .map(|v| {
                    let local = scale * (Vec3::from_array(v.point) - origin);
                    surface.center + surface.rotation * local
                })
                .collect();
            for &[a, b, c] in &part.near.triangles {
                for (i, j) in [(a, b), (b, c), (c, a)] {
                    let (Some(p), Some(q)) =
                        (points.get(usize::from(i)), points.get(usize::from(j)))
                    else {
                        continue;
                    };
                    if (p.z - height).abs().max((q.z - height).abs()) < 0.003 {
                        edges.push([p.x, p.y, q.x, q.y]);
                    }
                }
            }
        }
    }
    result
}

pub(super) fn contacts(
    side: u32,
    parts: &[(usize, Surface)],
    draw: &[Surface],
    feet: &Feet,
) -> Vec<u8> {
    let pitch = SPAN / side as f32;
    let limit = Vec2::splat(side as f32);
    let at = |p: Vec2| {
        ((p / SPAN + 0.5) * limit)
            .clamp(Vec2::ZERO, limit)
            .as_uvec2()
    };
    let mut bytes = vec![255; 4 * (side * side) as usize];
    for &(id, part) in parts {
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
            let fitted = draw.get(id).is_some_and(|s| s.imported().is_some())
                && part.size.length() < 0.96
                && (min.z - height).abs() < 0.004;
            let opacity = if fitted { 0.39 } else { 0.78 };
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
                    let gap = if part.uses_round_proxy() {
                        let radial = ((local.truncate() / half.truncate()).length() - 1.)
                            * half.x.min(half.y);
                        Vec2::new(radial, local.z - half.z).max(Vec2::ZERO).length()
                    } else {
                        (local - half).max(Vec3::ZERO).length()
                    };
                    if gap < reach
                        && let Some(slot) = p.get_mut(channel)
                    {
                        let shade = (1. - gap / reach).powi(2) * opacity;
                        *slot = (*slot).min(unorm(1. - shade));
                    }
                }
            }
        }
    }
    // Measure against the continuous edge, so a narrow handle or wire
    // cannot leave a string of disconnected spots along a shelf.
    let radius = (pitch * 1.5).max(0.015);
    for (channel, edges) in feet.iter().enumerate() {
        for &[x, y, u, v] in edges {
            let a = Vec2::new(x, y);
            let b = Vec2::new(u, v);
            let line = b - a;
            let tangent = line / line.length_squared().max(1e-12);
            let lo = at(a.min(b) - radius);
            let hi = at(a.max(b) + radius + pitch);
            for j in lo.y..hi.y {
                for i in lo.x..hi.x {
                    let p = (Vec2::new(i as f32, j as f32) + 0.5) * pitch - 0.5 * SPAN - a;
                    let d = p - line * p.dot(tangent).clamp(0., 1.);
                    let weight = (1. - d.length_squared() / (radius * radius)).max(0.);
                    if let Some(slot) = bytes.get_mut((j * side + i) as usize * 4 + channel) {
                        *slot = (*slot).min(unorm(1. - 0.951 * weight * weight));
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
    fn cup_foot_casts_a_sharper_contact_than_the_bowl() -> Result<(), &'static str> {
        use crate::world::{blueprint::Scene, mesh::asset};
        let mut scene = Scene::default();
        asset::on_base(
            &mut scene,
            asset::KOPP_ID,
            Vec3::new(3.364, 2.765, 0.925),
            Vec3::ONE,
            glam::Quat::from_rotation_z(-0.37),
        );
        let parts = scene.batch.surfaces().collect::<Vec<_>>();
        let light = contacts(1024, &asset::receivers(&parts), &parts, &feet(&parts));
        let row = light.as_chunks::<4>().0;
        // The base is 48 mm wide. At 33 mm off axis we are under its
        // overhanging bowl but already one texel beyond the actual foot.
        let sample = |x: usize| row.get(795 * 1024 + x).copied().ok_or("short contact row");
        let [floor, table, rim, shelf] = sample(858)?;
        let core = sample(857)?[2];
        let outer = sample(865)?[2];
        assert_eq!([floor, table, shelf], [255; 3]);
        assert!(
            core < 52 && rim > 110 && outer > 220,
            "{core} {rim} {outer}"
        );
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
        let map = contacts(
            256,
            &batch.surfaces().enumerate().collect::<Vec<_>>(),
            &[],
            &Feet::default(),
        );
        let points = map.as_chunks::<4>().0;
        let [floor, table, counter, shelf] =
            *points.get(128 * 256 + 128).ok_or("short contact map")?;
        assert_eq!([floor, counter, shelf], [255; 3]);
        assert!(table < 80);
        assert_eq!(points.get(128 * 256 + 149), Some(&[255; 4]));
        Ok(())
    }
}
