//! Picker captures and timed laps use the same menu input as the game.
use super::{
    A, Buttons, DOWN, Duration, Error, FORMAT, Instant, Page, SAMPLES, Session, Settings,
    StudioSettings, WARMUP, capture, capture_size, laps, record_if_requested, send_frame,
};

pub(crate) fn run() -> Result<(), Error> {
    use crate::world::Workshop;

    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let mode = std::env::args().nth(2);
    if !matches!(mode.as_deref(), None | Some("motion" | "replay" | "bench")) {
        return Err("Use --workshop [motion|bench|replay]".into());
    }
    let motion = mode.as_deref() == Some("motion");
    let replay = mode.as_deref() == Some("replay");
    let benchmark = mode.as_deref() == Some("bench");
    let size = capture_size(motion || replay, benchmark);
    let runs = if benchmark {
        let raw = std::env::var_os("TT_LAPS");
        laps(raw.as_deref().map(|v| v.to_str().unwrap_or("")))?
    } else {
        1
    };
    let samples = if benchmark { SAMPLES * runs } else { 0 };
    let (mut renderer, world, mut timer) = super::profile::serial::Benchmark::open(
        &adapter,
        size,
        StudioSettings::default(),
        samples,
    )?;
    let ready = renderer.prepare_workshop();
    renderer.hud.workshop_labels(Settings::default())?;
    let mut bench = ready.finish();
    bench.prepare(&world, &renderer.queue);
    renderer.workshop = Some(bench);
    let target = tiny_throttle::readback::target(&renderer.device, FORMAT, size);
    let view = target.create_view(&Default::default());
    let mut s = Session::new(Settings::default());
    record_if_requested(&mut s)?;
    let press = |s: &mut Session, key| {
        s.update(
            Duration::ZERO,
            Buttons {
                pressed: key,
                ..Buttons::default()
            },
            None,
            world.course(),
        )
    };
    for key in [DOWN, DOWN, A] {
        press(&mut s, key);
    }
    if replay || benchmark {
        use crate::controls::{B, LEFT, RIGHT, UP};

        // Use the real picker, HUD and lens. Include UI updates, reversals
        // and holds in the 600 frames, and report first entry separately.
        instance.poll_all(true);
        for lap in 0..runs {
            if lap != 0 {
                let recording = std::mem::take(&mut s.recording);
                s = Session::new(Settings::default());
                s.recording = recording;
                for key in [DOWN, DOWN, A] {
                    press(&mut s, key);
                }
                if let Some(bench) = &mut renderer.workshop {
                    bench.release();
                }
            }
            for frame in 0..WARMUP + SAMPLES {
                if benchmark {
                    timer.release(frame);
                }
                let start = Instant::now();
                let key = match frame {
                    168 | 237 | 330 | 446 | 471 | 530 => DOWN,
                    302 | 332 | 409 | 520 | 559 | 604 => UP,
                    265 | 363 | 381 => A,
                    350 => RIGHT,
                    393 | 401 => B,
                    405 => LEFT,
                    _ => 0,
                };
                if frame == 0 || key != 0 {
                    press(&mut s, key);
                    let menu = s
                        .menu
                        .as_ref()
                        .filter(|m| m.page.in_workshop())
                        .ok_or("Left the workshop during benchmark")?;
                    renderer
                        .hud
                        .menu(&renderer.queue, menu.panel(s.settings, false))?;
                }
                if let Some(workshop) = &mut renderer.workshop {
                    workshop.look(
                        f32::from((269..300).contains(&frame))
                            - f32::from((481..518).contains(&frame)),
                    );
                }
                renderer.workshop_time = frame as f32 / 70.;
                if replay {
                    // Same button sequence, on a separate untimed run.
                    renderer.render(&world, &mut s, &view, Duration::ZERO);
                    send_frame(&instance, &renderer, &target)?;
                    continue;
                }
                let commands = renderer.encode(&world, &mut s, &view, Duration::ZERO);
                timer.submit(&instance, &renderer.queue, commands, frame >= WARMUP)?;
                if frame == 0 {
                    eprintln!("Workshop entry {:?}", start.elapsed());
                }
            }
        }
        if benchmark {
            timer.save(&instance, &["target/workshop-frames"])?;
        }
        return Ok(());
    }
    if motion {
        // Match the interactive host. The menu texture changes only as the
        // pilot navigates, while the independent camera clock runs at 30 Hz.
        for frame in 0..270u16 {
            let action = match frame {
                105 => Some(DOWN),
                149 => Some(DOWN),
                174 => Some(A),
                184 => Some(crate::controls::RIGHT),
                193 => Some(A),
                209 => Some(crate::controls::B),
                215 => Some(crate::controls::LEFT),
                224 | 247 => Some(crate::controls::UP),
                _ => None,
            };
            if let Some(key) = action {
                press(&mut s, key);
            }
            if frame == 0 || action.is_some() {
                let menu = s.menu.as_ref().ok_or("Expected the drone picker")?;
                renderer
                    .hud
                    .menu(&renderer.queue, menu.panel(s.settings, false))?;
            }
            if let Some(workshop) = &mut renderer.workshop {
                workshop.look(f32::from((123..140).contains(&frame)));
            }
            renderer.workshop_time = f32::from(frame) / 30.;
            renderer.render(&world, &mut s, &view, Duration::ZERO);
            send_frame(&instance, &renderer, &target)?;
        }
        return Ok(());
    }

    let mut shot = |s: &mut Session, t: f32, name: &str| -> Result<(), Error> {
        let menu = s.menu.as_ref().ok_or("Expected the drone picker")?;
        if !menu.page.in_workshop() {
            return Err("Missed the drone picker".into());
        }
        renderer
            .hud
            .menu(&renderer.queue, menu.panel(s.settings, false))?;
        renderer.workshop_time = t;
        renderer.render(&world, s, &view, Duration::ZERO);
        capture(
            &instance,
            &renderer,
            &target,
            &format!("target/workshop-{name}.png"),
        )
    };
    shot(&mut s, 0., "entry")?;
    shot(&mut s, 0.65, "pan")?;
    for (index, &drone) in frottle_flight::Drone::ALL.iter().enumerate() {
        let time = Workshop::DURATION + index as f32 * 1.5;
        if index != 0 {
            press(&mut s, DOWN);
            shot(&mut s, time - 0.9, "before-switch")?;
            shot(&mut s, time - 0.74, "switch")?;
        }
        press(&mut s, A);
        if s.quad.drone() != drone {
            return Err("Workshop changed the wrong drone".into());
        }
        shot(&mut s, time, drone.id())?;
    }
    let settled = Workshop::DURATION + frottle_flight::Drone::ALL.len() as f32 * 1.5;
    press(&mut s, crate::controls::RIGHT);
    shot(&mut s, settled, "button")?;
    press(&mut s, A);
    shot(&mut s, settled, "parameters")?;
    for (name, page) in [
        ("throttle", Page::Throttle),
        ("rates", Page::Rates),
        ("camera", Page::Camera),
    ] {
        press(&mut s, A);
        if !s.menu.as_ref().is_some_and(|m| m.page == page) {
            return Err("Missing tuning page".into());
        }
        shot(&mut s, settled, name)?;
        press(&mut s, crate::controls::B);
        press(&mut s, DOWN);
    }
    Ok(())
}
