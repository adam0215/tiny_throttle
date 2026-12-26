//! Compare the moving airframe with an identical frame containing the same
//! cast shadow, water displacement, rotor wash and foreground geometry.
use super::{Error, FORMAT, HEIGHT, Place, Renderer, WIDTH, locations, target};
use frottle_flight::Drone;
use glam::{Mat4, Vec3};
use tiny_throttle::world::{View, World, passes};

fn check(place: Place, shots: &[(View, Vec3, &str)]) -> Result<(), Error> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (r, mut world) = Renderer::offscreen(&adapter, FORMAT, [WIDTH, HEIGHT], place.lighting())?;
    let surface = target(&r.device);
    let view = surface.create_view(&Default::default());
    let render = |world: &World, camera: &View| {
        let mut encoder = r.device.create_command_encoder(&Default::default());
        world.draw(&r.queue, &mut encoder, &view, camera);
        r.queue.submit([encoder.finish()]);
        tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &surface)
    };
    for (camera, image, name) in shots {
        world.set_profile_mask(passes::FULL);
        let full = render(&world, camera)?;
        let ndc = camera.vp.project_point3(*image);
        let path = format!("target/{}-reflection-{name}.png", place.slug());
        frottle_workers::write_capture(&path, WIDTH, HEIGHT, &full)?;
        world.set_profile_mask(passes::FULL | passes::OMIT_AIRFRAME_REFLECTION);
        let bare = render(&world, camera)?;
        let control = format!("target/{}-reflection-{name}-control.png", place.slug());
        frottle_workers::write_capture(&control, WIDTH, HEIGHT, &bare)?;
        let mut changed = 0;
        let pixels = full.as_chunks::<4>().0.iter().zip(bare.as_chunks::<4>().0);
        for (index, (a, b)) in (0u32..).zip(pixels) {
            let x = 2. * (index % WIDTH) as f32 / WIDTH as f32 - 1.;
            let y = 1. - 2. * (index / WIDTH) as f32 / HEIGHT as f32;
            if (x - ndc.x).abs() < 0.21
                && (y - ndc.y).abs() < 0.19
                && a.iter().zip(b).any(|(l, r)| l.abs_diff(*r) >= 8)
            {
                changed += 1;
            }
        }
        eprintln!("{name} · {changed} reflected pixels at {ndc:?}");
        assert!(changed > 500, "aircraft missing from {path}");
    }
    Ok(())
}

#[test]
#[ignore = "requires Metal"]
fn early_maps_match_a_single_submission() -> Result<(), Error> {
    check_maps(Place::Skaret, ["boardwalk", "street", "tide"])?;
    check_maps(Place::Varvet, ["quay", "hall", "splash"])?;
    check_maps(Place::Appelbacken, ["orchard", "canopy", "stream"])?;
    check_maps(Place::Koket, ["joinery", "island", "book"])
}

fn check_maps(place: Place, shots: [&str; 3]) -> Result<(), Error> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (r, world) = Renderer::offscreen(&adapter, FORMAT, [WIDTH, HEIGHT], place.lighting())?;
    let surface = target(&r.device);
    let view = surface.create_view(&Default::default());
    let read = || tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &surface);

    for name in shots {
        let camera = locations::camera(locations::shot(place, name)?, 1.);
        let mut single = r.device.create_command_encoder(&Default::default());
        world.draw(&r.queue, &mut single, &view, &camera);
        r.queue.submit([single.finish()]);
        let reference = read()?;

        let mut sent = false;
        let mut split = r.device.create_command_encoder(&Default::default());
        drop(
            world.draw_flight(&r.queue, &mut split, &view, &camera, |maps| {
                sent = true;
                r.submit_maps(maps);
            }),
        );
        assert!(sent);
        r.queue.submit([split.finish()]);
        let pixels = read()?;
        let delta = pixels
            .iter()
            .zip(reference)
            .map(|(a, b)| a.abs_diff(b))
            .max();
        eprintln!("{name} · maximum channel difference {delta:?}");
        assert!(matches!(delta, Some(0..=1)), "changed pixels in {name}");
    }
    Ok(())
}

#[test]
#[ignore = "requires Metal"]
fn reflected_airframe_moves_below_the_waterline() -> Result<(), Error> {
    let shots = [(-0.25, 0., "idle"), (0.25, 22_000., "hover")].map(|(shift, speed, name)| {
        let mut camera = locations::camera(
            ("reflection", [-60.26, -9.75, 0.34], [-59., -9., 0.02], 0.67),
            0.,
        );
        let at = Vec3::new(-59., -9. + shift, 0.209);
        camera.body = Mat4::from_translation(at) * Mat4::from_rotation_z(2.7);
        camera.rpm = [speed; 4];
        (camera, at.with_z(-at.z), name)
    });
    check(Place::Skaret, &shots)
}

#[test]
#[ignore = "requires Metal"]
fn the_shaded_stream_bank_does_not_reflect_a_strip_of_sky() -> Result<(), Error> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let place = Place::Appelbacken;
    let light = place.lighting().at_time(super::TimeOfDay::AFTERNOON);
    let [width, height] = super::VIDEO;
    let (r, world) = Renderer::offscreen(&adapter, FORMAT, super::VIDEO, light)?;
    let surface = tiny_throttle::readback::target(&r.device, super::FORMAT, [width, height]);
    let view = surface.create_view(&Default::default());
    let mut encoder = r.device.create_command_encoder(&Default::default());
    world.draw(
        &r.queue,
        &mut encoder,
        &view,
        &locations::reflection(place, 2.)?,
    );
    r.queue.submit([encoder.finish()]);
    let pixels = tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &surface)?;

    // Frame 140 of the reflection pass. The eastern bank fills the upper
    // right third and hides the sky. A coarse reflected riverbed exposed
    // bright blue behind 4% of this area. Allow small specular glints.
    let mut sky = 0;
    let rows = height / 7..height * 2 / 5;
    let columns = width * 2 / 3..width;
    for (i, &[red, green, blue, _]) in (0u32..).zip(pixels.as_chunks::<4>().0) {
        if rows.contains(&(i / width))
            && columns.contains(&(i % width))
            && red > 120
            && green > red
            && blue > red.saturating_add(16)
        {
            sky += 1;
        }
    }
    let area = rows.len() * columns.len();
    eprintln!("Eastern bank · {sky} of {area} pixels");
    assert!(sky * 400 < area, "sky visible under the river bank");
    Ok(())
}

#[test]
#[ignore = "requires Metal"]
fn reflected_airframe_survives_the_stream_current_and_prop_wash() -> Result<(), Error> {
    let path = tiny_throttle::world::orchard_line("willows").ok_or("Missing stream pass")?;
    let shots = [(-25., "south"), (42., "north")].map(|(y, name)| {
        let centre = |at: f32| path((53. + at) / 98.);
        let eye = centre(y - 1.42).with_z(10.29);
        let at = centre(y).with_z(10.216);
        let mut camera =
            locations::camera(("stream", eye.into(), at.with_z(10.027).into(), 0.825), 4.);
        camera.body = Mat4::from_translation(at)
            * Mat4::from_rotation_z(1.56)
            * Mat4::from_rotation_y(0.04)
            * Mat4::from_rotation_x(0.04);
        camera.rpm = [17_800.; 4];
        (camera, at.with_z(20. - at.z), name)
    });
    check(Place::Appelbacken, &shots)
}

#[test]
#[ignore = "requires Metal"]
fn reflected_airframe_uses_the_quay_height_above_the_harbour() -> Result<(), Error> {
    // Both planes share the same atlas. A 7 m error puts the aircraft
    // completely outside these puddles even while the sky is correct.
    let shots = [([-27.4, 13.8], "rails"), ([-36.6, -11.], "road")].map(|([x, y], name)| {
        let at = Vec3::new(x + 0.816, y + 0.31, 7.219);
        let mut camera = locations::camera(
            (
                "quay",
                [x - 0.89, y - 0.335, 7.24],
                [x + 0.83, y + 0.317, 7.005],
                0.698,
            ),
            4.,
        );
        camera.body = Mat4::from_translation(at)
            * Mat4::from_rotation_z(2.4)
            * Mat4::from_rotation_y(0.052)
            * Mat4::from_rotation_x(-0.026);
        camera.rpm = [16_000.; 4];
        (camera, at.with_z(14. - at.z), name)
    });
    check(Place::Varvet, &shots)
}

#[test]
#[ignore = "requires Metal"]
fn reflected_airframe_survives_the_clear_runway_coat() -> Result<(), Error> {
    let at = Vec3::new(2.477, 1.131, 0.161);
    let image = at.with_z(-at.z);
    let mut camera = locations::camera(("apron", [1.272, 1.121, 0.194], image.into(), 0.616), 4.);
    camera.body = Mat4::from_translation(at) * Mat4::from_rotation_z(2.696);
    camera.rpm = [15_000.; 4];
    check(Place::Blueprint, &[(camera, image, "apron")])
}

#[test]
#[ignore = "requires Metal"]
fn reflected_airframe_crosses_the_polished_stone_on_the_island() -> Result<(), Error> {
    let at = Vec3::new(1.588, -0.17, 0.975);
    let image = at.with_z(2. * 0.925 - at.z);
    let mut camera = locations::camera(("stone", [0.85, -0.16, 0.986], image.into(), 0.40), 4.);
    camera.drone = Drone::Scout;
    camera.body = Mat4::from_translation(at)
        * Mat4::from_rotation_z(2.21)
        * Mat4::from_rotation_y(0.078)
        * Mat4::from_rotation_x(0.029);
    camera.rpm = [14_000.; 4];
    check(Place::Koket, &[(camera, image, "stone")])
}

#[test]
#[ignore = "requires Metal"]
fn reflected_airframe_is_visible_from_the_front_camera_in_the_oven_door() -> Result<(), Error> {
    let shots = [Drone::Whoop, Drone::Scout].map(|drone| {
        let at = Vec3::new(0.595, 2.47, 0.95);
        let body = Mat4::from_translation(at) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let eye = body.transform_point3(drone.fpv_mount_m().into());
        let image = at.with_y(2. * 2.6085 - at.y);
        let mut camera = locations::camera(("oven", eye.into(), image.into(), 0.71), 0.);
        camera.drone = drone;
        camera.body = body;
        camera.fpv = true;
        (camera, image, drone.id())
    });
    check(Place::Koket, &shots)
}
