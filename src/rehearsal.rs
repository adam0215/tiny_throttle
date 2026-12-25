//! Explicit, offscreen verification only. The interactive loop never waits for readback.
mod kitchen;
mod landscape;
pub(crate) mod listen;
pub(crate) mod locations;
pub(crate) mod profile;
#[cfg(test)]
mod reflections;
pub(super) mod review;
pub(crate) mod stability;
use crate::{
    Error,
    controls::{A, Buttons, DOWN, Y},
    host::Renderer,
    menu::{Menu, Page, Settings},
    session::Session,
};
use frottle_flight::{Course, Input};
use glam::{Quat, Vec3};
use std::time::{Duration, Instant};
use tiny_throttle::world::{
    Place, StudioSettings, TimeOfDay,
    bake_data::{self, Quality},
};

const WIDTH: u32 = 2560;
const HEIGHT: u32 = 1440;
const VIDEO: [u32; 2] = [1920, 1080];
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const STEP: Duration = Duration::from_micros(14_286);

const WARMUP: usize = 60;
const SAMPLES: usize = 600;
const FPV: usize = 158;
const ENTER_CHASE: usize = 175;
const CHASE: usize = 310;
const RETURN_TO_FPV: usize = 350;

// A hidden or unpaced surface can accept hundreds of submissions per second.
// The scripted takeoff still needs three simulated seconds, just like the lab.
pub(super) const WINDOW_STEP: Duration = Duration::from_nanos(16_666_667);

// Keep real stick drift, held buttons and menu repeat out of the replay.
pub(super) fn window_input(
    frame: u64,
    grounded: bool,
    place: Place,
    menu: Option<&Menu>,
) -> Buttons {
    // Exercise the same transition as the pilot, including asynchronous
    // preparation. Loading may revisit the same frame after closing the menu.
    if frame > 0
        && let Some(menu) = menu
    {
        let row = match place {
            Place::Varvet => 0,
            Place::Appelbacken => 1,
            Place::Skaret => 2,
            Place::Koket => 3,
            Place::Blueprint => 4,
        };
        let next = (menu.page == Page::Home && menu.selected == 0)
            || (menu.page == Page::Worlds && menu.selected < row);
        return Buttons {
            pressed: if next { DOWN } else { A },
            ..Default::default()
        };
    }
    let mut buttons = Buttons {
        pressed: if frame == 38 { Y } else { 0 },
        ..Buttons::default()
    };
    if frame > 9 && !grounded {
        buttons.input.throttle = if place == Place::Koket {
            match frame {
                ..32 => 0.42,
                32..60 => 0.205,
                _ => 0.30,
            }
        } else {
            0.48
        };
    }
    buttons
}

// Steer with ordinary Mode 2 inputs. Feedback keeps this recording useful as
// the craft tune evolves. There is no pose, velocity or motor override.
fn pilot(frame: usize, s: &Session) -> Buttons {
    let pressed = match frame {
        0 => A,
        ENTER_CHASE | RETURN_TO_FPV => Y,
        _ => 0,
    };
    if frame < 4 {
        return Buttons {
            pressed,
            ..Buttons::default()
        };
    }
    if s.settings.place() == Place::Koket {
        return kitchen::orbit(s, frame, pressed);
    }
    let [_, mut y, mut z] = s.quad.position_m();
    let [_, y0, z0] = s.settings.place().launch(s.settings.start);
    y -= y0;
    z -= z0 - 0.12;
    let [vx, vy, vz] = s.quad.velocity_mps();
    let rotation = Quat::from_array(s.quad.orientation_xyzw());
    let up = rotation * Vec3::Z;
    let forward = rotation * Vec3::X;

    // Ease off just before the fourth gate, then climb, brake and turn back.
    let speed = match frame {
        285..312 => 10.,
        0..285 | 312..355 => 15.,
        355..480 => 0.,
        _ => -15.,
    };
    let height = if (355..465).contains(&frame) {
        4.
    } else {
        1.55
    };
    let tilt = (2.3 * speed + 5. * (speed - vx)).clamp(-57., 57.);
    let target_up = Vec3::new(tilt.to_radians().tan(), -0.5 * y - 0.4 * vy, 1.).normalize();
    let local = rotation.conjugate() * target_up;
    let roll = (-local.y * 1.8).clamp(-0.75, 0.75);
    let pitch = (local.x * 1.8).clamp(-0.75, 0.75);
    let yaw = match frame {
        ..415 => 0.,
        415..428 => std::f32::consts::FRAC_PI_2,
        _ => std::f32::consts::PI,
    };
    let error = yaw - forward.y.atan2(forward.x);
    let turn = (error.sin().atan2(error.cos()) * 1.5).clamp(-0.85, 0.85);

    let trim = s.settings.profile().throttle_mid + 0.25 * (1. - up.z) + 0.026 * (vx / 15.).powi(2);
    let throttle = (trim + 0.12 * (height - z) - 0.058 * vz).clamp(0.10, 0.85);
    Buttons {
        pressed,
        input: Input {
            throttle,
            axes: [roll, pitch, turn],
        },
        sticks: [-turn, throttle, roll, pitch],
        ..Buttons::default()
    }
}

fn flight_settings(place: Place) -> Settings {
    let mut settings = Settings::default();
    if place == Place::Koket {
        settings.choose(frottle_flight::Drone::Whoop);
    }
    // The promenade offers a full-speed two-way line at ordinary FPV height.
    settings.launch(place, u8::from(place == Place::Skaret));
    settings
}

fn flight_session(place: Place) -> Session {
    Session::new(flight_settings(place))
}

fn fly(s: &mut Session, frame: usize, boxes: Course<'_>) -> Result<(), Error> {
    if frame == ENTER_CHASE && s.settings.place() != Place::Koket {
        s.settings.profile_mut().camera.boom = 2.;
        s.settings.profile_mut().camera.distance = 0.85;
    }
    s.update(STEP, pilot(frame, s), None, boxes);
    let [x, _, _] = s.quad.position_m();
    if s.settings.place() == Place::Koket {
        let [_, y, z] = s.quad.position_m();
        if s.quad.crashed()
            || x.abs() >= 4.8
            || y.abs() >= 3.25
            || z >= 3.05
            || (frame >= WARMUP && z < 0.65)
            || (frame == RETURN_TO_FPV && (x < 1.5 || y < 0.45))
            || (frame == SAMPLES && x > -1.5)
        {
            return Err(
                format!("Kitchen lap interrupted at {frame}, ({x:.2}, {y:.2}, {z:.2})").into(),
            );
        }
        return Ok(());
    }
    if s.quad.crashed() || (frame >= WARMUP && s.height < 0.5) {
        return Err(format!("Flight interrupted at frame {frame}, x={x:.2} m").into());
    }
    if frame == RETURN_TO_FPV && x <= s.settings.place().launch(s.settings.start)[0] + 60. {
        return Err("Flight did not reach the fourth gate".into());
    }
    Ok(())
}

fn bake_settings(args: &[String]) -> Result<(Quality, StudioSettings), Error> {
    let mut settings = locations::selected()?.lighting();
    let (quality, sun) = match args {
        [] => (Quality::Quality, &[][..]),
        [level, sun @ ..] if level == "quick" => (Quality::Quick, sun),
        [level, sun @ ..] if level == "final" => (Quality::Quality, sun),
        _ => return Err("Use --bake [quick|final] [AZIMUTH ELEVATION]".into()),
    };
    match sun {
        [] => {}
        [azimuth, elevation] => {
            settings.azimuth = azimuth.parse()?;
            settings.elevation = elevation.parse()?;
            if !settings.azimuth.is_finite() || !(2.0..=89.9).contains(&settings.elevation) {
                return Err(
                    "Expected finite azimuth and elevation between 2 and 89.9 degrees".into(),
                );
            }
        }
        _ => return Err("Provide both azimuth and elevation in degrees".into()),
    }
    Ok((quality, settings))
}

pub(super) fn prewarm() -> Result<(), Error> {
    let args: Vec<_> = std::env::args().skip(2).collect();
    let (quality, mut settings) = bake_settings(&args)?;
    if args.len() < 2 {
        settings = settings.at_time(TimeOfDay::AFTERNOON);
    }
    let [first, hot] = bake_data::prewarm(quality, settings)?;
    println!(
        "CPU lighting and materials · sun {}° / {}° · {first}",
        settings.azimuth, settings.elevation
    );
    println!("Verified cache · {hot}");
    Ok(())
}

fn option(name: &str, value: Option<&str>, fallback: u32, max: u32) -> Result<u32, Error> {
    let Some(value) = value else {
        return Ok(fallback);
    };
    value
        .parse()
        .ok()
        .filter(|v| *v <= max)
        .ok_or_else(|| format!("{name} expects 0..={max}, got {value:?}").into())
}

fn settings() -> Result<StudioSettings, Error> {
    let read = |key, default, max| {
        let raw = std::env::var_os(key);
        option(
            key,
            raw.as_deref().map(|v| v.to_str().unwrap_or("")),
            default,
            max,
        )
    };
    let time = match std::env::var("TT_HOUR") {
        Ok(value) => value
            .parse()
            .ok()
            .and_then(TimeOfDay::new)
            .ok_or("TT_HOUR expects a decimal hour from 0 to 24")?,
        Err(std::env::VarError::NotPresent) => TimeOfDay::AFTERNOON,
        Err(e) => return Err(e.into()),
    };
    let defaults = locations::selected()?.lighting().at_time(time);
    let selected = StudioSettings {
        reflection: read("TT_REFLECTION", defaults.reflection, 2)?,
        water_quality: read("TT_WATER", defaults.water_quality, 2)?,
        bloom: f32::from(read("TT_BLOOM", 1, 1)? == 1),
        tone: read("TT_TONE", defaults.tone, 3)?,
        stochastic: read("TT_STOCHASTIC", u32::from(defaults.stochastic), 1)? == 1,
        debug: read("TT_DEBUG", defaults.debug, 8)?,
        ..defaults
    };
    eprintln!(
        "Reflection {} · water {} · tone {} · stochastic {} · debug {}",
        selected.reflection,
        selected.water_quality,
        selected.tone,
        selected.stochastic,
        selected.debug
    );
    Ok(selected)
}

fn target(device: &wgpu::Device) -> wgpu::Texture {
    image_target(device, WIDTH, HEIGHT)
}

fn image_target(device: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Rehearsal"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

// Flush deferred texture uploads as well as submitted GPU bakes. This fence
// belongs only in rehearsal, before any warmup or measured flight frames.
fn gpu_ready(instance: &wgpu::Instance, queue: &wgpu::Queue, startup: Instant) {
    let fence = Instant::now();
    queue.submit([]);
    instance.poll_all(true);
    eprintln!(
        "Renderer startup to GPU ready {:.2} ms · final wait {:.2} ms",
        startup.elapsed().as_secs_f64() * 1000.,
        fence.elapsed().as_secs_f64() * 1000.
    );
}

fn laps(value: Option<&str>) -> Result<usize, Error> {
    let count = option("TT_LAPS", value, 1, 120)?;
    if count == 0 {
        return Err("TT_LAPS must be positive".into());
    }
    Ok(usize::try_from(count)?)
}

fn send_frame(
    instance: &wgpu::Instance,
    r: &Renderer,
    target: &wgpu::Texture,
) -> Result<(), Error> {
    let pixels = tiny_throttle::readback::rgba(instance, &r.device, &r.queue, target)?;
    frottle_workers::write_frame(&pixels)?;
    Ok(())
}

fn record_if_requested(session: &mut Session) -> Result<(), Error> {
    if std::env::var("TT_RECORD").as_deref() == Ok("1") {
        session
            .recording
            .start_in("target/recordings-test".into())?;
    }
    Ok(())
}

pub(super) fn workshop() -> Result<(), Error> {
    use crate::world::Workshop;

    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let mode = std::env::args().nth(2);
    let motion = mode.as_deref() == Some("motion");
    let replay = mode.as_deref() == Some("replay");
    let size = if motion || replay {
        VIDEO
    } else {
        [WIDTH, HEIGHT]
    };
    let (mut renderer, world) =
        Renderer::offscreen(&adapter, FORMAT, size, StudioSettings::default())?;
    let ready = renderer.prepare_workshop();
    renderer.hud.workshop_labels(Settings::default())?;
    let mut bench = ready.finish();
    bench.prepare(&world, &renderer.queue);
    renderer.workshop = Some(bench);
    let [width, height] = size;
    let target = image_target(&renderer.device, width, height);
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
    if replay || mode.as_deref() == Some("bench") {
        use crate::controls::{B, LEFT, RIGHT, UP};

        // Use the real picker, HUD and lens. Include UI updates, reversals
        // and holds in the 600 frames, and report first entry separately.
        instance.poll_all(true);
        let raw = std::env::var_os("TT_LAPS");
        let runs = if replay {
            1
        } else {
            laps(raw.as_deref().map(|v| v.to_str().unwrap_or("")))?
        };
        let mut samples = Vec::with_capacity(SAMPLES * runs);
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
                renderer.render(&world, &mut s, &view, Duration::ZERO);
                if replay {
                    // Same button sequence, on a separate untimed run.
                    send_frame(&instance, &renderer, &target)?;
                    continue;
                }
                instance.poll_all(true);
                let elapsed = start.elapsed();
                if frame == 0 {
                    eprintln!("Workshop entry {elapsed:?}");
                }
                if frame >= WARMUP {
                    samples.push(u64::try_from(elapsed.as_nanos())?);
                }
            }
        }
        if !replay {
            frottle_workers::write_samples("target/workshop-frames.json", &samples)?;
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

pub(super) fn run(benchmark: bool) -> Result<(), Error> {
    let mode = std::env::args().nth(2);
    let video = !benchmark && mode.is_some();
    let size = if video { VIDEO } else { [WIDTH, HEIGHT] };
    let runs = if benchmark {
        let raw = std::env::var_os("TT_LAPS");
        laps(raw.as_deref().map(|v| v.to_str().unwrap_or("")))?
    } else {
        1
    };
    let fixed_sticks = video && mode.as_deref() == Some("sticks");
    let settings = if fixed_sticks {
        Place::Koket.lighting().at_time(TimeOfDay::AFTERNOON)
    } else {
        settings()?
    };
    let pass = match mode.as_deref() {
        None => None,
        Some("motion" | "wake" | "sticks" | "reflection") if video => None,
        Some(name) => Some(landscape::Pass::named(name, settings.place)?),
    };
    let startup = Instant::now();
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (mut renderer, world) = Renderer::offscreen(&adapter, FORMAT, size, settings)?;
    let target = image_target(&renderer.device, size[0], size[1]);
    let view = target.create_view(&Default::default());
    gpu_ready(&instance, &renderer.queue, startup);
    if let Some(pass) = pass {
        return pass.render(&instance, &renderer, &world, &target, video, runs);
    }
    if fixed_sticks {
        return kitchen::sticks(world.course(), |s, _| {
            renderer.render(&world, s, &view, STEP);
            send_frame(&instance, &renderer, &target)
        });
    }
    let expose = |camera: &crate::world::View| {
        let mut encoder = renderer.device.create_command_encoder(&Default::default());
        world.draw(&renderer.queue, &mut encoder, &view, camera);
        renderer.queue.submit([encoder.finish()]);
        send_frame(&instance, &renderer, &target)
    };
    if video && mode.as_deref() == Some("reflection") {
        for n in 0..350u16 {
            expose(&locations::reflection(settings.place, f32::from(n) / 70.)?)?;
        }
        return Ok(());
    }
    if video && mode.as_deref() == Some("wake") {
        let (mut camera, rpm) = locations::wake(settings.place)?;
        for n in 0..180u16 {
            let t = f32::from(n) / 60.;
            let load = ((t - 0.2) * 9.).min((2.1 - t) * 5.).clamp(0., 1.);
            camera.time = t;
            camera.rpm = [rpm * load; 4];
            expose(&camera)?;
        }
        return Ok(());
    }
    let mut pilot_settings = flight_settings(settings.place);
    if video && let Some(id) = std::env::args().nth(3) {
        let drone =
            frottle_flight::Drone::from_id(&id).ok_or_else(|| format!("Unknown aircraft {id}"))?;
        pilot_settings.choose(drone);
    }
    if let Some(time) = settings.time {
        pilot_settings.hour = time.hour();
    }
    let mut s = Session::new(pilot_settings);
    record_if_requested(&mut s)?;
    if video {
        // Keep readback and encoding completely outside the timing lap.
        for frame in 0..WARMUP + SAMPLES {
            fly(&mut s, frame, world.course())?;
            renderer.render(&world, &mut s, &view, STEP);
            send_frame(&instance, &renderer, &target)?;
        }
        return Ok(());
    }
    if !benchmark && let Some(menu) = &s.menu {
        renderer
            .hud
            .menu(&renderer.queue, menu.panel(s.settings, false))?;
        renderer.render(&world, &mut s, &view, STEP);
        capture(&instance, &renderer, &target, "target/blueprint.png")?;
        let dev = crate::menu::Menu {
            page: crate::menu::Page::Developer,
            recording: s.recording.status(),
            ..Default::default()
        };
        renderer
            .hud
            .menu(&renderer.queue, dev.panel(s.settings, false))?;
        s.menu = Some(dev);
        renderer.render(&world, &mut s, &view, STEP);
        capture(&instance, &renderer, &target, "target/developer.png")?;
        let rates = crate::menu::Menu {
            page: crate::menu::Page::Rates,
            ..Default::default()
        };
        renderer
            .hud
            .menu(&renderer.queue, rates.panel(s.settings, false))?;
        s.menu = Some(rates);
        renderer.render(&world, &mut s, &view, STEP);
        capture(&instance, &renderer, &target, "target/rates.png")?;
        let weather = crate::menu::Menu {
            page: crate::menu::Page::Weather,
            ..Default::default()
        };
        renderer
            .hud
            .menu(&renderer.queue, weather.panel(s.settings, false))?;
        s.menu = Some(weather);
        renderer.render(&world, &mut s, &view, STEP);
        capture(&instance, &renderer, &target, "target/time-of-day.png")?;
        s.menu = Some(crate::menu::Menu::default());
    }
    let mut samples = Vec::with_capacity(SAMPLES * runs);
    let mut previous = Instant::now();
    let frames = if benchmark {
        WARMUP + SAMPLES
    } else {
        CHASE + 1
    };
    // Keep the same device, caches and targets hot. Replay the lead-in on
    // every lap so all measured sections cover identical camera poses.
    for step in 0..frames * runs {
        let frame = step % frames;
        if frame == 0 && step != 0 {
            let recording = std::mem::take(&mut s.recording);
            s = Session::new(pilot_settings);
            s.recording = recording;
        }
        if !benchmark && frame == 3 {
            s.settings.profile_mut().camera.tilt = 0.;
        }
        if !benchmark && frame == 4 {
            s.settings.profile_mut().camera.tilt =
                flight_settings(settings.place).profile().camera.tilt;
        }
        fly(&mut s, frame, world.course())?;
        if benchmark || matches!(frame, 2 | 3 | FPV | CHASE) {
            renderer.render(&world, &mut s, &view, STEP);
        }
        if benchmark {
            instance.poll_all(true);
            let now = Instant::now();
            if frame >= WARMUP {
                samples.push(u64::try_from((now - previous).as_nanos())?);
            }
            previous = now;
        } else {
            let path = match frame {
                3 => Some("target/zero.png"),
                2 => Some("target/launch.png"),
                FPV => Some("target/fpv.png"),
                CHASE => Some("target/chase.png"),
                _ => None,
            };
            if let Some(path) = path {
                capture(&instance, &renderer, &target, path)?;
            }
        }
    }
    if !benchmark {
        let [x, y, z] = settings.place.launch(s.settings.start);
        let release = if settings.place == Place::Koket {
            2.9
        } else {
            z + 5.88
        };
        let mut drop = Session::new(Settings {
            spawn: Some(([x, y, release], 0.)),
            ..flight_settings(settings.place)
        });
        drop.update(
            STEP,
            Buttons {
                pressed: A,
                ..Default::default()
            },
            None,
            world.course(),
        );
        for _ in 0..100 {
            drop.update(STEP, Buttons::default(), None, world.course());
        }
        if !drop.quad.crashed() {
            return Err("Expected impact during capture".into());
        }
        renderer.render(&world, &mut drop, &view, STEP);
        capture(&instance, &renderer, &target, "target/crash.png")?;
    }
    if benchmark {
        frottle_workers::write_samples("target/frames.json", &samples)?;
        frottle_workers::write_samples(
            &format!("target/{}-frames.json", settings.place.slug()),
            &samples,
        )?;
        println!(
            "{} completed offscreen frames at {WIDTH}x{HEIGHT}, serial GPU completion. Run cargo lab budget target/frames.json",
            samples.len()
        );
    }
    Ok(())
}

fn capture(
    instance: &wgpu::Instance,
    r: &Renderer,
    target: &wgpu::Texture,
    path: &str,
) -> Result<(), Error> {
    let rgba = tiny_throttle::readback::rgba(instance, &r.device, &r.queue, target)?;
    frottle_workers::write_capture(path, WIDTH, HEIGHT, &rgba)?;
    println!("{path}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires Metal"]
    fn shared_hud_pass_matches_the_profiler_with_and_without_instruments() -> Result<(), Error> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
        let size = [WIDTH, HEIGHT];
        let (mut r, world) = Renderer::offscreen(&adapter, FORMAT, size, Place::Koket.lighting())?;
        let surface = target(&r.device);
        let view = surface.create_view(&Default::default());
        let mut s = flight_session(Place::Koket);
        for frame in 0..=WARMUP {
            fly(&mut s, frame, world.course())?;
        }
        // Look at an uninterrupted patch of plaster. Re-rasterising the
        // whole room can reorder coincident edges at a few MSAA samples.
        // Keep the underlying image stable for a byte-for-byte HUD test.
        let camera = locations::camera(("wall", [-4.3, 1.1, 2.4], [-4.9, 1.1, 2.4], 0.37), 1.);
        let read = || tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &surface);
        let mut bare: Option<Vec<u8>> = None;
        for enabled in [false, true] {
            s.settings.hud = enabled;
            s.settings.sticks = enabled;
            let mut reference = r.device.create_command_encoder(&Default::default());
            world.draw(&r.queue, &mut reference, &view, &camera);
            r.hud
                .draw(&r.queue, &mut reference, &view, &s, &r.metrics, size);
            r.queue.submit([reference.finish()]);
            let separate = read()?;

            let mut encoder = r.device.create_command_encoder(&Default::default());
            {
                let mut pass = r
                    .draw_view(&world, &mut encoder, &view, &camera)
                    .ok_or("missing composite pass")?;
                r.hud.draw_on(&r.queue, &mut pass, &s, &r.metrics, size);
            }
            r.queue.submit([encoder.finish()]);
            let combined = read()?;
            let errors = combined
                .iter()
                .zip(&separate)
                .filter(|(a, b)| a != b)
                .count();
            assert_eq!(
                errors, 0,
                "HUD compositing changed with instruments {enabled}"
            );
            if let Some(empty) = &bare {
                assert!(
                    combined.iter().zip(empty).filter(|(a, b)| a != b).count() > 1000,
                    "instruments not drawn"
                );
            } else {
                bare = Some(combined);
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires Metal"]
    fn daylight_changes_in_place_and_returns_to_the_same_view() -> Result<(), Error> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
        let place = Place::Skaret;
        let settings = StudioSettings {
            mode: StudioSettings::WORLD_ONLY,
            ..place.lighting().at_time(TimeOfDay::AFTERNOON)
        };
        let (r, mut world) = Renderer::offscreen(&adapter, FORMAT, [WIDTH, HEIGHT], settings)?;
        let surface = target(&r.device);
        let view = surface.create_view(&Default::default());
        let camera = locations::camera(locations::shot(place, "street")?, 4.);
        let render = |world: &crate::world::World, camera: &crate::world::View| {
            let mut encoder = r.device.create_command_encoder(&Default::default());
            world.draw(&r.queue, &mut encoder, &view, camera);
            r.queue.submit([encoder.finish()]);
            tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &surface)
        };
        let day = render(&world, &camera)?;
        let mean = |pixels: &[u8]| {
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(|px| u64::from(px[1]))
                .sum::<u64>()
                / (u64::from(WIDTH) * u64::from(HEIGHT))
        };
        for hour in [18., 0., 15.5] {
            let start = Instant::now();
            let time = TimeOfDay::new(hour).ok_or("invalid hour")?;
            world.preview_time(&r.device, &r.queue, time);
            let preview = render(&world, &camera)?;
            let preview_time = start.elapsed();
            let start = Instant::now();
            world.set_time(&r.device, &r.queue, time);
            let submit = start.elapsed();
            assert_eq!(world.time(), Some(time));
            let image = render(&world, &camera)?;
            eprintln!(
                "{hour} h, preview {preview_time:?}, submit {submit:?}, complete {:?}, green {}",
                start.elapsed(),
                mean(&image)
            );
            assert!(mean(&preview).abs_diff(mean(&image)) < 14);
            if hour == 0. {
                assert!(mean(&image) > 5 && mean(&image) < mean(&day) * 3 / 4);
                assert!(
                    image
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|[r, g, b, _]| *r > 190 && r > g && g > b)
                );
                // Sight along the key's bearing over the water. Its projected
                // position must agree with the bright part of the lunar disc.
                let moon = settings.at_time(time).light_direction();
                let eye = Vec3::new(-61., -66., 2.1);
                let aim = eye + moon.with_z(0.24);
                let coast = locations::camera(("moon", eye.into(), aim.into(), 0.93), 4.);
                let sky = render(&world, &coast)?;
                let projected = coast.vp.project_point3(eye + moon);
                let row = (0..HEIGHT)
                    .find(|&y| (y as f32 - (1. - projected.y) * 0.5 * HEIGHT as f32).abs() <= 0.5)
                    .ok_or("moon outside frame")? as usize;
                let start = (row * WIDTH as usize + WIDTH as usize / 2) * 4;
                frottle_workers::write_capture("target/skaret-moon.png", WIDTH, HEIGHT, &sky)?;
                assert!(
                    sky.get(start).is_some_and(|&r| r > 170),
                    "missing lunar disc"
                );
            }
            if time == TimeOfDay::AFTERNOON {
                assert!(day == image, "repeated hour changed the image");
            }
            frottle_workers::write_capture(
                &format!("target/skaret-{hour}.png"),
                WIDTH,
                HEIGHT,
                &image,
            )?;
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires Metal and Rune"]
    fn menu_changes_worlds_on_one_device_without_advancing_during_loading() -> Result<(), Error> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
        let mut r = Renderer::new(&adapter, FORMAT, [WIDTH, HEIGHT])?;
        let surface = target(&r.device);
        let view = surface.create_view(&Default::default());
        let mut session = Session::new(Settings {
            hour: 21.25,
            ..Settings::default()
        });
        let mut world = r.depart(session.settings)?.finish();
        record_if_requested(&mut session)?;
        let recording = session.recording.active();

        // Enter from the launch menu and return to flight through both pages.
        // Keep the recorder and the Metal device across every subsequent load.
        use crate::controls::B;
        let ready = r.prepare_workshop();
        r.hud.workshop_labels(session.settings)?;
        let mut bench = ready.finish();
        bench.prepare(&world, &r.queue);
        r.workshop = Some(bench);
        for key in [DOWN, DOWN, A, DOWN, B, B] {
            let press = Buttons {
                pressed: key,
                ..Buttons::default()
            };
            assert!(session.update(Duration::ZERO, press, None, world.course()));
            if let Some(menu) = &session.menu {
                if key == A {
                    assert!(menu.page.in_workshop());
                }
                r.hud
                    .menu(&r.queue, menu.panel(session.settings, session.started))?;
            }
            r.render(&world, &mut session, &view, WINDOW_STEP);
        }
        assert!(session.menu.is_none());
        r.workshop = None;

        for place in [
            Place::Varvet,
            Place::Appelbacken,
            Place::Skaret,
            Place::Koket,
            Place::Blueprint,
        ] {
            session.pause(None);
            for frame in 1..16 {
                let Some(menu) = &session.menu else { break };
                r.hud
                    .menu(&r.queue, menu.panel(session.settings, session.started))?;
                r.render(&world, &mut session, &view, Duration::ZERO);
                let input = window_input(frame, false, place, session.menu.as_ref());
                assert!(session.update(Duration::ZERO, input, None, world.course()));
            }
            assert!(session.menu.is_none());
            assert_eq!(session.settings.place(), place);
            drop(world);

            let loading = r.depart(session.settings)?;
            session.note([WIDTH, HEIGHT], || crate::notes::Scene::Loading);
            r.loading(&view, Duration::ZERO, &session);
            let first = tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &surface)?;
            assert!(
                first
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|px| px[0] > 220)
                    .count()
                    > 200
            );
            session.pause(None);
            r.loading(&view, Duration::from_millis(450), &session);
            let second = tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &surface)?;
            let changed = first
                .as_chunks::<4>()
                .0
                .iter()
                .zip(second.as_chunks::<4>().0)
                .filter(|(a, b)| a != b)
                .count();
            assert!(
                (10..500).contains(&changed),
                "only the dots move, {changed} pixels changed"
            );
            world = loading.finish();
            assert_eq!(world.time(), Some(session.settings.time()));
            assert_eq!(world.place(), place);
            assert_eq!(session.recording.active(), recording);
            assert!(session.menu.is_some());
            assert_eq!(session.quad.elapsed_s(), 0.);
            let resume = Buttons {
                pressed: A,
                ..Default::default()
            };
            assert!(session.update(Duration::ZERO, resume, None, world.course()));
            let chase = session.settings.profile().camera.chase;
            for frame in 0..180 {
                let input = window_input(frame, false, place, None);
                assert!(session.update(WINDOW_STEP, input, None, world.course()));
                if matches!(frame, 0 | 37 | 38 | 179) {
                    r.render(&world, &mut session, &view, WINDOW_STEP);
                }
            }
            assert!(session.height > 1., "{place:?}");
            assert!(!session.quad.crashed());
            assert_ne!(session.settings.profile().camera.chase, chase);
            instance.poll_all(true);
        }
        Ok(())
    }

    #[test]
    fn window_rehearsal_arms_before_takeoff_and_switches_camera() {
        for place in Place::ALL {
            let site = crate::world::TestSite::for_place(place);
            for grounded in [false, true] {
                let mut session = Session::new(Settings::default());
                for frame in 0..180 {
                    session.update(
                        WINDOW_STEP,
                        window_input(frame, grounded, place, session.menu.as_ref()),
                        None,
                        site.course(),
                    );
                }
                assert_eq!(session.settings.place(), place);
                assert!(!session.quad.crashed(), "{place:?}");
                assert!(session.settings.profile().camera.chase);
                assert_eq!(
                    session.height < 1.,
                    grounded,
                    "{place:?} z={} v={:?}",
                    session.height,
                    session.quad.velocity_mps()
                );
            }
        }
    }

    #[test]
    fn sustained_run_is_bounded_and_opt_in() -> Result<(), Error> {
        assert_eq!(laps(None)?, 1);
        assert_eq!(laps(Some("10"))?, 10);
        assert!(laps(Some("0")).is_err());
        assert!(laps(Some("121")).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "CPU timing on loaded courses, run in isolation"]
    fn profile_flight_cpu() -> Result<(), Error> {
        for place in Place::ALL {
            let site = crate::world::TestSite::for_place(place);
            let course = site.course();
            let flat = course
                .parts
                .chunks(16)
                .enumerate()
                .map(|(i, parts)| frottle_flight::Cell::cover(i * 16, parts))
                .collect::<Vec<_>>();
            let reference = Course {
                cells: &flat,
                ..course
            };
            // Reverse the order halfway through. Compare the same physical
            // trajectory outside the timed sections, including warmup.
            let mut poses = Vec::with_capacity(WARMUP + SAMPLES);
            for (method, course) in [
                ("flat", reference),
                ("tree", course),
                ("tree", course),
                ("flat", reference),
            ] {
                let mut simulation = Vec::with_capacity(6 * SAMPLES);
                let mut camera = Vec::with_capacity(6 * SAMPLES);
                for _ in 0..6 {
                    let mut session = flight_session(place);
                    for frame in 0..WARMUP + SAMPLES {
                        let start = Instant::now();
                        fly(&mut session, frame, course)?;
                        let updated = Instant::now();
                        std::hint::black_box(session.view(
                            WIDTH as f32 / HEIGHT as f32,
                            course,
                            STEP.as_secs_f32(),
                        ));
                        let viewed = Instant::now();
                        let pose = (session.quad.position_m(), session.quad.orientation_xyzw());
                        if let Some(expected) = poses.get(frame) {
                            assert_eq!(&pose, expected, "{place:?} frame {frame}");
                        } else {
                            poses.push(pose);
                        }
                        if frame >= WARMUP {
                            simulation.push(updated - start);
                            camera.push(viewed - updated);
                        }
                    }
                }
                for (name, mut samples) in [
                    ("pilot and simulation", simulation),
                    ("camera and acoustics", camera),
                ] {
                    samples.sort_unstable();
                    let n = samples.len();
                    let mean = samples.iter().sum::<Duration>().as_secs_f64() * 1e6 / n as f64;
                    let p95 = samples.get(n * 95 / 100 - 1).ok_or("Missing samples")?;
                    println!("{place:?} {method} {name} mean {mean:.2} µs, p95 {p95:?}, n={n}");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn scout_can_fly_the_complete_indoor_orbit() -> Result<(), Error> {
        let place = Place::Koket;
        let course = crate::world::TestSite::for_place(place);
        let mut settings = flight_settings(place);
        settings.choose(frottle_flight::Drone::Scout);
        let mut s = Session::new(settings);
        for frame in 0..WARMUP + SAMPLES {
            fly(&mut s, frame, course.course())?;
        }
        Ok(())
    }

    #[test]
    fn loaded_worlds_keep_the_rehearsal_line_open() -> Result<(), Error> {
        for place in crate::world::Place::ALL {
            let course = crate::world::TestSite::for_place(place);
            let mut s = flight_session(place);
            for tick in 0..WARMUP + SAMPLES {
                fly(&mut s, tick, course.course())
                    .map_err(|e| format!("{} {:?}: {e}", place.name(), s.quad.position_m()))?;
            }
        }
        Ok(())
    }

    #[test]
    fn through_the_opening_gates() -> Result<(), Error> {
        let mut s = Session::new(Settings::default());
        let obstacles = crate::world::test_obstacles();
        let mut gates = [12., 28., 44., 60.].into_iter().peekable();
        for frame in 0..WARMUP + SAMPLES {
            fly(&mut s, frame, Course::flat(&obstacles))?;
            let [x, y, z] = s.quad.position_m();
            if gates.peek().is_some_and(|gate| x >= *gate) {
                gates.next();
                assert!(y.abs() < 0.1 && (0.5..2.7).contains(&z));
                assert!((12. ..18.).contains(&s.speed()));
            }
            if frame == FPV || frame == CHASE {
                assert!(s.notice.is_none());
                assert_eq!(s.settings.profile().camera.chase, frame == CHASE);
                let view = s.view(16. / 9., Course::flat(&obstacles), STEP.as_secs_f32());
                let (gate, half_width, height) = if frame == FPV {
                    (28., 2.5, 4.)
                } else {
                    (60., 1.75, 3.)
                };
                for side in [-half_width, half_width] {
                    let top = view.vp.project_point3(Vec3::new(gate, side, height));
                    assert!(
                        top.truncate().abs().max_element() < 1. && (0. ..1.).contains(&top.z),
                        "{frame} {top:?}"
                    );
                }
            }
        }
        assert_eq!(gates.count(), 0);
        let [vx, _, _] = s.quad.velocity_mps();
        assert!(vx < -12.);
        Ok(())
    }

    #[test]
    fn bake_defaults_match_flight_and_reject_invalid_angles() -> Result<(), Error> {
        assert_eq!(
            bake_settings(&[])?,
            (Quality::Quality, StudioSettings::default())
        );
        let (quality, s) = bake_settings(&["quick".into(), "70".into(), "12".into()])?;
        assert_eq!(quality, Quality::Quick);
        assert_eq!([s.azimuth, s.elevation], [70., 12.]);
        for args in [
            ["final", "0", "0"],
            ["bad", "1", "2"],
            ["quick", "NaN", "10"],
        ] {
            assert!(bake_settings(&args.map(String::from)).is_err());
        }
        Ok(())
    }

    #[test]
    fn overrides_reject_values_outside_the_shader_modes() -> Result<(), Error> {
        assert_eq!(option("TT_TONE", None, 3, 3)?, 3);
        assert_eq!(option("TT_TONE", Some("0"), 3, 3)?, 0);
        for value in ["-1", "4", "1.5", ""] {
            assert!(option("TT_TONE", Some(value), 3, 3).is_err());
        }
        Ok(())
    }
}
