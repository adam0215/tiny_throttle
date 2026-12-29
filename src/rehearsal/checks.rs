//! The CLI and opt-in tests exercise the same Metal paths and tolerances.
use super::*;
use tiny_throttle::readback::{check_image, verify};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Check {
    All,
    Reflection,
    Wake,
    Maps,
    Daylight,
    Hud,
    Switch,
    Alignment,
    Lab,
}

impl Check {
    fn parse(name: &str) -> Result<Self, Error> {
        Ok(match name {
            "all" => Self::All,
            "reflection" => Self::Reflection,
            "wake" => Self::Wake,
            "maps" => Self::Maps,
            "daylight" => Self::Daylight,
            "hud" => Self::Hud,
            "switch" => Self::Switch,
            "alignment" => Self::Alignment,
            "lab" => Self::Lab,
            _ => {
                return Err(
                    format!("Unknown view check {name:?}. Run tiny_throttle --help.").into(),
                );
            }
        })
    }

    fn accepts(self, place: Place) -> bool {
        match self {
            Self::Reflection => true,
            Self::Wake | Self::Maps => place != Place::Blueprint,
            Self::Daylight => place == Place::Skaret,
            Self::Hud => place == Place::Koket,
            Self::Alignment => place.has_water(),
            Self::Lab => place == Place::Blueprint,
            Self::Switch | Self::All => false,
        }
    }
}

struct Request<'a> {
    selected: Check,
    place: Option<Place>,
    camera: Option<&'a str>,
}

impl<'a> Request<'a> {
    fn parse(args: &'a [String]) -> Result<Self, Error> {
        let selected = Check::parse(args.first().map_or("all", String::as_str))?;
        let camera = args.get(2).map(String::as_str);
        if args.len() > 3 || camera.is_some_and(|s| selected != Check::Maps || s.is_empty()) {
            return Err("To repeat one camera, use --check-views maps WORLD SHOT".into());
        }
        let place = args
            .get(1)
            .map(|name| Place::named(name).ok_or_else(|| format!("Unknown world {name:?}")))
            .transpose()?;
        if let Some(place) = place {
            if selected == Check::Switch {
                return Err("The switch check visits all locations".into());
            }
            if selected != Check::All && !selected.accepts(place) {
                return Err(format!("No {selected:?} checks in {}", place.name()).into());
            }
        }
        Ok(Self {
            selected,
            place,
            camera,
        })
    }
}

pub(crate) fn run() -> Result<(), Error> {
    use Check::*;
    let args: Vec<_> = std::env::args().skip(2).collect();
    let request = Request::parse(&args)?;
    for place in Place::ALL {
        if request.place.is_some_and(|p| p != place) {
            continue;
        }
        for kind in [Reflection, Wake, Maps, Daylight, Hud, Alignment, Lab] {
            if !kind.accepts(place) || (request.selected != All && request.selected != kind) {
                continue;
            }
            eprintln!("{} · {kind:?}", place.name());
            match kind {
                Reflection => reflections::run(place)?,
                Wake => stability::airflow::run(place)?,
                Maps => maps::run(place, request.camera)?,
                Daylight => daylight_changes_in_place_and_returns_to_the_same_view()?,
                Hud => shared_hud_pass_matches_the_profiler_with_and_without_instruments()?,
                Alignment => tiny_throttle::world::check_alignment(Some(place))?,
                Lab => tiny_throttle::world::capture_lab()?,
                All | Switch => {}
            }
        }
    }
    if request.place.is_none() && matches!(request.selected, All | Switch) {
        eprintln!("All locations · Switch");
        menu_changes_worlds_on_one_device_without_advancing_during_loading()?;
    }
    Ok(())
}

#[test]
fn view_checks_reject_mismatched_cameras_and_worlds_before_opening_metal() {
    let valid = |words: &str| {
        Request::parse(
            &words
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
        .is_ok()
    };
    for input in [
        "",
        "all",
        "reflection blueprint",
        "alignment skaret",
        "switch",
        "hud koket",
        "maps koket island",
    ] {
        assert!(valid(input), "{input}");
    }
    for input in [
        "wake blueprint",
        "maps blueprint",
        "reflection missing",
        "switch skaret",
        "hud koket island",
        "lab varvet",
        "alignment koket",
        "wakes",
        "maps koket island extra",
    ] {
        assert!(!valid(input), "{input}");
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
struct Difference {
    peak: u8,
    at: usize,
    outside: usize,
}

fn difference(reference: &[u8], actual: &[u8], tolerance: u8) -> Difference {
    assert_eq!(reference.len(), actual.len());
    let mut delta = Difference::default();
    for (at, (left, right)) in reference.iter().zip(actual).enumerate() {
        let d = left.abs_diff(*right);
        if d > delta.peak {
            delta.peak = d;
            delta.at = at;
        }
        delta.outside += usize::from(d > tolerance);
    }
    delta
}

pub(super) fn compare(
    reference: &[u8],
    actual: &[u8],
    name: &str,
    tolerance: u8,
) -> Result<u8, Error> {
    if reference == actual {
        return Ok(0);
    }
    let Difference { peak, at, outside } = difference(reference, actual, tolerance);
    if outside == 0 {
        return Ok(peak);
    }
    let pixel = at / 4;
    let (x, y) = (pixel % WIDTH as usize, pixel / WIDTH as usize);
    let channel = at % 4;
    for (kind, frame) in [("reference", reference), ("actual", actual)] {
        check_image(&format!("target/{name}-{kind}.png"), WIDTH, HEIGHT, frame)?;
    }
    Err(format!(
        "{name} changed {outside} channels beyond tolerance {tolerance}. Peak {peak} at ({x}, {y}), channel {channel}"
    ).into())
}

#[test]
fn report_first_largest_difference_in_either_direction() {
    let a = [0, 5, 6, 255, 0, 42, 0, 255];
    let b = [0, 6, 8, 255, 0, 32, 0, 255];
    assert_eq!(
        difference(&a, &b, 1),
        Difference {
            peak: 10,
            at: 5,
            outside: 2
        }
    );
    assert_eq!(difference(&b, &a, 1), difference(&a, &b, 1));
    assert_eq!(difference(&a, &b, 0).outside, 3);
    assert_eq!(difference(&a, &a, 0), Difference::default());
}

#[cfg_attr(test, test, ignore = "requires Metal")]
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
                .0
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
        verify(
            errors == 0,
            format!("HUD compositing changed in {errors} pixels with instruments {enabled}"),
        )?;
        if let Some(empty) = &bare {
            verify(
                combined.iter().zip(empty).filter(|(a, b)| a != b).count() > 1000,
                "Instruments were not drawn",
            )?;
        } else {
            bare = Some(combined);
        }
    }
    Ok(())
}

#[cfg_attr(test, test, ignore = "requires Metal")]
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
        verify(
            world.time() == Some(time),
            "The clock did not reach the requested hour",
        )?;
        let image = render(&world, &camera)?;
        eprintln!(
            "{hour} h, preview {preview_time:?}, submit {submit:?}, complete {:?}, green {}",
            start.elapsed(),
            mean(&image)
        );
        verify(
            mean(&preview).abs_diff(mean(&image)) < 14,
            "Clock preview and final exposure differ",
        )?;
        if hour == 0. {
            verify(
                mean(&image) > 5 && mean(&image) < mean(&day) * 3 / 4,
                "Midnight exposure is outside the expected range",
            )?;
            verify(
                image
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|[r, g, b, _]| *r > 190 && r > g && g > b),
                "Missing warm lamps at midnight",
            )?;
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
            check_image("target/skaret-moon.png", WIDTH, HEIGHT, &sky)?;
            verify(
                sky.get(start).is_some_and(|&r| r > 170),
                "Missing lunar disc",
            )?;
        }
        if time == TimeOfDay::AFTERNOON {
            verify(day == image, "Repeated hour changed the image")?;
        }
        check_image(&format!("target/skaret-{hour}.png"), WIDTH, HEIGHT, &image)?;
    }
    Ok(())
}

#[cfg_attr(test, test, ignore = "requires Metal and Rune")]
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
        verify(
            session.update(Duration::ZERO, press, None, world.course()),
            "Workshop entry closed the session",
        )?;
        if let Some(menu) = &session.menu {
            if key == A {
                verify(menu.page.in_workshop(), "Missing workshop page")?;
            }
            r.hud
                .menu(&r.queue, menu.panel(session.settings, session.started))?;
        }
        r.render(&world, &mut session, &view, WINDOW_STEP);
    }
    verify(session.menu.is_none(), "Could not leave the workshop")?;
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
            verify(
                session.update(Duration::ZERO, input, None, world.course()),
                "World selection closed the session",
            )?;
        }
        verify(session.menu.is_none(), "The world menu did not close")?;
        verify(session.settings.place() == place, "Wrong world selected")?;
        drop(world);

        let loading = r.depart(session.settings)?;
        session.note([WIDTH, HEIGHT], || crate::notes::Scene::Loading);
        r.loading(&view, Duration::ZERO, &session);
        let first = tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &surface)?;
        verify(
            first
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[0] > 220)
                .count()
                > 200,
            "Missing loading indicator",
        )?;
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
        verify(
            (10..500).contains(&changed),
            format!("Only the dots should move during loading, {changed} pixels changed"),
        )?;
        world = loading.finish();
        verify(
            world.time() == Some(session.settings.time()),
            "The clock changed during loading",
        )?;
        verify(world.place() == place, "Wrong world loaded")?;
        verify(
            session.recording.active() == recording,
            "Recording changed during loading",
        )?;
        verify(session.menu.is_some(), "Pause was lost during loading")?;
        verify(
            session.quad.elapsed_s() == 0.,
            "Flight advanced during loading",
        )?;
        let resume = Buttons {
            pressed: A,
            ..Default::default()
        };
        verify(
            session.update(Duration::ZERO, resume, None, world.course()),
            "Resuming closed the session",
        )?;
        let chase = session.settings.profile().camera.chase;
        for frame in 0..180 {
            let input = window_input(frame, false, place, None);
            verify(
                session.update(WINDOW_STEP, input, None, world.course()),
                "The session closed in flight",
            )?;
            if matches!(frame, 0 | 37 | 38 | 179) {
                r.render(&world, &mut session, &view, WINDOW_STEP);
            }
        }
        verify(
            session.height > 1.,
            format!("Failed to take off in {place:?}"),
        )?;
        verify(!session.quad.crashed(), "The world switch caused a crash")?;
        verify(
            session.settings.profile().camera.chase != chase,
            "The camera did not switch in flight",
        )?;
        instance.poll_all(true);
    }
    Ok(())
}
