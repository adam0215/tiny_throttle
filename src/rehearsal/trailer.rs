//! Render a batch of shots in one world. The editor sends one row per exposure
//! sample, with blank lines separating cuts. stdout contains only RGBA pixels.
use super::{Error, FORMAT, Renderer, TimeOfDay, locations};
use crate::world::View;
use glam::{Mat3, Mat4, Quat, Vec3, camera::rh::view};
use std::io::{self, BufRead, Read};

// A row contains at most 23 floating-point values. Read one at a time
// so cut length never determines the amount of resident input.
pub(super) fn rows(mut input: impl BufRead) -> impl Iterator<Item = io::Result<String>> {
    std::iter::from_fn(move || {
        let mut line = String::new();
        match input.by_ref().take(4097).read_line(&mut line) {
            Ok(0) => None,
            Ok(n) if n > 4096 => Some(Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Trailer row exceeds 4 KiB",
            ))),
            Ok(_) => Some(Ok(line)),
            Err(e) => Some(Err(e)),
        }
    })
}

fn sample(row: &str) -> Result<(TimeOfDay, View), Error> {
    let values = row
        .split_whitespace()
        .map(str::parse::<f32>)
        .collect::<Result<Vec<_>, _>>()?;
    // Shift the projection rather than the eye or the FPV airframe. Offsets
    // are normalized clip-space translations for the current exposure.
    let (fields, shift) = match values.as_slice() {
        [fields @ .., dx, dy] if fields.len() == 21 && dx.abs() < 0.01 && dy.abs() < 0.01 => {
            (fields, Mat4::from_translation(Vec3::new(*dx, *dy, 0.)))
        }
        fields => (fields, Mat4::IDENTITY),
    };
    let &[hour, time, fov, ref pose @ .., rpm, tilt] = fields else {
        return Err("Missing trailer settings".into());
    };
    let &[x, y, z, fx, fy, fz, ux, uy, uz, bx, by, bz, qx, qy, qz, qw] = pose else {
        return Err("Invalid trailer row".into());
    };
    let eye = Vec3::new(x, y, z);
    let forward = Vec3::new(fx, fy, fz);
    let up = Vec3::new(ux, uy, uz);
    let q = Quat::from_xyzw(qx, qy, qz, qw);
    if !values.iter().all(|v| v.is_finite())
        || !(0.1..3.).contains(&fov)
        || forward.cross(up).length() < 0.001
        || !q.is_normalized()
    {
        return Err("Invalid trailer camera".into());
    }
    let mut camera = View {
        eye,
        vp: shift
            * View::projection(fov, 16. / 9.)
            * view::look_to_mat4(eye, forward.normalize(), up.normalize()),
        body: Mat4::from_rotation_translation(q, Vec3::new(bx, by, bz)),
        time,
        rpm: [rpm; 4],
        fpv: false,
        showcase: false,
        drone: Default::default(),
        wind: [1.6, 0.6],
        airflow: [0.; 3],
        phase: None,
        splash: None,
    };
    if tilt > 0. {
        let front = forward.normalize();
        let left = up.cross(front).normalize();
        let aim = Quat::from_mat3(&Mat3::from_cols(front, left, front.cross(left)));
        let body = aim * Quat::from_rotation_y(tilt.to_radians());
        // Set the virtual lens higher and farther aft than the racing
        // camera so the front rotor arcs frame the bottom corners.
        let center = eye - body * Vec3::new(0.032, 0., 0.020);
        camera.body = Mat4::from_rotation_translation(body, center);
        camera.fpv = true;
    }
    Ok((TimeOfDay::new(hour).ok_or("Invalid hour")?, camera))
}

struct Options {
    width: u32,
    detail: f32,
    radio: bool,
    full: bool,
}

fn options(args: &[String]) -> Result<Options, Error> {
    let [width, detail, flags @ ..] = args else {
        return Err("Use --trailer WIDTH DETAIL [radio|-] [full]".into());
    };
    let width = width.parse::<u32>()?;
    if !(320..=3840).contains(&width) || !width.is_multiple_of(32) {
        return Err("Trailer width must be a multiple of 32 between 320 and 3840".into());
    }
    let detail = detail.parse::<f32>()?;
    if !(1.0..=3.0).contains(&detail) {
        return Err("Trailer detail scale must be between 1 and 3".into());
    }

    // The batch editor passes an empty set name for an undressed scene.
    let (set, full) = match flags {
        [set @ .., last] if last == "full" => (set, true),
        _ => (flags, false),
    };
    let radio = match set {
        [] => false,
        [name] if name.is_empty() || name == "-" => false,
        [name] if name == "radio" => true,
        _ => return Err("Expected optional trailer arguments [radio|-] [full]".into()),
    };
    Ok(Options {
        width,
        detail,
        radio,
        full,
    })
}

pub(crate) fn run() -> Result<(), Error> {
    let place = locations::selected()?;
    let Options {
        width,
        detail,
        radio,
        full,
    } = options(&std::env::args().skip(2).collect::<Vec<_>>())?;
    if radio && place != super::Place::Varvet {
        return Err("The radio set requires TT_WORLD=varvet".into());
    }
    let height = width * 9 / 16;
    let mut frames = rows(io::stdin().lock()).map(|row| {
        let row = row?;
        (!row.trim().is_empty()).then(|| sample(&row)).transpose()
    });
    let mut shot = 0;
    let first = loop {
        match frames.next().ok_or("No frames")?? {
            Some(frame) => break frame,
            None => shot += 1,
        }
    };
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (r, mut world) = Renderer::offscreen(
        &adapter,
        FORMAT,
        [width, height],
        place.lighting().at_time(first.0),
    )?;
    world.set_detail_scale(detail);
    world.set_full_detail(full);
    if radio {
        world.dress_radio_shot(&r.device);
    }
    let target = tiny_throttle::readback::target(&r.device, FORMAT, [width, height]);
    let view = target.create_view(&Default::default());
    let mut last: Option<(Vec3, Vec3)> = None;
    let mut warned = false;
    for frame in std::iter::once(Ok(Some(first))).chain(frames) {
        let Some((hour, camera)) = frame? else {
            last = None;
            shot += 1;
            warned = false;
            continue;
        };
        let body = camera.body.w_axis.truncate();
        if let Some((from, previous)) = last
            && !warned
            && (world
                .course()
                .clearance(from.into(), camera.eye.into(), 0.035)
                < 1.
                || (camera.rpm != [0.; 4]
                    && world.course().clearance(previous.into(), body.into(), 0.11) < 1.))
        {
            eprintln!(
                "{} shot {shot} check clearance at {:.3}s",
                place.slug(),
                camera.time
            );
            warned = true;
        }
        last = Some((camera.eye, body));
        world.set_time(&r.device, &r.queue, hour);
        let mut encoder = r.device.create_command_encoder(&Default::default());
        world.draw(&r.queue, &mut encoder, &view, &camera);
        r.queue.submit([encoder.finish()]);
        frottle_workers::write_frame(&tiny_throttle::readback::rgba(
            &instance, &r.device, &r.queue, &target,
        )?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailer_checks_options_before_reading_the_first_frame() -> Result<(), Error> {
        for set in ["", "-", "radio"] {
            let shot = options(&["1920", "2", set, "full"].map(String::from))?;
            assert_eq!(shot.radio, set == "radio");
            assert!(shot.full);
        }
        let plain = options(&["1280", "1"].map(String::from))?;
        assert!(!plain.radio && !plain.full);
        assert!(options(&["1280", "1", "full"].map(String::from))?.full);
        assert!(options(&["1280", "1", "raido"].map(String::from)).is_err());
        assert!(options(&["1280", "1", "-", "ful"].map(String::from)).is_err());
        assert!(options(&["1280", "1", "radio", "full", "extra"].map(String::from)).is_err());
        assert!(options(&["321", "1"].map(String::from)).is_err());
        assert!(options(&["1280", "NaN"].map(String::from)).is_err());
        Ok(())
    }

    #[test]
    fn rows_preserve_cuts_and_stop_at_the_limit() {
        let text = format!("1 2 3 4\r\n\n{}", "9".repeat(4097));
        let mut input = rows(text.as_bytes());
        assert_eq!(
            input.next().and_then(Result::ok).as_deref(),
            Some("1 2 3 4\r\n")
        );
        assert_eq!(input.next().and_then(Result::ok).as_deref(), Some("\n"));
        assert!(matches!(input.next(), Some(Err(_))));
    }
}
