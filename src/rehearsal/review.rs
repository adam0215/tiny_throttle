//! Reconstruct one recorded camera without running the flight controller.
//! Report the menu separately so the artwork remains unobstructed.
use super::{Error, FORMAT, HEIGHT, Place, Renderer, TimeOfDay, WIDTH};
use crate::{
    notes::{Frame, Scene},
    world::View,
};
use glam::Mat4;
use std::{path::Path, time::Duration};

fn review_time(text: &str) -> Result<Duration, Error> {
    let seconds = text.parse::<f64>()?;
    if !(0.0..18_446_744_073_709.).contains(&seconds) {
        return Err("Expected non-negative seconds within the recording clock".into());
    }
    // Match Python's round(seconds * 1e6) in scripts/review-recording.
    // Truncating a nanosecond duration can select the previous frame.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The seconds limit keeps the rounded microseconds within u64"
    )]
    let micros = (seconds * 1e6).round_ties_even() as u64;
    Ok(Duration::from_micros(micros))
}

#[test]
fn rendered_time_matches_the_recording_inspector_at_microsecond_boundaries() -> Result<(), Error> {
    for (time, us) in [
        ("5.00123", 5_001_230),
        ("1.000001", 1_000_001),
        ("1.0000006", 1_000_001),
        ("1.0000004", 1_000_000),
        ("0.0000005", 0),
        ("0.0000015", 2),
        ("1e12", 1_000_000_000_000_000_000),
    ] {
        assert_eq!(review_time(time)?.as_micros(), us, "{time}");
    }
    for invalid in ["NaN", "-1", "inf", "18446744073709"] {
        assert!(review_time(invalid).is_err());
    }
    Ok(())
}

pub(crate) fn run() -> Result<(), Error> {
    if std::env::args_os().len() != 4 {
        return Err("Use --review RECORDING_FOLDER SECONDS".into());
    }
    let dir = std::env::args_os()
        .nth(2)
        .ok_or("Expected recording folder")?;
    let time = review_time(&std::env::args().nth(3).ok_or("Expected seconds")?)?;
    let (state, row) = frottle_workers::recording::read_at(Path::new(&dir), time)?;
    let frame = Frame::<String>::unpack(state, &row)?;
    println!(
        "Position {:?} m · velocity {:?} m/s",
        frame.position_m, frame.velocity_mps
    );
    let place = Place::named(&frame.world).ok_or("Unknown world in recording")?;
    let drone = frottle_flight::Drone::from_id(&frame.drone).ok_or("Unknown drone")?;
    let lighting = place
        .lighting()
        .at_time(TimeOfDay::new(frame.hour).ok_or("Invalid hour")?);
    let [width, height] = frame.size;
    println!("{} · {} · {:.2} h", place.name(), drone.name(), frame.hour);
    if let Some(menu) = frame.menu {
        print!("{} / {}", menu.page, menu.item);
        if let Some(value) = menu.value {
            print!(" · {value}");
        }
        if let Some(preview) = menu.preview {
            print!(" · {preview}");
        }
        println!();
    }
    if matches!(frame.scene, Scene::Loading) {
        return Err("Loading at this timestamp. Select a time before or after the switch.".into());
    }
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let size = if width <= WIDTH && height <= HEIGHT {
        frame.size
    } else {
        let fit = f64::min(
            f64::from(WIDTH) / f64::from(width),
            f64::from(HEIGHT) / f64::from(height),
        );
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "Fitted to the positive rehearsal dimensions"
        )]
        frame
            .size
            .map(|v| (f64::from(v) * fit).round().max(1.) as u32)
    };
    let (r, world) = Renderer::offscreen(&adapter, FORMAT, size, lighting)?;
    let target = tiny_throttle::readback::target(&r.device, FORMAT, size);
    let view = target.create_view(&Default::default());
    let mut encoder = r.device.create_command_encoder(&Default::default());
    match frame.scene {
        Scene::Flight {
            eye,
            forward,
            vp,
            body,
            fpv,
            showcase,
            time,
            rpm,
            phase,
            wind,
            airflow,
        } => {
            println!("Eye {eye:?} · direction {forward:?}");
            if !showcase {
                let subject = world.subject(eye.into(), forward.into());
                println!(
                    "Centre estimate · {}",
                    subject.as_deref().unwrap_or("No static object")
                );
            }
            let camera = View {
                drone,
                eye: eye.into(),
                vp: Mat4::from_cols_array(&vp),
                body: Mat4::from_cols_array(&body),
                fpv,
                showcase,
                time,
                rpm,
                phase,
                wind,
                airflow,
                splash: None,
            };
            world.draw(&r.queue, &mut encoder, &view, &camera);
        }
        Scene::Bench(camera) => {
            drop(r.prepare_workshop().finish().draw_at(
                &world,
                &r.queue,
                &mut encoder,
                &view,
                camera,
            ));
        }
        Scene::Loading => unreachable!(),
    }
    r.queue.submit([encoder.finish()]);
    let pixels = tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &target)?;
    let file = format!("target/review-{}-{}.png", place.slug(), time.as_micros());
    frottle_workers::write_capture(&file, size[0], size[1], &pixels)?;
    println!("{file}");
    Ok(())
}
