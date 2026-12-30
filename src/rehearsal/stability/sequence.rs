//! Record the camera from the benchmark pilot, then replay identical rays
//! even when physics or input tuning changes between builds. Readback frames
//! are deliberately separate from the full-game frame budget.
use super::super::{SAMPLES, STEP, WARMUP, flight_session, fly};
use super::{
    Error, FORMAT, HEIGHT, Mat4, Place, Renderer, SIZE, Vec3, View, WIDTH, compare, gpu_ready,
    locations, luminance, motions, target,
};
use frottle_flight::Drone;
use std::fmt::Write as _;
use std::time::Instant;

const FRAMES: usize = WARMUP + SAMPLES;
const STRIDE: usize = 50;
const THUMB: usize = WIDTH as usize / 4;

fn track(place: Place, views: &[View]) -> Result<String, Error> {
    // Reserve about twelve characters per field for each 47-field pose.
    let mut out = String::with_capacity(views.len() * 576);
    writeln!(out, "flight-2 {} {WIDTH} {HEIGHT}", place.slug())?;
    for v in views {
        write!(out, "{} {} {}", v.drone.id(), u8::from(v.fpv), v.time)?;
        for value in v
            .eye
            .to_array()
            .into_iter()
            .chain(v.rpm)
            .chain(v.wind)
            .chain(v.airflow)
            .chain(v.vp.to_cols_array())
            .chain(v.body.to_cols_array())
        {
            write!(out, " {value}")?;
        }
        out.push('\n');
    }
    Ok(out)
}

// A recorded lens may be off-axis. Test the basis after removing the
// forward component, but keep the original planes for ray reconstruction.
fn valid_projection(vp: Mat4, eye: Vec3) -> bool {
    let depth = vp.row(2);
    let ray = vp.row(3).truncate();
    if depth.truncate() != Vec3::ZERO || depth.w <= 0. || (ray.length_squared() - 1.).abs() > 0.0001
    {
        return false;
    }

    let forward = ray.normalize();
    let side = vp.row(0).truncate().reject_from_normalized(forward);
    let top = vp.row(1).truncate().reject_from_normalized(forward);
    let aspect = top.length() / side.length();
    let tan_y = top.length().recip();
    aspect.is_finite()
        && aspect > 0.
        && tan_y.is_finite()
        && tan_y > 0.
        && side.normalize().cross(forward).dot(top.normalize()) > 0.99999
        && vp.inverse().is_finite()
        && (vp * Mat4::from_translation(eye)).inverse().is_finite()
}

fn rigid_body(body: Mat4) -> bool {
    let x = body.x_axis.truncate();
    let y = body.y_axis.truncate();
    let z = body.z_axis.truncate();
    body.row(3) == glam::Vec4::W
        && [x, y, z]
            .iter()
            .all(|v| (v.length_squared() - 1.).abs() <= 0.001)
        && x.dot(y).abs() <= 0.001
        && x.cross(y).distance_squared(z) <= 0.000001
        && body.inverse().is_finite()
}

fn decode(record: &str, legacy: bool) -> Result<View, Error> {
    let mut values = record.split_ascii_whitespace();
    let drone = if legacy {
        Drone::Freestyle
    } else {
        values
            .next()
            .and_then(Drone::from_id)
            .ok_or("Unknown aircraft")?
    };
    let fpv = match values.next() {
        Some("1") => true,
        Some("0") => false,
        _ => return Err("Invalid camera mode".into()),
    };
    let mut next = || -> Result<f32, Error> {
        let v = values
            .next()
            .ok_or("Incomplete camera record")?
            .parse::<f32>()?;
        v.is_finite()
            .then_some(v)
            .ok_or_else(|| "Non-finite camera value".into())
    };
    let time = next()?;
    let eye = Vec3::new(next()?, next()?, next()?);
    let rpm = [next()?, next()?, next()?, next()?];
    let (wind, airflow) = if legacy {
        ([0.; 2], [0.; 3])
    } else {
        ([next()?, next()?], [next()?, next()?, next()?])
    };
    let mut matrix = || -> Result<Mat4, Error> {
        let mut cols = [0.; 16];
        for v in &mut cols {
            *v = next()?;
        }
        Ok(Mat4::from_cols_array(&cols))
    };
    let vp = matrix()?;
    let body = matrix()?;
    if values.next().is_some() || !valid_projection(vp, eye) {
        return Err("Invalid camera transform".into());
    }
    if !rigid_body(body) {
        return Err("Invalid body transform".into());
    }
    Ok(View {
        fpv,
        showcase: false,
        time,
        eye,
        rpm,
        drone,
        wind,
        airflow,
        phase: None,
        splash: None,
        vp,
        body,
    })
}

fn replay(place: Place, text: &str) -> Result<Vec<View>, Error> {
    let legacy = text.starts_with("flight-1 ");
    let version = if legacy { 1 } else { 2 };
    let records = text
        .strip_prefix(&format!(
            "flight-{version} {} {WIDTH} {HEIGHT}\n",
            place.slug()
        ))
        .ok_or("Recording format, world or resolution differs")?;
    let views = records
        .lines()
        .take(FRAMES + 1)
        .map(|line| decode(line, legacy))
        .collect::<Result<Vec<_>, _>>()?;
    if views.len() != FRAMES
        || views
            .windows(2)
            .any(|p| matches!(p, [a,b] if a.time > b.time))
    {
        return Err("Expected one continuous benchmark lap".into());
    }
    Ok(views)
}

fn record(place: Place, course: frottle_flight::Course<'_>) -> Result<Vec<View>, Error> {
    let mut session = flight_session(place);
    let mut path = Vec::with_capacity(FRAMES);
    for frame in 0..FRAMES {
        fly(&mut session, frame, course)?;
        path.push(session.view(WIDTH as f32 / HEIGHT as f32, course, STEP.as_secs_f32()));
    }
    Ok(path)
}

// Average whole 4x4 blocks so subpixel wires still contribute to the contact sheet.
fn thumbnail(pixels: &[u8], row: &mut [[u8; 4]], column: usize) {
    for (lines, cells) in pixels
        .as_chunks::<{ 16 * WIDTH as usize }>()
        .0
        .iter()
        .zip(row.as_chunks_mut::<{ 3 * THUMB }>().0.iter_mut())
    {
        let Some(tile) = cells.as_chunks_mut::<THUMB>().0.get_mut(column) else {
            continue;
        };
        let mut accum = [[0_u16; 4]; THUMB];
        for scanline in lines.as_chunks::<{ 4 * WIDTH as usize }>().0.iter() {
            for (rgba, block) in accum.iter_mut().zip(scanline.as_chunks::<16>().0.iter()) {
                for pixel in block.as_chunks::<4>().0 {
                    for (dst, &v) in rgba.iter_mut().zip(pixel) {
                        *dst += u16::from(v);
                    }
                }
            }
        }
        for (out, sum) in tile.iter_mut().zip(accum) {
            *out = sum.map(|n| ((n + 8) / 16).to_le_bytes()[0]);
        }
    }
}

fn levels(reference: &[u8]) -> [f64; 3] {
    let mut total = [0_u64; 3];
    // Even an all-white block sums to just 65,280. Narrow partial sums
    // let the compiler count shadows and highlights in the same SIMD pass.
    for block in reference.chunks(256) {
        let (mut sum, mut black, mut white) = (0_u16, 0_u16, 0_u16);
        for &v in block {
            sum += u16::from(v);
            black += u16::from(v < 5);
            white += u16::from(v > 250);
        }
        total[0] += u64::from(sum);
        total[1] += u64::from(black);
        total[2] += u64::from(white);
    }
    let [sum, black, white] = total;
    let n = reference.len() as f64;
    [
        sum as f64 / n,
        black as f64 * 100. / n,
        white as f64 * 100. / n,
    ]
}

pub(crate) fn run() -> Result<(), Error> {
    let settings = locations::environment()?;
    let place = settings.place;
    let base = format!("target/{}-flight", place.slug());
    let recorded = std::env::args_os()
        .nth(2)
        .map(|file| replay(place, &frottle_workers::read_flight_track(&file)?))
        .transpose()?;
    let start = Instant::now();
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (r, world) = Renderer::offscreen(&adapter, FORMAT, [WIDTH, HEIGHT], settings)?;
    let surface = target(&r.device);
    let output = surface.create_view(&Default::default());
    gpu_ready(&instance, &r.queue, start);

    let mut saved = None;
    let mut path = if let Some(views) = recorded {
        views
    } else {
        let views = record(place, world.course())?;
        saved = Some(track(place, &views)?);
        views
    };
    let render = |view: &View| {
        let mut encoder = r.device.create_command_encoder(&Default::default());
        world.draw(&r.queue, &mut encoder, &output, view);
        r.queue.submit([encoder.finish()]);
    };
    let read = || tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &surface);
    let mut report = String::from("frame,motion,luma,black_pct,white_pct,p95,outside_8_pct\n");
    let mut heat = vec![[0, 0, 0, 255]; WIDTH as usize * HEIGHT as usize];
    let row_len = 3 * THUMB * (HEIGHT as usize / 4);
    let mut sheet = vec![[0; 4]; row_len * SAMPLES.div_ceil(3 * STRIDE)];
    for (i, view) in path.iter_mut().enumerate() {
        render(view);
        if i < WARMUP || !(i - WARMUP).is_multiple_of(STRIDE) {
            // Bound queued work and preserve exposure, water and rotor history.
            instance.poll_all(true);
            continue;
        }
        let rgba = read()?;
        let shot = (i - WARMUP) / STRIDE;
        let row = sheet
            .chunks_exact_mut(row_len)
            .nth(shot / 3)
            .ok_or("Contact sheet overflow")?;
        thumbnail(&rgba, row, shot % 3);
        let reference = luminance(&rgba);
        let [mean, black, white] = levels(&reference);
        let vp = view.vp;
        let fov = 2. * vp.row(1).truncate().length().recip().atan();
        for (name, warp) in motions(fov, SIZE) {
            if !matches!(name, "subpixel-a" | "roll" | "yaw") {
                continue;
            }
            view.vp = warp * vp;
            render(view);
            let probe = compare(SIZE, &reference, &luminance(&read()?), warp, &mut heat);
            if probe.count == 0 {
                return Err("No shared pixels".into());
            }
            let pct = probe.flicker as f64 * 100. / probe.count as f64;
            writeln!(
                report,
                "{i},{name},{mean:.3},{black:.4},{white:.4},{},{pct:.5}",
                probe.percentile(95)
            )?;
        }
        view.vp = vp;
    }
    frottle_workers::write_capture(
        &format!("{base}.png"),
        WIDTH / 4 * 3,
        HEIGHT / 4 * u32::try_from(sheet.len() / row_len)?,
        sheet.as_flattened(),
    )?;
    frottle_workers::write_flight_report(&base, &report, saved.as_deref())?;
    println!("{base}.png and {base}.csv");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposure_counts_extremes_in_full_and_partial_blocks() {
        assert_eq!(levels(&[0, 5, 250, 255]), [127.5, 25., 25.]);
        assert_eq!(levels(&[255; 513]), [255., 0., 100.]);
        assert_eq!(levels(&[0; 257]), [0., 100., 0.]);
    }

    #[test]
    fn contact_sheet_keeps_single_pixel_highlights_and_neighbouring_tiles() {
        let pixels: Vec<_> = (0..4 * WIDTH)
            .map(|i| {
                let red = if i % WIDTH < 4 { 128 } else { 80 };
                let green = if i / WIDTH == 3 { 255 } else { 0 };
                let blue = if i == 3 * WIDTH + 7 { 255 } else { 0 };
                [red, green, blue, 255]
            })
            .collect();
        let mut row = vec![[0; 4]; 3 * THUMB];
        thumbnail(pixels.as_flattened(), &mut row, 1);
        let [left, middle, right] = row.as_chunks::<THUMB>().0 else {
            unreachable!("one row of three tiles")
        };
        assert!(left.iter().chain(right).all(|p| *p == [0; 4]));
        let [first, second, rest @ ..] = middle;
        assert_eq!(*first, [128, 64, 0, 255]);
        assert_eq!(*second, [80, 64, 16, 255]);
        assert!(rest.iter().all(|p| *p == [80, 64, 0, 255]));
    }

    #[test]
    fn every_pilot_track_preserves_all_recorded_rays_and_times() -> Result<(), Error> {
        for place in Place::ALL {
            let site = crate::world::TestSite::for_place(place);
            let path = record(place, site.course())?;
            let data = track(place, &path)?;
            let replayed = replay(place, &data)?;
            assert_eq!(replayed.len(), path.len());
            for (original, restored) in path.iter().zip(replayed) {
                assert_eq!(restored.vp, original.vp);
                assert_eq!(restored.body, original.body);
                assert_eq!(restored.eye, original.eye);
                assert_eq!(restored.time, original.time);
                assert_eq!(restored.fpv, original.fpv);
                assert_eq!(restored.drone, original.drone);
                assert_eq!(restored.rpm, original.rpm);
                assert_eq!(restored.wind, original.wind);
                assert_eq!(restored.airflow, original.airflow);
            }
        }
        Ok(())
    }

    #[test]
    fn recorded_matrices_keep_skewed_rays_and_reject_non_rigid_poses() -> Result<(), Error> {
        let place = Place::Varvet;
        let shot = *place.shots().first().ok_or("No camera")?;
        let mut view = locations::camera(shot, 0.);
        let round_trip = |v: &View| -> Result<View, Error> {
            let data = track(place, std::slice::from_ref(v))?;
            decode(data.lines().nth(1).ok_or("No record")?, false)
        };
        // Move the principal point and skew the horizontal plane slightly.
        // A roll close to half a turn must keep the original body basis.
        let mut planes = view.vp.transpose();
        planes.x_axis += planes.w_axis * 0.1 + planes.y_axis * 0.001;
        planes.y_axis -= planes.w_axis * 0.04;
        view.vp = planes.transpose();
        view.body = Mat4::from_rotation_y(std::f32::consts::PI - 0.0001);
        let kept = round_trip(&view)?;
        assert_eq!(kept.vp, view.vp);
        assert_eq!(kept.body, view.body);

        for bad in [
            Mat4::IDENTITY,
            Mat4 {
                w_axis: -planes.w_axis,
                ..planes
            }
            .transpose(),
            Mat4 {
                z_axis: -planes.z_axis,
                ..planes
            }
            .transpose(),
            Mat4 {
                x_axis: planes.x_axis + planes.y_axis,
                ..planes
            }
            .transpose(),
        ] {
            view.vp = bad;
            assert!(round_trip(&view).is_err(), "{bad:?}");
        }
        view.vp = kept.vp;
        for bad in [
            Mat4::from_scale(Vec3::splat(1.02)),
            Mat4::from_scale(Vec3::new(1., -1., 1.)),
            Mat4 {
                x_axis: view.body.x_axis.with_w(0.1),
                ..view.body
            },
        ] {
            view.body = bad;
            assert!(round_trip(&view).is_err(), "{bad:?}");
        }
        Ok(())
    }

    #[test]
    fn exact_camera_replay_rejects_mismatched_or_damaged_tracks() -> Result<(), Error> {
        let place = Place::Varvet;
        let shot = *place.shots().first().ok_or("No camera")?;
        let views: Vec<_> = (0..FRAMES)
            .map(|i| View {
                drone: Drone::Whoop,
                wind: [1., -2.],
                airflow: [0.2, 0.1, -0.3],
                ..locations::camera(shot, i as f32 * STEP.as_secs_f32())
            })
            .collect();
        let data = track(place, &views)?;
        let replayed = replay(place, &data)?;
        assert_eq!(track(place, &replayed)?, data);
        assert!(replay(Place::Skaret, &data).is_err());
        assert!(replay(place, data.lines().next().unwrap_or_default()).is_err());
        assert!(replay(place, &data.replace("whoop", "unknown")).is_err());
        assert!(decode("0 NaN", true).is_err());
        assert!(decode(&"0 ".repeat(41), true).is_err());
        let old = data
            .lines()
            .nth(1)
            .ok_or("No record")?
            .split_whitespace()
            .enumerate()
            .filter_map(|(i, v)| matches!(i, 1..=9 | 15..).then_some(v))
            .collect::<Vec<_>>()
            .join(" ");
        let old = decode(&old, true)?;
        assert_eq!(old.drone, Drone::Freestyle);
        assert_eq!(old.wind, [0.; 2]);
        Ok(())
    }
}
