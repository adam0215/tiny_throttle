//! Distance fields over the seven-metre quay. Rasterise the actual proxies,
//! including the feet and wheels of imported assemblies, during the bake.
//! RG store signed clearance and broad occlusion, BA store rubber and wear.
//! The same map follows the camera through the doors, with no screen history.
use super::{super::mesh::Surface, DefaultHasher, Hasher, Stages, field::pack};
use glam::{UVec2, Vec2, Vec3, vec2};

pub(super) const WIDTH: u32 = 2048;
pub(super) const HEIGHT: u32 = 1024;
const PIXELS: usize = (WIDTH * HEIGHT) as usize;
const CORNER: Vec2 = vec2(-136., -76.);
const DENSITY: f32 = 8.;
const PLANE: f32 = 7.0625;

/// Box SDF in the part's frame. For a drum or pipe use a capped cylinder,
/// bounding an elliptical section by the smaller of its two radii.
pub(super) fn distance(s: &Surface, delta: Vec3) -> f32 {
    let v = s.rotation.conjugate() * delta;
    let r = 0.5 * s.size.abs();
    if s.uses_round_proxy() {
        let q = vec2(v.truncate().length() - r.x.min(r.y), v.z.abs() - r.z);
        q.max(Vec2::ZERO).length() + q.max_element().min(0.)
    } else {
        let q = v.abs() - r;
        q.max(Vec3::ZERO).length() + q.max_element().min(0.)
    }
}

fn visit<T>(pixels: &mut [T], step: u32, a: Vec2, b: Vec2, mut stamp: impl FnMut(&mut T, Vec2)) {
    let pitch = step as f32 / DENSITY;
    let size = UVec2::new(WIDTH, HEIGHT) / step;
    let coord = |v: Vec2| ((v - CORNER) / pitch).max(Vec2::ZERO).as_uvec2().min(size);
    let lo = coord(a);
    let hi = coord(b + pitch);
    for y in lo.y..hi.y {
        for x in lo.x..hi.x {
            let at = CORNER + (vec2(x as f32, y as f32) + 0.5) * pitch;
            if let Some(pixel) = pixels.get_mut((y * size.x + x) as usize) {
                stamp(pixel, at);
            }
        }
    }
}

fn bounds(s: &Surface) -> Vec3 {
    let r = s.rotation;
    let half = 0.5 * s.size.abs();
    (r * Vec3::X).abs() * half.x + (r * Vec3::Y).abs() * half.y + (r * Vec3::Z).abs() * half.z
}

// Average a square section of the upward visibility cone. At each doubling
// of height the footprint doubles too. A shelf between planes contributes
// to the interval containing it. Thin, inclined supports retain their tilt.
fn cover(parts: &[(usize, Surface)], step: u32) -> Vec<f32> {
    let pitch = step as f32 / DENSITY;
    let lo = PLANE + 1.75 * pitch;
    let hi = PLANE + 3.5 * pitch;
    let mut mask = vec![0.0_f32; PIXELS / (step * step) as usize];
    for (_, part) in parts {
        let half = bounds(part);
        if part.center.z + half.z < lo || part.center.z - half.z >= hi {
            continue;
        }
        let xy = part.center.truncate();
        let support = half.truncate() + pitch;
        let z = part.center.z.clamp(lo, hi);
        visit(&mut mask, step, xy - support, xy + support, |pixel, p| {
            let d = distance(part, p.extend(z) - part.center);
            *pixel = pixel.max((0.71 - d / pitch).clamp(0., 1.));
        });
    }
    // A separable tent leaves a thin beam translucent over its whole cone.
    let width = (WIDTH / step) as usize;
    let mut blurred = vec![0.; mask.len()];
    for (src, dst) in mask
        .chunks_exact(width)
        .zip(blurred.chunks_exact_mut(width))
    {
        for (&[l, c, r], out) in src.array_windows().zip(dst.iter_mut().skip(1)) {
            *out = (l + 2. * c + r) * 0.25;
        }
    }
    for (i, dst) in mask.iter_mut().enumerate().skip(width) {
        if let (Some(a), Some(b), Some(c)) = (
            blurred.get(i - width),
            blurred.get(i),
            blurred.get(i + width),
        ) {
            *dst = (a + 2. * b + c) * 0.25;
        }
    }
    mask
}

// Merge each slice into the next finer one. Adjacent solids hide much of
// the same sky, so keep the strongest occlusion rather than summing it.
fn spread(mask: &[f32], width: usize, mut set: impl FnMut(usize, f32)) {
    let height = mask.len() / width;
    for (row, data) in mask.chunks_exact(width).enumerate() {
        for (col, &center) in data.iter().enumerate() {
            for (dy, y) in [row.saturating_sub(1), (row + 1).min(height - 1)]
                .into_iter()
                .enumerate()
            {
                for (dx, x) in [col.saturating_sub(1), (col + 1).min(width - 1)]
                    .into_iter()
                    .enumerate()
                {
                    let at =
                        |x: usize, y: usize| mask.get(y * width + x).copied().unwrap_or_default();
                    let value = (9. * center + 3. * (at(x, row) + at(col, y)) + at(x, y)) / 16.;
                    set((row * 2 + dy) * width * 2 + col * 2 + dx, value);
                }
            }
        }
    }
}

fn sky_cover(parts: &[(usize, Surface)], field: &mut [[u8; 2]]) {
    let mut previous = Vec::new();
    for step in [16, 8, 4, 2] {
        let mut next = cover(parts, step);
        let width = (WIDTH / (2 * step)) as usize;
        let gain = 0.81 - 0.017 * step as f32;
        for value in &mut next {
            *value *= gain;
        }
        spread(&previous, width, |i, v| {
            if let Some(pixel) = next.get_mut(i) {
                *pixel = pixel.max(v);
            }
        });
        previous = next;
    }
    spread(&previous, (WIDTH / 2) as usize, |i, v| {
        if let Some([_, shadow]) = field.get_mut(i) {
            *shadow = (*shadow).max(pack(Vec3::ZERO, v)[3]);
        }
    });
}

fn obstruction(parts: &[(usize, Surface)]) -> Vec<u8> {
    let mut field = vec![[255, 0]; PIXELS];
    for (_, part) in parts {
        let half = 0.5 * part.size.abs();
        let bounds = bounds(part);
        let height = 2. * bounds.z;
        let width = half.x.min(half.y);
        let reach = (0.32 + 1.68 * width).min(2.4).min(0.35 + height);
        let z = part.center.z - PLANE;
        // Skip the receiver itself, paint, tie plates and clear overhead spans.
        if z + bounds.z < 0.012 || z - bounds.z >= reach || height < 0.047 {
            continue;
        }
        let center = part.center.truncate();
        let span = bounds.truncate() + reach.max(0.8);
        let opacity = (height * 3.4).min(1.) * (0.5 + width * 4.).min(1.);
        visit(&mut field, 1, center - span, center + span, |pixel, p| {
            let d = distance(part, p.extend(PLANE) - part.center);
            let weight = (1. - d / reach).clamp(0., 1.).powi(2) * opacity;
            let [gap, shade, ..] = pack(Vec3::new(d + 0.2, weight, 0.), 0.);
            pixel[0] = pixel[0].min(gap);
            pixel[1] = pixel[1].max(shade);
        });
    }
    sky_cover(parts, &mut field);
    field.into_flattened()
}

type Pixel = [u8; 4];

fn mark(pixel: &mut Pixel, rubber: f32, polish: f32) {
    let [a, b, ..] = pack(Vec3::new(rubber, polish, 0.), 0.);
    pixel[2] = pixel[2].max(a);
    pixel[3] = pixel[3].max(b);
}

// Offset both tyres along the curve normal. The lighter, much wider halo
// represents aggregate polished by years of traffic, even between the tracks.
fn turn(pixels: &mut [Pixel], a: Vec2, b: Vec2, c: Vec2, gauge: f32, load: f32) {
    for sign in [-1., 1.] {
        let point = |t: f32| {
            let left = a.lerp(b, t);
            let right = b.lerp(c, t);
            left.lerp(right, t) + (right - left).normalize_or_zero().perp() * (sign * gauge)
        };
        let mut start = point(0.);
        for i in 1..=48_u16 {
            let t = f32::from(i) / 48.;
            let end = point(t);
            let v = end - start;
            let reach = v.length_squared().max(0.0001);
            let fade = (4. * t * (1. - t) * 2.2).min(1.);
            let weight = fade * load * (0.91 + 0.09 * (19. * t + sign).cos());
            visit(
                pixels,
                1,
                start.min(end) - 1.4,
                start.max(end) + 1.4,
                |pixel, p| {
                    let w = p - start;
                    let d = (w - v * (w.dot(v) / reach).clamp(0., 1.)).length();
                    let tyre = (1.37 - 6.7 * d).clamp(0., 1.);
                    let polish = (1. - 0.74 * d).max(0.).powi(2);
                    mark(pixel, tyre * weight, polish * fade);
                },
            );
            start = end;
        }
    }
}

fn traffic(field: Vec<u8>) -> Vec<u8> {
    let mut pixels: Vec<Pixel> = field
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[d, w]| [d, w, 0, 0])
        .collect();
    // Turning from the approach, following the two running rails, then
    // cutting towards the open side bays, loading dock and cable drums.
    for (a, b, c, gauge, load) in [
        ([-112., -4.8], [-68., -4.3], [-28., -5.8], 0.92, 0.63),
        ([-101., -8.8], [-74., -9.3], [34., -8.4], 0.91, 0.48),
        ([-76., -4.1], [-70., -7.9], [-52., 5.6], 0.59, 0.83),
        ([-65., -4.3], [-55., -4.6], [-47., 11.], 0.63, 0.54),
        ([-87., 18.3], [-37., 16.8], [48., 17.9], 0.74, 0.53),
        ([-71., 23.], [-24., 21.6], [69., 22.9], 0.78, 0.46),
        ([-48., 19.], [-20., 19.8], [-20.9, 34.], 0.59, 0.87),
        ([-44., 19.3], [-22.4, 20.2], [-21.8, 28.], 0.59, 0.59),
        ([-55., 22.9], [-22.1, 22.9], [-21.8, -6.8], 0.76, 0.77),
        ([-39., 22.8], [-22.7, 22.6], [-23.2, 7.], 0.76, 0.43),
        ([-28., 35.2], [-23., 32.6], [-18.6, 33.2], 0.57, 0.66),
        ([-21., 18.], [15.7, 18.3], [13.1, -7.3], 0.72, 0.57),
        ([65., 21.8], [36.2, 19.5], [38.9, 48.], 0.81, 0.81),
        ([-101., -63.7], [-6., -61.9], [113., -65.4], 0.93, 0.5),
        ([30., -56.], [51., -65.4], [28., -73.], 0.64, 0.77),
    ] {
        turn(&mut pixels, a.into(), b.into(), c.into(), gauge, load);
    }
    pixels.into_flattened()
}

pub(super) fn bake(
    stages: &Stages<'_>,
    mut key: DefaultHasher,
    parts: &[(usize, Surface)],
) -> Vec<u8> {
    key.write(b"shipyard-sdf-v2");
    let shapes = key.finish();
    key.write(b"apron-traffic-v1");
    stages.read(4, key.finish(), 4 * PIXELS).resolve(|| {
        let field = stages
            .read(3, shapes, 2 * PIXELS)
            .resolve(|| obstruction(parts));
        traffic(field)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::mesh::Batch;
    use glam::{Quat, vec3};

    #[test]
    fn clearance_follows_an_inclined_strut_and_a_round_cap() -> Result<(), &'static str> {
        let q = Quat::from_rotation_y(0.82) * Quat::from_rotation_z(0.41);
        let mut batch = Batch::default();
        batch.oriented(Vec3::ZERO, vec3(0.2, 0.4, 3.), q, [1.; 4]);
        batch.cylinder(Vec3::ZERO, vec3(1., 1., 0.5), q, [1.; 4]);
        let mut pieces = batch.surfaces();
        let strut = pieces.next().ok_or("missing strut")?;
        let cap = pieces.next().ok_or("missing cylinder")?;
        for (piece, local, expected) in [
            (strut, Vec3::ZERO, -0.1),
            (strut, vec3(0.4, 0.6, 1.4), 0.5),
            (cap, vec3(0.3, 0.4, 0.), 0.),
            (cap, vec3(0., 0.8, 0.65), 0.5),
        ] {
            assert!((distance(&piece, q * local) - expected).abs() < 0.00001);
        }
        Ok(())
    }

    #[test]
    fn traffic_keeps_the_rubber_in_two_tracks_and_polishes_between_them() {
        // A straight run along the centres of row 24 and its neighbours.
        // A 1.5 m axle puts the wheels six texels either side of centre.
        let mut pixels = vec![[37, 91, 0, 0]; 48 * WIDTH as usize];
        let start = CORNER + vec2(2.0625, 3.0625);
        let mid = start + 4. * Vec2::X;
        turn(&mut pixels, start, mid, start + 8. * Vec2::X, 0.75, 0.8);
        let sample = |row: usize| pixels.get(row * WIDTH as usize + 48).copied();
        assert!(pixels.iter().all(|&[r, g, ..]| r == 37 && g == 91));
        for row in [18, 30] {
            assert!(sample(row).is_some_and(|[_, _, b, a]| b > 155 && a == 255));
        }
        assert!(sample(24).is_some_and(|[_, _, b, a]| b == 0 && a > 32 && a < 66));
        assert_eq!(sample(42), Some([37, 91, 0, 0]));
    }

    #[test]
    fn topcoat_and_crane_do_not_imprint_on_the_deck() {
        let mut batch = Batch::default();
        let center = vec3(0.0625, 0.0625, 7.);
        batch.block(center - 3.5 * Vec3::Z, vec3(100., 100., 7.), [1.; 4]);
        batch.block(center, vec3(8., 0.2, 0.01), [1.; 4]);
        batch.block(center + 13. * Vec3::Z, vec3(6., 6., 3.), [1.; 4]);
        let empty = obstruction(&batch.surfaces().enumerate().collect::<Vec<_>>());
        assert!(empty.as_chunks::<2>().0.iter().all(|v| *v == [255, 0]));
        batch.block(center + Vec3::Z, vec3(0.5, 0.5, 2.), [1.; 4]);
        batch.block(center + vec3(12., 0., 2.1), vec3(3., 3., 0.12), [1.; 4]);
        let pixels = obstruction(&batch.surfaces().enumerate().collect::<Vec<_>>());
        let index = (76 * WIDTH + 136) as usize * 8;
        let sample = |i| pixels.as_chunks::<2>().0.get(index + i).copied();
        assert_eq!(sample(0), Some([35, 255]));
        assert_eq!(sample(2), Some([51, 255]));
        assert!(sample(3).is_some_and(|[d, w]| d == 83 && w > 0 && w < 255));
        // The leg casts a soft shadow beyond its narrow band of clearance.
        assert!(sample(10).is_some_and(|[d, w]| d == 255 && w > 0 && w < 40));
        assert_eq!(sample(32), Some([255, 0]));
        // A raised deck darkens the ground but does not touch it.
        assert!(sample(96).is_some_and(|[d, w]| d == 255 && w > 100 && w < 205));
    }
}
