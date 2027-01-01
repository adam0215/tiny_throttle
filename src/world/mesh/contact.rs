//! Short-range sky occlusion below placed objects. One bilinear fetch recovers
//! both the support height and weight, without casting rays in the render pass.
//! The coarser 3D irradiance volume still handles beams and upper storeys.
use super::{Instance, Surface};
use glam::{Quat, Vec2, Vec3};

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
fn stamp(pixels: &mut [[u8; 4]], instance: Instance, receiver: Option<f32>, slope: Vec2) {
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
    let reach = (half.min_element() * 1.7 + 0.23)
        .min(HALO)
        .min(height + 0.25);
    // A slim post can fall halfway between four texels. Keep its narrow
    // core in the bilinear footprint without extending the outer halo.
    let radius = half.min_element();
    let fine = (1. - radius * 4.).clamp(0., 1.);
    let density = (height * 3.).min(1.) * (radius * 3. + 0.66).min(1.);
    let on_deck = |h: f32| receiver.is_some_and(|level| (level - h).abs() < 0.025);
    for row in lo.y as usize..=hi.y as usize {
        for col in lo.x as usize..=hi.x as usize {
            let at = (Vec2::new(col as f32, row as f32) - OFFSET) / RESOLUTION - center;
            let edge = (Vec2::new(right.dot(at), up.dot(at)).abs() - half).max(Vec2::ZERO);
            let d = edge.length() / reach;
            let f = (1. - d).max(0.);
            let w = f * f * (f + fine * (1. - f)) * density;
            let Some(pixel) = pixels.get_mut(row * SIZE + col) else {
                continue;
            };
            let weight = (w * 255.).round() as u8;
            let foot = foot + at.dot(slope);
            if !(-4. ..60.).contains(&foot) {
                continue;
            }
            let old = u16::from_be_bytes([pixel[0], pixel[1]]);
            let old_z = f32::from(old) * RANGE / (257. * f32::from(pixel[2]).max(1.)) - 4.;
            // The column below a jetty and the post above can occupy the
            // same XY. The visible deck takes priority over buried supports.
            let keep = if on_deck(old_z) == on_deck(foot) {
                old_z < foot - 0.25 || (old_z < foot + 0.25 && pixel[2] >= weight)
            } else {
                on_deck(old_z)
            };
            if weight == 0 || (pixel[2] > 0 && keep) {
                continue;
            }
            let packed = (f32::from(weight) * 257. * (foot + 4.) / RANGE).round() as u16;
            let [hi, lo] = packed.to_be_bytes();
            let [red, _, blue, _] = instance.paint.map(|v| f32::from(v) / 65535.);
            *pixel = [
                hi,
                lo,
                weight,
                ((0.5 + red - blue).clamp(0., 1.) * w * 255.) as u8,
            ];
        }
    }
}

fn footprint(s: Surface, receiver: Option<f32>, place: crate::world::Place) -> (Instance, Vec2) {
    if matches!(s.shape, super::Shape::Stone(_)) && s.size.max_element() < 2.4 {
        // The buried pole of a tilted boulder is below the receiving plane.
        // Project its embedded cross-section onto the actual flight triangle.
        let (height, normal) = place.ground_triangle(s.center.x, s.center.y);
        let n = Vec3::from(normal);
        let offset = 2. * (s.center.z - height) / s.size.z;
        if n.z > 0.54 && offset.abs() < 0.98 {
            let chord = 0.87 * (1. - offset * offset).sqrt();
            let axis = s.rotation * Vec3::X;
            let stamp = Instance::new(
                s.center.with_z(height + s.size.z * 0.5),
                s.size * Vec3::new(chord, chord, 1.),
                Quat::from_rotation_z(axis.y.atan2(axis.x)),
                s.paint,
                0,
            );
            return (stamp, -n.truncate() / n.z);
        }
    }
    if s.uses_round_proxy() && (s.size.x - s.size.y).abs() < 0.001 && s.size.x > 0.14 {
        let axis = s.rotation * Vec3::Z;
        let diameter = s.size.x;
        let foot = s.center.z - diameter * 0.5;
        let contact = if let Some(level) = receiver {
            ((foot - level).abs() < 0.06 && axis.z.abs() * s.size.z < 0.005)
                .then_some((foot, Vec2::ZERO))
        } else if axis.z.abs() < 0.6 && s.size.z > 0.18 {
            // A round bale can rise by half a metre from end to end.
            // Follow the same triangle as the course and reject cylinders
            // above the grass or tilted away from the hillside.
            let (z, normal) = place.ground_triangle(s.center.x, s.center.y);
            let n = Vec3::from(normal);
            ((foot - z).abs() < 0.08 && axis.dot(n).abs() * s.size.z < 0.11)
                .then_some((z, -n.truncate() / n.z))
        } else {
            None
        };
        if let Some((height, slope)) = contact {
            // A tyre or a reel rests on a line parallel to its axle.
            // Use the chord 25 mm above the deck for the dark core,
            // then let the ordinary penumbra soften both ends.
            let chord = 2. * (0.025 * (diameter - 0.025)).sqrt();
            let span = s.size.z * axis.truncate().length();
            let stamp = Instance::new(
                s.center.with_z(height + diameter * 0.5),
                Vec3::new(span, chord, diameter),
                Quat::from_rotation_z(axis.y.atan2(axis.x)),
                s.paint,
                0,
            );
            return (stamp, slope);
        }
    }
    (
        Instance::new(s.center, s.size, s.rotation, s.paint, 0),
        Vec2::ZERO,
    )
}

pub(in crate::world) fn atlas(
    parts: &[(usize, Surface)],
    place: crate::world::Place,
    traffic: &[u8],
) -> Vec<u8> {
    let [_, _, z, width] = place.receiver();
    let receiver = (width > 0.).then_some(z);
    let mut pixels = Vec::with_capacity(SIZE * SIZE + traffic.len() / 4);
    pixels.resize(SIZE * SIZE, [0; 4]);
    for &(_, s) in parts {
        if s.is_tuft() || s.is_foliage() || matches!(s.paint[3], 2. | 16.) {
            continue;
        }
        let (instance, slope) = footprint(s, receiver, place);
        stamp(&mut pixels, instance, receiver, slope);
    }
    let mut pages = pixels.into_flattened();
    pages.extend_from_slice(traffic);
    pages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilted_shingle_shades_the_beach_at_the_water_edge() -> Result<(), &'static str> {
        use crate::world::Place;
        let (x, y) = (-87.875, -17.875);
        let z = Place::Skaret.footing(x, y);
        let rock = Surface {
            center: Vec3::new(x, y, z + 0.077),
            size: Vec3::new(0.61, 0.44, 0.313),
            rotation: Quat::from_rotation_x(0.42),
            paint: [0.48, 0.44, 0.416, 21.],
            shape: super::super::Shape::Stone(super::super::Stone::Boulder),
        };
        let page = atlas(&[(0, rock)], Place::Skaret, &[]);
        let i = (441 * SIZE + 161) * 4;
        let &[hi, lo, w, _] = page
            .get(i..)
            .and_then(|row| row.first_chunk::<4>())
            .ok_or("missing contact")?;
        assert!(w > 96);
        let foot = f32::from(u16::from_be_bytes([hi, lo])) * RANGE / (257. * f32::from(w)) - 4.;
        assert!((foot - z).abs() < 0.002);
        Ok(())
    }

    #[test]
    fn a_roll_on_the_hillside_follows_the_soil_under_both_ends() -> Result<(), &'static str> {
        use super::super::Shape;
        use crate::world::Place;

        // A windrow on the north slope of the hay field.
        let roll = Surface {
            center: Vec3::new(-76.06746, -19.590683, 37.489166),
            size: Vec3::new(1.45, 1.45, 1.31),
            rotation: Quat::from_rotation_arc(
                Vec3::Z,
                Vec3::new(-0.26624, 0.55719, 0.21834).normalize(),
            ),
            paint: [0.755, 0.595, 0.305, 27.],
            shape: Shape::Cylinder,
        };
        let map = atlas(&[(0, roll)], Place::Appelbacken, &[]);
        for (x, y, expected) in [(207, 435, 36.96), (209, 432, 36.68)] {
            let i = (y * SIZE + x) * 4;
            let &[hi, lo, w, _] = map
                .get(i..)
                .and_then(|row| row.first_chunk::<4>())
                .ok_or("missing contact")?;
            assert!(w > 150, "lost ground contact ({x}, {y}) {w}");
            let height =
                f32::from(u16::from_be_bytes([hi, lo])) * RANGE / (257. * f32::from(w)) - 4.;
            assert!(
                (height - expected).abs() < 0.082,
                "ground at ({x}, {y}) {height}"
            );
        }
        Ok(())
    }

    #[test]
    fn wheels_cast_a_narrow_contact_along_the_axle() -> Result<(), &'static str> {
        use super::super::Shape;
        use crate::world::Place;
        let wheel = Surface {
            center: Vec3::new(0.125, 0.125, 7.44),
            size: Vec3::new(0.88, 0.88, 0.31),
            rotation: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            paint: [0.062, 0.073, 0.086, 7.],
            shape: Shape::Cylinder,
        };
        let map = atlas(&[(0, wheel)], Place::Varvet, &[]);
        let sample = |x: usize, y: usize| {
            let at = (y * SIZE + x) * 4;
            map.get(at..)
                .and_then(|row| row.first_chunk::<4>())
                .ok_or("missing contact")
        };
        let &[hi, lo, w, _] = sample(513, 513)?;
        assert!(w > 211, "tyre coverage {w}");
        let z = f32::from(u16::from_be_bytes([hi, lo])) * RANGE / (257. * f32::from(w)) - 4.;
        assert!((z - 7.).abs() < 0.003, "height {z}");
        assert!(sample(514, 513)?[2] < w && sample(515, 513)?[2] < 14);
        let pipe = Surface {
            center: wheel.center + Vec3::Z,
            ..wheel
        };
        assert!(
            atlas(&[(0, pipe)], Place::Varvet, &[])
                .iter()
                .all(|&b| b == 0)
        );
        Ok(())
    }

    #[test]
    fn promenade_post_is_grounded_even_over_a_pile_between_four_texels() -> Result<(), &'static str>
    {
        let cylinder = |foot: f32, radius: f32, height: f32| {
            Instance::new(
                Vec3::new(0., 0., foot + 0.5 * height),
                Vec3::new(radius * 2., radius * 2., height),
                Quat::IDENTITY,
                [0.24, 0.188, 0.154, 17.],
                0,
            )
        };
        let pile = cylinder(-1., 0.19, 2.8);
        let post = cylinder(1.8, 0.058, 1.396);
        for pair in [[pile, post], [post, pile]] {
            let mut pixels = vec![[0; 4]; SIZE * SIZE];
            for item in pair {
                stamp(&mut pixels, item, Some(1.8), Vec2::ZERO);
            }
            for y in 512..=513 {
                for x in 512..=513 {
                    let &[hi, lo, weight, _] = pixels.get(y * SIZE + x).ok_or("short map")?;
                    let foot = f32::from(u16::from_be_bytes([hi, lo])) * RANGE
                        / (257. * f32::from(weight))
                        - 4.;
                    assert!(
                        (foot - 1.8).abs() < 0.005 && weight > 96,
                        "height {foot}, coverage {weight}"
                    );
                }
            }
        }
        Ok(())
    }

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
        stamp(&mut pixels, girder(7.5), None, Vec2::ZERO);
        stamp(&mut pixels, girder(14.5), None, Vec2::ZERO);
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
