//! Short-range sky occlusion below placed objects. One bilinear fetch recovers
//! both the support height and weight, without casting rays in the render pass.
//! The coarser 3D irradiance volume still handles beams and upper storeys.
use super::{Instance, Surface};
use glam::Vec2;

pub(in crate::world) const SIZE: usize = 1026;
const RESOLUTION: f32 = 4.;
const OFFSET: f32 = SIZE as f32 * 0.5 - 0.5;
const RANGE: f32 = 64.;
const HALO: f32 = 1.15;

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The field extents and premultiplied samples are clamped before conversion"
)]
fn stamp(pixels: &mut [[u8; 4]], instance: Instance) {
    let [[xx, xy, _, x], [yx, yy, _, y], [zx, zy, zz, z]] = instance.rows;
    let u = Vec2::new(xx, yx);
    let v = Vec2::new(xy, yy);
    let half = 0.5 * Vec2::new(u.length(), v.length());
    let height = zz.abs();
    let foot = z - height * 0.5;
    // Sloping spans and overhead runs do not contact the receiver across
    // their whole footprint. Avoid stamping them onto the deck below.
    if zx.abs() + zy.abs() > 0.11
        || height < 0.065
        || half.min_element() < 0.035
        || half.x * half.y > 105.
        || !(-3.9..60.).contains(&foot)
    {
        return;
    }
    let center = Vec2::new(x, y);
    let span = 0.5 * (u.abs() + v.abs()) + HALO;
    let lo = ((center - span) * RESOLUTION + OFFSET).max(Vec2::ZERO);
    let hi = ((center + span) * RESOLUTION + OFFSET).min(Vec2::splat(SIZE as f32 - 1.));
    if lo.x > hi.x || lo.y > hi.y {
        return;
    }
    let right = u.normalize();
    let up = v.normalize();
    let reach = (half.min_element() * 1.7 + 0.21)
        .min(HALO)
        .min(height + 0.25);
    let density = (height * 3.).min(1.) * (half.min_element() * 5. + 0.4).min(1.);
    let [red, _, blue, _] = instance.paint.map(|v| f32::from(v) / 65535.);
    let warmth = (0.5 + red - blue).clamp(0., 1.);
    for row in lo.y as usize..=hi.y as usize {
        for col in lo.x as usize..=hi.x as usize {
            let at = (Vec2::new(col as f32, row as f32) - OFFSET) / RESOLUTION - center;
            let edge = (Vec2::new(right.dot(at), up.dot(at)).abs() - half).max(Vec2::ZERO);
            let d = edge.length() / reach;
            let w = (1. - d).max(0.).powi(3) * density;
            let Some(pixel) = pixels.get_mut(row * SIZE + col) else {
                continue;
            };
            let weight = (w * 255.).round() as u8;
            let old = u16::from_be_bytes([pixel[0], pixel[1]]);
            let old_z = f32::from(old) * RANGE / (257. * f32::from(pixel[2]).max(1.)) - 4.;
            if weight == 0
                || (pixel[2] > 0
                    && (old_z < foot - 0.25 || (old_z < foot + 0.25 && pixel[2] >= weight)))
            {
                continue;
            }
            let packed = (f32::from(weight) * 257. * (foot + 4.) / RANGE).round() as u16;
            let [hi, lo] = packed.to_be_bytes();
            *pixel = [hi, lo, weight, (warmth * w * 255.) as u8];
        }
    }
}

pub(in crate::world) fn atlas(parts: &[(usize, Surface)], traffic: &[u8]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(SIZE * SIZE + traffic.len() / 4);
    pixels.resize(SIZE * SIZE, [0; 4]);
    for &(_, s) in parts {
        if s.is_tuft() || s.is_foliage() || matches!(s.paint[3], 2. | 16.) {
            continue;
        }
        stamp(
            &mut pixels,
            Instance::new(s.center, s.size, s.rotation, s.paint, 0),
        );
    }
    let mut pages = pixels.into_flattened();
    pages.extend_from_slice(traffic);
    pages
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, Vec3};

    #[test]
    fn occlusion_belongs_to_the_foot_and_survives_an_overhead_girder() {
        let mut pixels = vec![[0; 4]; SIZE * SIZE];
        let girder = |z| {
            Instance::new(
                Vec3::new(0., 0., z),
                Vec3::new(3., 1., 1.),
                Quat::from_rotation_z(1.1),
                [0.7, 0.2, 0.1, 19.],
                0,
            )
        };
        stamp(&mut pixels, girder(7.5));
        stamp(&mut pixels, girder(14.5));
        let middle = pixels
            .get((SIZE + 1) * (SIZE / 2))
            .copied()
            .unwrap_or_default();
        let [a, b, weight, warm] = middle;
        let z = f32::from(u16::from_be_bytes([a, b])) * RANGE / 65535. - 4.;
        assert!((z - 7.).abs() < 0.002 && weight == 255 && warm > 128);
        assert!(pixels.iter().filter(|p| p[2] != 0).count() < 300);
    }
}
