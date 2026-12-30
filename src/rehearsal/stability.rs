//! Reproject a fixed eye through one-frame attitude changes. Freezing time,
//! exposure and position isolates sampling instability from parallax and wind.
pub(super) mod airflow;
pub(crate) mod sequence;
use super::{Error, FORMAT, HEIGHT, Renderer, WIDTH, gpu_ready, locations, target};
use crate::world::{Place, Shot, View};
use glam::{Mat4, UVec2, Vec2, Vec3, Vec4, Vec4Swizzles};
use std::time::Instant;

const SIZE: UVec2 = UVec2::new(WIDTH, HEIGHT);

fn select(place: Place, requested: Option<&str>) -> Result<Shot, Error> {
    let name = requested.unwrap_or(match place {
        Place::Skaret => "tide",
        Place::Koket => "kitchen",
        Place::Appelbacken => "orchard",
        Place::Blueprint => "launch",
        Place::Varvet => "quay",
    });
    locations::shot(place, name)
}

pub(crate) fn run() -> Result<(), Error> {
    let settings = locations::environment()?;
    let place = settings.place;
    let shot = select(place, std::env::args().nth(2).as_deref())?;
    let start = Instant::now();
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let [width, height] = super::still_size([960, 540]);
    let size = UVec2::new(width, height);
    let (r, world) = Renderer::offscreen(&adapter, FORMAT, size.to_array(), settings)?;
    let target = tiny_throttle::readback::target(&r.device, FORMAT, size.to_array());
    let output = target.create_view(&Default::default());
    gpu_ready(&instance, &r.queue, start);

    let mut view = locations::still(&world, shot);
    let vp = view.vp;
    let mut render = |warp: Mat4| {
        view.vp = warp * vp;
        let mut encoder = r.device.create_command_encoder(&Default::default());
        world.draw(&r.queue, &mut encoder, &output, &view);
        r.queue.submit([encoder.finish()]);
        tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &target)
    };

    let stem = format!("target/{}-{}-stability", place.slug(), shot.0);
    let rgba = render(Mat4::IDENTITY)?;
    frottle_workers::write_capture(&format!("{stem}.png"), width, height, &rgba)?;
    let reference = luminance(&rgba);
    drop(rgba);
    let mut peaks = vec![[0, 0, 0, 255]; reference.len()];

    for (name, warp) in motions(shot.3, size) {
        let image = luminance(&render(warp)?);
        let sample = compare(size, &reference, &image, warp, &mut peaks);
        if sample.count == 0 {
            return Err("No pixels in the overlapping fields of view".into());
        }
        sample.report(place.slug(), shot.0, name);
    }

    frottle_workers::write_capture(
        &format!("{stem}-residual.png"),
        width,
        height,
        peaks.as_flattened(),
    )?;
    eprintln!("Wrote {stem}.png and {stem}-residual.png");
    Ok(())
}

fn motions(fov: f32, size: UVec2) -> [(&'static str, Mat4); 6] {
    // At 70 Hz these turns correspond to 560 and 770 degrees per second.
    let [width, height] = size.as_vec2().to_array();
    let p = View::projection(fov, width / height);
    let turn = |yaw: f32, roll: f32| {
        let rotation =
            Mat4::from_rotation_z(roll.to_radians()) * Mat4::from_rotation_y(yaw.to_radians());
        p * rotation * p.inverse()
    };
    let shift =
        |x: f32, y: f32| Mat4::from_translation(Vec3::new(2. * x / width, -2. * y / height, 0.));
    [
        ("repeat", Mat4::IDENTITY),
        ("subpixel-a", shift(0.375, -0.25)),
        ("subpixel-b", shift(-0.25, 0.375)),
        ("yaw", turn(8., 0.)),
        ("roll", turn(0., 11.)),
        ("bank", turn(-8., -11.)),
    ]
}

// Work in displayed 8-bit luma so thresholds remain interpretable as code values.
fn luminance(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .map(|&[r, g, b, _]| {
            let y = 54 * u16::from(r) + 183 * u16::from(g) + 19 * u16::from(b) + 128;
            y.to_be_bytes()[0]
        })
        .collect()
}

// The same optical centre allows a single homography at every depth, including
// the sky. Pixel centres lie half a pixel inside the viewport on each edge.
fn pixel_map(size: UVec2, warp: Mat4) -> Mat4 {
    // Keep the repeat frame exact, especially at the first pixel where a
    // negative rounding error would move the entire border out of bounds.
    if warp == Mat4::IDENTITY {
        return Mat4::IDENTITY;
    }
    let half = size.as_vec2() * 0.5;
    let pixels = Mat4::from_translation((half - Vec2::splat(0.5)).extend(0.))
        * Mat4::from_scale(Vec3::new(half.x, -half.y, 1.));
    pixels * warp * pixels.inverse()
}

struct Sample {
    count: u64,
    sum: u64,
    histogram: [u64; 256],
    flicker: u64,
}

impl Sample {
    fn percentile(&self, rank: u64) -> usize {
        let goal = (self.count * rank).div_ceil(100);
        let mut n = 0;
        self.histogram
            .iter()
            .position(|v| {
                n += v;
                n >= goal
            })
            .unwrap_or(255)
    }

    fn report(&self, place: &str, shot: &str, motion: &str) {
        let mean = self.sum as f64 / self.count as f64;
        let above = 100. * self.flicker as f64 / self.count as f64;
        println!(
            r#"{{"world":"{place}","view":"{shot}","motion":"{motion}","pixels":{},"mean":{mean:.4},"p95":{},"p99":{},"outside_8_pct":{above:.5}}}"#,
            self.count,
            self.percentile(95),
            self.percentile(99)
        );
    }
}

// Each tap is a byte and bilinear interpolation is a convex combination.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn rounded_byte(value: f32) -> u8 {
    value.round() as u8
}

fn compare(
    size: UVec2,
    reference: &[u8],
    current: &[u8],
    warp: Mat4,
    peaks: &mut [[u8; 4]],
) -> Sample {
    let mut sample = Sample {
        count: 0,
        sum: 0,
        histogram: [0; 256],
        flicker: 0,
    };
    let map = pixel_map(size, warp);
    let limit = (size - UVec2::ONE).as_vec2();
    let width = size.x as usize;
    for (y, (row, heat)) in reference
        .chunks_exact(width)
        .zip(peaks.chunks_exact_mut(width))
        .enumerate()
    {
        let origin = map * Vec4::new(0., y as f32, 0., 1.);
        for (x, (&source, peak)) in row.iter().zip(heat).enumerate() {
            let p = origin + map.x_axis * x as f32;
            let uv = p.xy() / p.w;
            if p.w <= 0. || !uv.cmpge(Vec2::ZERO).all() || !uv.cmplt(limit).all() {
                continue;
            }

            let base = uv.as_uvec2();
            let i = base.y as usize * width + base.x as usize;
            let Some(&[a, b]) = current.get(i..).and_then(|row| row.first_chunk::<2>()) else {
                continue;
            };
            let Some(&[c, d]) = current
                .get(i + width..)
                .and_then(|row| row.first_chunk::<2>())
            else {
                continue;
            };
            let t = uv - base.as_vec2();
            let rows = Vec2::new(f32::from(a), f32::from(c))
                .lerp(Vec2::new(f32::from(b), f32::from(d)), t.x);
            let predicted = rows.x + (rows.y - rows.x) * t.y;
            let error = (f32::from(source) - predicted).abs();
            let delta = rounded_byte(error);

            // A correctly antialiased edge can still have a large resampling
            // error. Count only excursions beyond all four neighbouring taps.
            let low = a.min(b).min(c.min(d));
            let high = a.max(b).max(c.max(d));
            let excess = source.abs_diff(source.clamp(low, high));
            sample.count += 1;
            sample.sum += u64::from(delta);
            if let Some(bin) = sample.histogram.get_mut(usize::from(delta)) {
                *bin += 1;
            }
            sample.flicker += u64::from(excess > 8);
            peak[0] = peak[0].max(excess.saturating_mul(8));
            peak[1] = peak[1].max(delta.saturating_mul(4));
        }
    }
    sample
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma_measures_display_primaries_independently_of_alpha() {
        let rgba = [
            [255, 0, 0, 0],
            [0, 255, 0, 9],
            [0, 0, 255, 5],
            [255, 255, 255, 190],
        ];
        assert_eq!(luminance(rgba.as_flattened()), [54, 182, 19, 255]);
    }

    #[test]
    fn preview_shifts_are_measured_in_output_pixels() {
        for size in [SIZE, UVec2::new(960, 540)] {
            let (_, shift) = motions(1.2, size)[1];
            let offset = shift.w_axis.truncate().truncate() * size.as_vec2() * Vec2::new(0.5, -0.5);
            assert!(offset.abs_diff_eq(Vec2::new(0.375, -0.25), 1e-6));
        }
    }

    #[test]
    fn scenes_have_reproducible_defaults_and_keep_tide_at_fifteen_centimetres() -> Result<(), Error>
    {
        for place in Place::ALL {
            let shot = select(place, None)?;
            assert_eq!(select(place, Some(shot.0))?, shot);
            assert!(select(place, Some("../outside")).is_err());
            if place == Place::Skaret {
                assert_eq!(shot.1[2], 0.15);
            }
        }
        Ok(())
    }

    #[test]
    fn compensates_fractional_shift_and_inverted_vertical_axis() {
        let size = UVec2::new(8, 4);
        let reference: Vec<u8> = (0..32).map(|p| p % 8 * 8 + p / 8 * 16).collect();
        // +0.375 px right and -0.25 px down on this ramp reduces the sample by one.
        let current: Vec<u8> = reference.iter().map(|pixel| pixel + 1).collect();
        let warp = Mat4::from_translation(Vec3::new(0.75 / 8., 0.5 / 4., 0.));
        let sample = compare(size, &reference, &current, warp, &mut [[0; 4]; 32]);
        assert_eq!(sample.count, 21);
        assert_eq!(sample.sum, 0);
    }

    #[test]
    fn compensates_a_quarter_roll_without_depth() {
        let size = UVec2::splat(8);
        let reference: Vec<u8> = (0..64).map(|p| p % 8 * 8 + p / 8 * 16).collect();
        let current: Vec<u8> = (0..64).map(|p| (7 - p / 8) * 8 + p % 8 * 16).collect();
        let warp = Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let sample = compare(size, &reference, &current, warp, &mut [[0; 4]; 64]);
        assert!(sample.count >= 36);
        assert_eq!(sample.sum, 0);
    }

    #[test]
    fn separates_flicker_from_local_edge_contrast_and_reports_upper_percentiles() {
        let size = UVec2::splat(11);
        let mut reference = [10; 121];
        reference[0] = 18;
        reference[1] = 19;
        reference[2] = 55;
        let mut peaks = [[0; 4]; 121];
        let flat = compare(size, &reference, &[10; 121], Mat4::IDENTITY, &mut peaks);
        assert_eq!(flat.count, 100);
        assert_eq!(flat.flicker, 2);
        assert_eq!(flat.percentile(95), 0);
        assert_eq!(flat.percentile(99), 9);
        assert_eq!(peaks[2], [255, 180, 0, 0]);

        let mut edge = [10; 121];
        edge[12] = 55;
        edge[13] = 55;
        let edge = compare(size, &reference, &edge, Mat4::IDENTITY, &mut peaks);
        assert_eq!(edge.flicker, 0);
        assert!(edge.sum > 0);
    }
}
