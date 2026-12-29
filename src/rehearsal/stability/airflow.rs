//! Keep the camera and clock fixed. Isolate rotor loading and the travelling wind field.
use super::{Error, FORMAT, HEIGHT, Mat4, Place, Renderer, Vec3, WIDTH, locations, target};
use crate::rehearsal::checks::compare;
use tiny_throttle::readback::{check_image, verify};
use tiny_throttle::world::passes;

fn changes<'a>(a: &'a [u8], b: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    a.as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .enumerate()
        .filter_map(|(i, (l, r))| (l != r).then_some(i))
}

#[test]
#[ignore = "requires Metal"]
fn rotor_wake_tracks_the_receiver_and_stops_out_of_reach() -> Result<(), Error> {
    for (place, name) in [(Place::Appelbacken, "grass"), (Place::Skaret, "splash")] {
        receiver(place, name)?;
    }
    Ok(())
}

fn receiver(place: Place, name: &'static str) -> Result<(), Error> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (r, mut world) = Renderer::offscreen(&adapter, FORMAT, [WIDTH, HEIGHT], place.lighting())?;
    // Omit both the airframe and its shadow pass to isolate the receiver.
    world.set_profile_mask(passes::SCENERY);
    let texture = target(&r.device);
    let view = texture.create_view(&Default::default());
    let shot = *place
        .shots()
        .iter()
        .find(|shot| shot.0 == name)
        .ok_or("missing view")?;
    let mut point = Vec3::from_array(shot.2);
    if place == Place::Appelbacken {
        point = Vec3::new(-125.4, 57.1, 0.);
        let terrain = world.course().terrain.ok_or("missing meadow")?;
        point.z = terrain.sample(point.x, point.y).0;
    }
    // Frame the entire footprint plus unperturbed ground on both sides.
    // The named splash view is otherwise so tight that the footprint fills it.
    let eye = point + Vec3::new(-2.2, -1.6, 3.5);
    let view_at = |at: Vec3, height, rpm, attitude, wind| -> Result<Vec<u8>, Error> {
        let scene = (name, (eye + (at - point)).to_array(), at.to_array(), 0.91);
        let mut camera = locations::camera(scene, 4.);
        camera.body = Mat4::from_translation(at + Vec3::Z * height) * attitude;
        camera.rpm = [rpm; 4];
        camera.wind = wind;
        let mut encoder = r.device.create_command_encoder(&Default::default());
        world.draw(&r.queue, &mut encoder, &view, &camera);
        r.queue.submit([encoder.finish()]);
        tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &texture)
    };
    let render = |height, rpm| view_at(point, height, rpm, Mat4::IDENTITY, [0.; 2]);
    let changed = |a: &[u8], b: &[u8]| changes(a, b).count();
    let idle = render(0.35, 0.)?;
    let wake = render(0.35, 24_000.)?;
    let pixels = changed(&idle, &wake);
    eprintln!("{} · {pixels} pixels responding to downwash", place.name());
    verify(
        (20..(WIDTH * HEIGHT / 3) as usize).contains(&pixels),
        format!("Unexpected rotor footprint in {place:?} ({pixels} pixels)"),
    )?;
    verify(
        changed(&wake, &render(0.35, 24_000.)?) == 0,
        "Wake moved between identical poses",
    )?;
    verify(
        changed(&idle, &render(0.35, 0.)?) == 0,
        "Idle rotor wash left a mark",
    )?;
    if place == Place::Appelbacken {
        // At two metres over this patch the thrust now reaches an
        // overhanging bough. Keep the original open-ground control on
        // the field margin apart from the two neighbouring orchard rows.
        let mut open = Vec3::new(-127.4, 51.11, 0.);
        let terrain = world.course().terrain.ok_or("missing field")?;
        open.z = terrain.sample(open.x, open.y).0;
        let grass = |height, rpm| view_at(open, height, rpm, Mat4::IDENTITY, [0.; 2]);
        verify(
            changed(&grass(0.35, 0.)?, &grass(0.35, 24_000.)?) > 20,
            "Low wash did not reach the grass",
        )?;
        verify(
            changed(&grass(2., 0.)?, &grass(2., 24_000.)?) == 0,
            "Grass bent above rotor reach",
        )?;
        verify(
            changed(&render(2., 0.)?, &render(2., 24_000.)?) > 20,
            "No visible tree movement",
        )?;
        verify(
            changed(&render(8., 0.)?, &render(8., 24_000.)?) == 0,
            "Trees bent above rotor reach",
        )?;
        let gust = |speed| view_at(point, 0.35, 0., Mat4::IDENTITY, [speed, 0.]);
        let east = gust(7.)?;
        let west = gust(-7.)?;
        verify(changed(&east, &idle) > 500, "Grass did not respond to wind")?;
        verify(
            changed(&east, &west) > 500,
            "Reversing the wind did not move the grass",
        )?;
        verify(
            changed(&east, &gust(7.)?) == 0,
            "Repeating the gust changed the grass",
        )?;
    }

    // Roll about the sightline's horizontal projection. The thrust tilts
    // right under a positive roll, so the wake must move to screen left.
    if place == Place::Skaret {
        verify(
            changed(&render(2., 0.)?, &render(2., 24_000.)?) == 0,
            "Wash reached the water from too high",
        )?;
        let axis = (point - eye).with_z(0.).normalize();
        let centroid = |roll| -> Result<f32, Error> {
            let tilt = Mat4::from_axis_angle(axis, roll);
            let image = view_at(point, 0.35, 24_000., tilt, [0.; 2])?;
            let mut sum = 0_u64;
            let mut count = 0_u32;
            for i in changes(&idle, &image) {
                sum += (i % WIDTH as usize) as u64;
                count += 1;
            }
            Ok(sum as f32 / count.max(1) as f32)
        };
        let left = centroid(0.73)?;
        let right = centroid(-0.73)?;
        verify(
            left > 0. && right - left > WIDTH as f32 * 0.04,
            "The water footprint failed to move with the aircraft",
        )?;
        let east = view_at(point, 2., 0., Mat4::IDENTITY, [7., 0.])?;
        let west = view_at(point, 2., 0., Mat4::IDENTITY, [-7., 0.])?;
        verify(
            changed(&east, &west) > 500,
            "Water did not respond to reversed wind",
        )?;
    }
    Ok(())
}

#[cfg_attr(test, test, ignore = "requires Metal")]
fn rotor_wake_bends_the_lilacs_but_leaves_the_vase_rooted() -> Result<(), Error> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let mut lighting = Place::Koket.lighting();
    lighting.bloom = 0.;
    let (r, mut world) = Renderer::offscreen(&adapter, FORMAT, [WIDTH, HEIGHT], lighting)?;
    // Hide the aircraft, its shadow, and displaced dust. This level camera
    // keeps the vase foot and water in the bottom third of the frame.
    world.set_profile_mask(passes::SCENERY | passes::OMIT_DRIFT);
    let texture = target(&r.device);
    let view = texture.create_view(&Default::default());
    let shot = ("lilac", [1.29, -1.02, 1.18], [1.29, 0.164, 1.18], 0.68);
    let render = |z, rpm| -> Result<Vec<u8>, Error> {
        let mut camera = locations::camera(shot, 4.);
        camera.drone = frottle_flight::Drone::Whoop;
        camera.body = Mat4::from_translation(Vec3::new(1.29, 0.164, z));
        camera.rpm = [rpm; 4];
        let mut encoder = r.device.create_command_encoder(&Default::default());
        world.draw(&r.queue, &mut encoder, &view, &camera);
        r.queue.submit([encoder.finish()]);
        tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &texture)
    };
    let idle = render(1.526, 0.)?;
    let wake = render(1.526, 64_000.)?;
    let displaced = changes(&idle, &wake).count();
    let pot = (WIDTH * HEIGHT * 2 / 3) as usize;
    eprintln!("Köket · {displaced} pixels of lilacs reacting to a Whoop");
    verify(displaced > 140, "The lilacs did not bend")?;
    verify(
        changes(&idle, &wake).all(|p| p < pot),
        "Rotor wash moved the vase",
    )?;
    verify(
        changes(&wake, &render(1.526, 64_000.)?).count() == 0,
        "Repeating the wash changed the lilacs",
    )?;
    verify(
        changes(&idle, &render(2., 64_000.)?).count() == 0,
        "The lilacs moved above rotor reach",
    )?;
    verify(
        changes(&idle, &render(1.526, 0.)?).count() == 0,
        "The lilacs did not return to rest",
    )?;
    check_image("target/koket-lilac.png", WIDTH, HEIGHT, &wake)?;
    Ok(())
}

#[test]
#[ignore = "requires Metal"]
fn rotor_wake_lifts_loose_material_and_rewinds() -> Result<(), Error> {
    for place in [
        Place::Koket,
        Place::Appelbacken,
        Place::Varvet,
        Place::Skaret,
    ] {
        loose(place, 1)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires Metal"]
fn rotor_wake_does_not_flicker_over_a_paused_skerry() -> Result<(), Error> {
    loose(Place::Skaret, 120)
}

fn loose(place: Place, repeats: usize) -> Result<(), Error> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (r, mut world) = Renderer::offscreen(&adapter, FORMAT, [WIDTH, HEIGHT], place.lighting())?;
    let texture = target(&r.device);
    let view = texture.create_view(&Default::default());
    let (mut camera, speed) = locations::wake(place)?;
    let mut draw = |world: &crate::world::World, n: u16| {
        camera.time = (f32::from(n) + 0.01) / 60.;
        camera.rpm = [if n < 12 { 0. } else { speed }; 4];
        let mut encoder = r.device.create_command_encoder(&Default::default());
        world.draw(&r.queue, &mut encoder, &view, &camera);
        r.queue.submit([encoder.finish()]);
    };
    let read = || tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &texture);
    let sample = if place == Place::Appelbacken { 26 } else { 50 };
    for n in 0..=sample {
        draw(&world, n);
    }
    let current = read()?;
    let name = format!("{}-wake", place.slug());
    check_image(&format!("target/{name}.png"), WIDTH, HEIGHT, &current)?;
    for i in 0..repeats {
        draw(&world, sample);
        compare(&current, &read()?, &format!("{name}-pause-{i}"), 0)?;
    }
    // Keep only receivers for comparison. Propeller phase deliberately
    // belongs to the viewer and is independent of the particle history.
    world.set_profile_mask(passes::SCENERY);
    draw(&world, sample);
    let disturbed = read()?;
    draw(&world, sample + 8);
    draw(&world, sample);
    compare(&disturbed, &read()?, &format!("{name}-rewind"), 0)?;
    // Keep the entire moving surface in both sides of the particle
    // comparison. The pressure wave travels well beyond the spray.
    world.set_profile_mask(passes::SCENERY | passes::OMIT_DRIFT);
    draw(&world, sample);
    let surface = read()?;
    let pixels = changes(&disturbed, &surface).count();
    eprintln!("{} · {pixels} pixels of displaced material", place.name());
    verify(
        (140..(WIDTH * HEIGHT / 3) as usize).contains(&pixels),
        format!("Unexpected number of airborne pixels in {place:?} ({pixels})"),
    )?;

    // Isolate the wave, then seek through zero and a long gap. Neither
    // a stale plume nor a residual wave should remain at the same pose.
    world.set_profile_mask(passes::SCENERY | passes::OMIT_DRIFT | passes::OMIT_WAKE);
    draw(&world, sample);
    let empty = read()?;
    let waves = changes(&surface, &empty).count();
    eprintln!("{} · {waves} pixels of propagated waves", place.name());
    if place == Place::Skaret {
        verify(waves > 10_000, "Low hover failed to disturb the water")?;
        // The jet can never displace the sky above the jetty.
        verify(
            changes(&surface, &empty).all(|i| i >= WIDTH as usize * 32),
            "Water displacement reached the sky",
        )?;
    } else {
        verify(
            waves == 0,
            format!("Unexpected wave displacement in {place:?}"),
        )?;
    }
    world.set_profile_mask(passes::SCENERY);
    draw(&world, 0);
    draw(&world, sample);
    compare(&empty, &read()?, &format!("{name}-reset"), 0)?;
    Ok(())
}

#[cfg_attr(test, test, ignore = "requires Metal")]
fn rotor_wake_leaves_the_quay_and_puddles_intact() -> Result<(), Error> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (r, mut world) =
        Renderer::offscreen(&adapter, FORMAT, [WIDTH, HEIGHT], Place::Varvet.lighting())?;
    let texture = target(&r.device);
    let view = texture.create_view(&Default::default());
    let read = || tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &texture);

    for (x, y, name) in [(-91., -4., "launch"), (-27.4, 13.8, "puddle")] {
        let ground = Vec3::new(x, y, 7.);
        let eye = ground + Vec3::new(-1.52, 0., 0.71);
        let mut camera = locations::camera((name, eye.into(), ground.into(), 0.92), 0.);
        camera.body = Mat4::from_translation(ground + Vec3::Z * 0.21);
        camera.rpm = [16_000.; 4];

        // Build up the same downwash as a sustained hover. Both frames
        // include the aircraft, its cast shadow and its reflection.
        let mut draw = |mask, time| {
            world.set_profile_mask(mask);
            camera.time = time;
            let mut encoder = r.device.create_command_encoder(&Default::default());
            world.draw(&r.queue, &mut encoder, &view, &camera);
            r.queue.submit([encoder.finish()]);
        };
        for i in 0..=4u16 {
            draw(passes::FULL, f32::from(i) * 0.1);
        }
        let hover = read()?;
        draw(passes::FULL | passes::OMIT_DRIFT, 0.4);
        let bare = read()?;
        check_image(&format!("target/quay-{name}.png"), WIDTH, HEIGHT, &hover)?;
        check_image(
            &format!("target/quay-{name}-control.png"),
            WIDTH,
            HEIGHT,
            &bare,
        )?;

        // Aim directly beneath the aircraft. Dust can cover up to a third
        // of the central 21% × 19% window. A circular stain filled most of it.
        let mut changed = 0;
        for (i, (a, b)) in
            (0u32..).zip(hover.as_chunks::<4>().0.iter().zip(bare.as_chunks::<4>().0))
        {
            if (i % WIDTH).abs_diff(WIDTH / 2) * 200 < WIDTH * 21
                && (i / WIDTH).abs_diff(HEIGHT / 2) * 200 < HEIGHT * 19
                && a.iter().zip(b).any(|(l, r)| l.abs_diff(*r) >= 3)
            {
                changed += 1;
            }
        }
        eprintln!("Quay {name} · {changed} pixels");
        verify(
            changed < WIDTH * HEIGHT / 75,
            "Rotor wash paints a disc on the quay",
        )?;
    }
    Ok(())
}

pub(crate) fn run(place: Place) -> Result<(), Error> {
    match place {
        Place::Varvet => rotor_wake_leaves_the_quay_and_puddles_intact()?,
        Place::Koket => rotor_wake_bends_the_lilacs_but_leaves_the_vase_rooted()?,
        Place::Appelbacken => receiver(place, "grass")?,
        Place::Skaret => receiver(place, "splash")?,
        Place::Blueprint => return Err("No loose material on the runway".into()),
    }
    loose(place, 1)
}
