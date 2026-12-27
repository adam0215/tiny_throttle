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
    let mut points = Vec::new();
    for surface in draw {
        let Some((model, group)) = surface.imported() else {
            continue;
        };
        let radius = surface.size.length() * 0.5;
        if radius > 0.48 {
            continue;
        }
        let up = surface.rotation.conjugate() * Vec3::Z;
        let half_height = up.abs().dot(surface.size) * 0.5;
        if !PLANES
            .iter()
            .any(|z| (surface.center.z - z).abs() <= half_height + 0.003)
        {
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
        // A vertex can touch at most one plane. Transform each swatch once
        // even when a chair spans the floor and two higher receivers.
        points.clear();
        points.extend(part.near.vertices.iter().map(|v| {
            let local = scale * (Vec3::from_array(v.point) - origin);
            let p = surface.center + surface.rotation * local;
            let plane = PLANES.iter().position(|z| (p.z - z).abs() < 0.003);
            (p.truncate(), plane)
        }));
        for &[a, b, c] in &part.near.triangles {
            for (i, j) in [(a, b), (b, c), (c, a)] {
                let (Some(&(p, Some(u))), Some(&(q, Some(v)))) =
                    (points.get(usize::from(i)), points.get(usize::from(j)))
                else {
                    continue;
                };
                if u == v
                    && let Some(edges) = result.get_mut(u)
                {
                    edges.push([p.x, p.y, q.x, q.y]);
                }
            }
        }
    }
    result
}

// A stool or chair blocks a broad cone of light between its legs. Estimate
// its projected solid angle with an equal-area disk over the parquet.
// Only the floor channel needs this term. The seat itself never receives it.
fn seat_shadow(bytes: &mut [u8], side: u32, pitch: f32, part: Surface) {
    let z = part.center.z - part.size.z * 0.5;
    let size = part.size.truncate();
    if !(0.3..0.8).contains(&z)
        || size.min_element() < 0.22
        || part.size.z > 0.12
        || (part.rotation * Vec3::Z).z.abs() < 0.99
    {
        return;
    }
    let disk = if part.uses_round_proxy() {
        0.25
    } else {
        std::f32::consts::FRAC_1_PI
    };
    let r2 = size.x * size.y * disk;
    let h2 = z * z;
    let reach = (h2 + r2).sqrt() * 1.65;
    let center = part.center.truncate() + 0.5 * SPAN;
    let pixel = |p: Vec2| {
        (p / pitch)
            .clamp(Vec2::ZERO, Vec2::splat(side as f32))
            .as_uvec2()
    };
    let lo = pixel(center - reach);
    let hi = pixel(center + reach + pitch);
    for y in lo.y..hi.y {
        let v = (y as f32 + 0.5) * pitch - center.y;
        for x in lo.x..hi.x {
            let u = (x as f32 + 0.5) * pitch - center.x;
            let d2 = u * u + v * v;
            let d = h2 + d2;
            let fade = (2. - 2. * d2 / (reach * reach)).clamp(0., 1.);
            let shade = fade * r2 * h2 / (d * (d + r2));
            if let Some(slot) = bytes.get_mut((y * side + x) as usize * 4) {
                *slot = (*slot).min(unorm(1. - shade));
            }
        }
    }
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
        let imported = draw.get(id).is_some_and(|s| s.imported().is_some());
        if imported {
            seat_shadow(&mut bytes, side, pitch, part);
        }
        let q = part.rotation;
        let half = part.size * 0.5;
        let extent = (q * Vec3::X).abs() * half.x
            + (q * Vec3::Y).abs() * half.y
            + (q * Vec3::Z).abs() * half.z;
        // A splayed leg blocks light further into the room than the
        // narrow foot of a mug. Its broad penumbra stops at the floor.
        let leg = imported
            && half.z > 0.14
            && half.z > 4. * half.x.max(half.y)
            && (part.center.z - extent.z).abs() < 0.012;
        let shoulder = (0.012 + extent.truncate().min_element().min(extent.z) * 1.8).min(0.23);
        let reach = if leg {
            (0.07 + 5.2 * half.x.min(half.y)).clamp(shoulder, 0.23)
        } else {
            shoulder
        };
        let min = part.center - extent;
        let max = part.center + extent;
        let lo = at(min.truncate() - reach);
        let hi = at(max.truncate() + reach + pitch);
        if lo.cmpge(hi).any() {
            continue;
        }
        for (channel, height) in PLANES.into_iter().enumerate() {
            let leg = leg && channel == 0;
            let reach = if leg { reach } else { shoulder };
            if max.z < height + 0.002 || min.z >= height + reach {
                continue;
            }
            let fitted = imported && part.size.length() < 0.96 && (min.z - height).abs() < 0.004;
            let opacity = if leg {
                0.66
            } else if fitted {
                0.39
            } else {
                0.78
            };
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
    fn stool_seat_casts_soft_shade_between_the_feet_only_on_the_floor() -> Result<(), &'static str>
    {
        use crate::world::blueprint::Scene;
        let mut scene = Scene::default();
        asset::on_base(
            &mut scene,
            asset::PALL_ID,
            Vec3::ZERO,
            Vec3::ONE,
            glam::Quat::IDENTITY,
        );
        let parts = scene.batch.surfaces().collect::<Vec<_>>();
        let light = contacts(1024, &asset::receivers(&parts), &parts, &feet(&parts));
        let points = light.as_chunks::<4>().0;
        let sample =
            |x: usize, y: usize| points.get(y * 1024 + x).copied().ok_or("short contact row");
        let [middle, table, counter, shelf] = sample(512, 512)?;
        let foot = sample(528, 528)?[0];
        let penumbra = sample(534, 528)?[0];
        let clear = sample(680, 512)?[0];
        assert_eq!([table, counter, shelf, clear], [255; 4]);
        assert!((220..248).contains(&middle), "{middle}");
        assert!(
            foot < 60 && penumbra > foot && penumbra < middle,
            "foot {foot}, penumbra {penumbra}, middle {middle}"
        );
        Ok(())
    }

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
