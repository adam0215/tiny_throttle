//! Explicit, offscreen verification only. The interactive loop never waits for readback.
pub(crate) mod checks;
mod fluids;
mod kitchen;
mod landscape;
pub(crate) mod listen;
pub(crate) mod locations;
mod maps;
pub(crate) mod profile;
mod reflections;
pub(super) mod review;
pub(crate) mod stability;
pub(super) mod trailer;
pub(super) mod workshop;
use crate::{
    Error,
    controls::{A, Buttons, DOWN, Y},
    host::Renderer,
    menu::{Menu, Page, Settings},
    session::Session,
};
#[cfg(test)]
use frottle_flight::Course;
use frottle_flight::Input;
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
pub(super) const PICKER_FRAMES: u64 = 84;

pub(super) fn picker_input(frame: u64) -> Buttons {
    use crate::controls::{B, LEFT, RIGHT, UP};
    let pressed = match frame {
        0 | 1 | 40 => DOWN,
        2 | 60 => A,
        59 => RIGHT,
        67 | 79 => B,
        68 => LEFT,
        75 | 80 | 81 => UP,
        _ => 0,
    };
    let orbit = if (45..55).contains(&frame) { 0.66 } else { 0. };
    Buttons {
        pressed,
        sticks: [0., 0., orbit, 0.],
        ..Default::default()
    }
}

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
        let row = Page::world_row(place);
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

fn fly<'a>(
    s: &mut Session,
    frame: usize,
    scene: impl Into<tiny_throttle::world::FlightScene<'a>>,
) -> Result<(), Error> {
    if frame == ENTER_CHASE && s.settings.place() != Place::Koket {
        s.settings.profile_mut().camera.boom = 2.;
        s.settings.profile_mut().camera.distance = 0.85;
    }
    s.update(STEP, pilot(frame, s), None, scene);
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
        "CPU lighting and materials · {} · sun {}° / {}° · {first}",
        settings.place.name(),
        settings.azimuth,
        settings.elevation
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
    tiny_throttle::readback::target(device, FORMAT, [WIDTH, HEIGHT])
}

fn still_size(preview: [u32; 2]) -> [u32; 2] {
    if std::env::var("TT_PREVIEW").as_deref() == Ok("1") {
        preview
    } else {
        [WIDTH, HEIGHT]
    }
}

fn capture_size(video: bool, benchmark: bool) -> [u32; 2] {
    if benchmark {
        [WIDTH, HEIGHT]
    } else if video {
        VIDEO
    } else {
        still_size([1280, 720])
    }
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

pub(super) fn audio_test() -> Result<(), Error> {
    let mut args = std::env::args().skip(2);
    let seconds = option("Audio duration", args.next().as_deref(), 10, 600)?;
    let stall = std::env::var("TT_AUDIO_STALL_MS").ok();
    let stall = option("TT_AUDIO_STALL_MS", stall.as_deref(), 0, 1000)?;
    if seconds == 0 || args.next().is_some() {
        return Err("Use --audio-test [1..600]".into());
    }
    frottle_workers::check_output(seconds.into(), stall.into())?;
    Ok(())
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

pub(super) fn run(benchmark: bool) -> Result<(), Error> {
    let mode = std::env::args().nth(2);
    let video = !benchmark && mode.is_some();
    let size = capture_size(video, benchmark);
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
    let fluid = mode
        .as_deref()
        .and_then(|name| fluids::Experiment::named(name, settings.place));
    let pass = match mode.as_deref() {
        None => None,
        Some(_) if fluid.is_some() => None,
        Some("motion" | "wake" | "sticks" | "reflection") if video => None,
        Some(name) => Some(landscape::Pass::named(name, settings.place)?),
    };
    if benchmark && std::env::var("TT_STREAM").as_deref() == Ok("1") {
        if pass.is_some() || std::env::var("TT_PACE").as_deref() == Ok("60") {
            return Err("TT_STREAM requires unpaced flight or a fluid experiment".into());
        }
        return profile::stream::run(settings, mode.as_deref().unwrap_or("flight"), fluid, runs);
    }
    let startup = Instant::now();
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let samples = if benchmark { SAMPLES * runs } else { 0 };
    let (mut renderer, mut world, mut bench) =
        profile::serial::Benchmark::open(&adapter, size, settings, samples)?;
    let target = tiny_throttle::readback::target(&renderer.device, FORMAT, size);
    let view = target.create_view(&Default::default());
    gpu_ready(&instance, &renderer.queue, startup);
    let fluid = fluid
        .map(|experiment| experiment.prepare(&mut world))
        .transpose()?;
    let take = landscape::Take {
        instance: &instance,
        renderer: &renderer,
        world: &world,
        target: &target,
        video,
        runs,
    };
    if let Some(pass) = pass {
        return take.fly(pass, bench);
    }
    if let (Some(mut fluid), Some(name)) = (fluid, mode.as_deref()) {
        return take.render(name, bench, |frame| fluid.view(&world, frame));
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
            fly(&mut s, frame, &world)?;
            renderer.render(&world, &mut s, &view, STEP);
            send_frame(&instance, &renderer, &target)?;
        }
        return Ok(());
    }
    if !benchmark && let Some(home) = s.menu.take() {
        for (page, path) in [
            (Page::Home, "target/blueprint.png"),
            (Page::Developer, "target/developer.png"),
            (Page::Rates, "target/rates.png"),
            (Page::Weather, "target/time-of-day.png"),
        ] {
            let menu = Menu {
                page,
                recording: s.recording.status(),
                ..Default::default()
            };
            renderer
                .hud
                .menu(&renderer.queue, menu.panel(s.settings, false))?;
            s.menu = Some(menu);
            renderer.render(&world, &mut s, &view, STEP);
            capture(&instance, &renderer, &target, path)?;
        }
        s.menu = Some(home);
    }
    let frames = if benchmark {
        WARMUP + SAMPLES
    } else {
        CHASE + 1
    };
    // Keep the same device, caches and targets hot. Replay the lead-in on
    // every lap so all measured sections cover identical camera poses.
    for step in 0..frames * runs {
        let frame = step % frames;
        if benchmark {
            bench.release(frame);
        }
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
        fly(&mut s, frame, &world)?;
        if benchmark {
            let commands = renderer.encode(&world, &mut s, &view, STEP);
            bench.submit(&instance, &renderer.queue, commands, frame >= WARMUP)?;
        } else {
            let path = match frame {
                3 => Some("target/zero.png"),
                2 => Some("target/launch.png"),
                FPV => Some("target/fpv.png"),
                CHASE => Some("target/chase.png"),
                _ => None,
            };
            if let Some(path) = path {
                renderer.render(&world, &mut s, &view, STEP);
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
            drop.update(STEP, Buttons::default(), None, &world);
        }
        if !drop.quad.crashed() {
            return Err("Expected impact during capture".into());
        }
        renderer.render(&world, &mut drop, &view, STEP);
        capture(&instance, &renderer, &target, "target/crash.png")?;
    }
    if benchmark {
        let stem = format!("target/{}-frames", settings.place.slug());
        let count = bench.save(&instance, &["target/frames", &stem])?;
        println!(
            "{count} completed offscreen frames at {WIDTH}x{HEIGHT}, serial GPU completion. Run cargo lab budget target/frames.json"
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
    frottle_workers::write_capture(path, target.width(), target.height(), &rgba)?;
    println!("{path}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_never_changes_benchmark_or_video_dimensions() {
        assert_eq!(capture_size(false, true), [2560, 1440]);
        assert_eq!(capture_size(true, false), [1920, 1080]);
    }

    #[test]
    fn picker_preview_returns_home_without_committing_the_aircraft() {
        use frottle_flight::Drone;
        let mut s = Session::new(Settings::default());
        for i in 0..PICKER_FRAMES {
            assert!(s.update(WINDOW_STEP, picker_input(i), None, Course::default()));
            if i == 42 {
                assert_eq!(
                    s.menu.as_ref().and_then(|m| m.preview(&s.settings)),
                    Some(Drone::Whoop)
                );
            }
            if i == 63 {
                assert!(s.menu.as_ref().is_some_and(|m| m.page == Page::Parameters));
            }
        }
        assert!(
            s.menu
                .as_ref()
                .is_some_and(|m| m.page == Page::Home && m.selected == 0)
        );
        assert_eq!(s.quad.drone(), Drone::Freestyle);
        assert_eq!(s.quad.elapsed_s(), 0.);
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

    // Each observation feeds the pilot's next command. Keep the 22 input,
    // motion and motor channels from Blood 9d424b5 separate from the
    // acoustic survey, which includes reflections off the new stone.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn closed_loop_flights_match_the_recorded_motion_and_acoustics() -> Result<(), Error> {
        for (place, motion, expected) in [
            (Place::Blueprint, 0x76399079, 0x1ee43eda),
            (Place::Varvet, 0x23fea4d2, 0xdef44ecc),
            (Place::Appelbacken, 0x3db50abe, 0xa3708aae),
            (Place::Skaret, 0x27756fda, 0xdd45e4ca),
            (Place::Koket, 0x871a853f, 0xc56bbd51),
        ] {
            let site = crate::world::TestSite::for_place(place);
            let mut s = flight_session(place);
            let mut crc = crc32fast::Hasher::new();
            let mut pilot_crc = crc32fast::Hasher::new();
            let mut count = 0;
            for frame in 0..WARMUP + SAMPLES {
                let input = pilot(frame, &s).input;
                fly(&mut s, frame, site.course())?;
                s.view(16. / 9., site.course(), STEP.as_secs_f32());
                let q = &s.quad;
                let channels = std::iter::once(input.throttle)
                    .chain(input.axes)
                    .chain(q.rpm())
                    .chain(q.position_m())
                    .chain(q.velocity_mps())
                    .chain(q.orientation_xyzw())
                    .chain(q.motor_load())
                    .inspect(|value| pilot_crc.update(&value.to_le_bytes()));
                for value in channels.chain(s.audio_mix().monitor()) {
                    crc.update(&value.to_le_bytes());
                    count += 1;
                }
            }
            assert_eq!(count, 660 * 84);
            assert_eq!(pilot_crc.finalize(), motion, "{place:?}");
            assert_eq!(crc.finalize(), expected, "{place:?}");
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
