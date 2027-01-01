//! Named views give art reviews the same rays in game, Studio and regression runs.
use super::{Error, FORMAT, HEIGHT, Renderer, WIDTH, capture, gpu_ready, still_size};
use crate::world::{Place, Shot, Splash, StudioSettings, View, World};
use glam::{Mat4, Vec3, camera::rh::view};
use std::time::Instant;

pub(crate) fn selected() -> Result<Place, Error> {
    match std::env::var("TT_WORLD") {
        Ok(name) => Place::named(&name).ok_or_else(|| {
            format!(
                "Unknown world {name:?}. Choose blueprint, varvet, appelbacken, skaret or koket."
            )
            .into()
        }),
        Err(std::env::VarError::NotPresent) => Ok(Place::Blueprint),
        Err(e) => Err(e.into()),
    }
}

pub(super) fn shot(place: Place, name: &str) -> Result<Shot, Error> {
    place
        .shots()
        .iter()
        .find(|shot| shot.0 == name)
        .copied()
        .ok_or_else(|| format!("Unknown view {name:?} for {}", place.name()).into())
}

pub(super) fn camera(shot: Shot, time: f32) -> View {
    let (_, from, to, fov) = shot;
    let eye = Vec3::from_array(from);
    View {
        eye,
        showcase: false,
        fpv: false,
        vp: View::projection(fov, WIDTH as f32 / HEIGHT as f32)
            * view::look_at_mat4(eye, to.into(), Vec3::Z),
        body: Mat4::IDENTITY,
        time,
        rpm: [0.; 4],
        drone: Default::default(),
        airflow: [0.; 3],
        wind: [0.; 2],
        phase: None,
        splash: None,
    }
}

/// A fixed test stand isolates downwash from camera and vehicle motion.
/// The motion clip and the rewind regression use the same height and RPM.
pub(super) fn wake(place: Place) -> Result<(View, f32), Error> {
    let (source, offset, bearing) = match place {
        Place::Koket => ([1.32, -0.24, 0.925], [-0.213, -0.179, 0.098], 4.15),
        Place::Appelbacken => ([-31.88, 9.84, 24.], [-0.57, -1.15, 0.66], 3.54),
        Place::Varvet => ([-34., 20., 7.], [-1.37, 0.56, 0.51], 3.8),
        Place::Skaret => ([-59., -9., 0.], [-1.26, -0.75, 0.34], 2.7),
        Place::Blueprint => {
            return Err("Set TT_WORLD to a location with loose material or water".into());
        }
    };
    let micro = place == Place::Koket;
    let (height, rpm) = if micro {
        (0.061, 64_000.)
    } else {
        (0.209, 22_000.)
    };
    let point = Vec3::from_array(source);
    let eye = point + Vec3::from_array(offset);
    let aim = point + Vec3::Z * (height * 0.88);
    let mut view = camera(("wake", eye.into(), aim.into(), 0.63), 0.);
    if micro {
        view.drone = frottle_flight::Drone::Whoop;
    }
    view.body = Mat4::from_translation(point + Vec3::Z * height) * Mat4::from_rotation_z(bearing);
    Ok((view, rpm))
}

/// Follow both the airframe and its image while changing incidence and
/// clearance. The quay surface is seven metres above the sea.
pub(super) fn reflection(place: Place, t: f32) -> Result<View, Error> {
    use frottle_flight::Drone;
    use glam::vec3;
    use std::f32::consts::TAU;

    let phase = TAU * t / 5.;
    let (sway, lift) = phase.sin_cos();
    let turn = 0.26 * (phase * 0.5).cos();
    let (floor, boom, clearance, yaw, fov) = match place {
        Place::Skaret => (
            vec3(-59., -9., 0.),
            vec3(-1.26, -0.75, 0.34),
            0.204,
            2.7,
            0.59,
        ),
        Place::Varvet => (
            vec3(-26.584, 14.11, 7.),
            vec3(-1.706, -0.645, 0.24),
            0.214,
            2.4,
            0.53,
        ),
        Place::Blueprint => (
            vec3(2.477, 1.131, 0.),
            vec3(-1.205, -0.01, 0.194),
            0.16,
            2.696,
            0.56,
        ),
        Place::Koket => (
            vec3(1.588, -0.17, 0.925),
            vec3(-0.738, 0.01, 0.081),
            0.058,
            2.21,
            0.32,
        ),
        Place::Appelbacken => {
            let channel =
                tiny_throttle::world::orchard_line("willows").ok_or("Missing stream pass")?;
            let along = (19. + t * 4.2) / 98.;
            let floor = channel(along).with_z(10.);
            let boom = (channel(along - 1.42 / 98.) - floor).with_z(0.33);
            (floor, boom, 0.204, (-boom.y).atan2(-boom.x), 0.65)
        }
    };
    let pan = Mat4::from_rotation_z(turn).transform_vector3(boom);
    let offset = pan.cross(Vec3::Z).normalize() * (0.86 * clearance * sway);
    let position = floor + offset + Vec3::Z * (clearance * (1. - 0.195 * lift));
    let eye = floor + pan + offset * 0.24;
    let aim = floor + offset * 0.63 + Vec3::Z * (clearance * 0.115);
    let mut shot = camera(("reflection", eye.into(), aim.into(), fov), t + 4.);
    shot.body = Mat4::from_translation(position)
        * Mat4::from_rotation_z(yaw + 0.72 * (phase * 0.5).cos())
        * Mat4::from_rotation_y(if place == Place::Appelbacken {
            0.09
        } else {
            0.012 * lift
        })
        * Mat4::from_rotation_x(0.029 * sway);
    if place == Place::Koket {
        shot.drone = Drone::Scout;
    }
    shot.rpm = [17_800. + 800. * lift; 4];
    Ok(shot)
}

pub(super) fn environment() -> Result<StudioSettings, Error> {
    Ok(StudioSettings {
        mode: StudioSettings::WORLD_ONLY,
        ..super::settings()?
    })
}

/// Stills have no preceding flight ticks. Start the splash and smoke at
/// the same instant for the gallery and every stability probe.
pub(super) fn still(world: &World, shot: Shot) -> View {
    let mut take = camera(shot, 4.);
    if let Some(hit) = Splash::rehearsal(shot, world.course()) {
        take.time = hit.preview_time();
        take.splash = Some(hit);
    }
    world.prepare_still(&take);
    take
}

pub(crate) fn gallery() -> Result<(), Error> {
    let settings = environment()?;
    let place = settings.place;
    let requested = std::env::args().nth(2);
    if let Some(names) = &requested {
        for name in names.split(',') {
            if !place.shots().iter().any(|shot| shot.0 == name) {
                return Err(format!("Unknown view {name:?} for {}", place.name()).into());
            }
        }
    }
    let directory = match std::env::var("TT_GALLERY_DIR") {
        Ok(path) if path.is_empty() => return Err("TT_GALLERY_DIR is empty".into()),
        Ok(path) => path,
        Err(std::env::VarError::NotPresent) => "target".into(),
        Err(e) => return Err(e.into()),
    };
    let size = still_size([960, 540]);
    let start = Instant::now();
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (r, world) = Renderer::offscreen(&adapter, FORMAT, size, settings)?;
    let target = tiny_throttle::readback::target(&r.device, FORMAT, size);
    let view = target.create_view(&Default::default());
    gpu_ready(&instance, &r.queue, start);
    for &shot in place.shots() {
        if requested
            .as_ref()
            .is_some_and(|names| !names.split(',').any(|name| name == shot.0))
        {
            continue;
        }
        let mut encoder = r.device.create_command_encoder(&Default::default());
        let take = still(&world, shot);
        world.draw(&r.queue, &mut encoder, &view, &take);
        r.queue.submit([encoder.finish()]);
        capture(
            &instance,
            &r,
            &target,
            &format!("{directory}/{}-{}.png", place.slug(), shot.0),
        )?;
    }
    Ok(())
}

// Blood dfeed62, Place.gallery and Lens.rows on Apple Silicon. Keep this
// opt-in so artists can add shots without revising the historical reference.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
#[ignore = "compare the five galleries with the original Blood revision"]
fn archived_gallery_cameras() {
    for (place, count, expected) in [
        (Place::Blueprint, 4, 0x9f499481),
        (Place::Varvet, 37, 0xd621c488),
        (Place::Appelbacken, 58, 0xff45adeb),
        (Place::Skaret, 49, 0x0094f043),
        (Place::Koket, 21, 0xc15c7673),
    ] {
        // The archive predates the five views appended for the Varvet workshop.
        assert_eq!(
            place.shots().len(),
            count + if place == Place::Varvet { 5 } else { 0 }
        );
        let mut crc = crc32fast::Hasher::new();
        for &shot in place.shots().iter().take(count) {
            let (name, eye, target, fov) = shot;
            crc.update(name.as_bytes());
            crc.update(&[0]);
            let rows = camera(shot, 4.).vp.transpose().to_cols_array();
            for value in eye.into_iter().chain(target).chain([fov]).chain(rows) {
                let canonical = if value == 0. { 0. } else { value };
                crc.update(&canonical.to_le_bytes());
            }
        }
        assert_eq!(crc.finalize(), expected, "{place:?}");
    }
}

#[test]
fn mirror_pass_keeps_both_centres_in_frame() -> Result<(), Error> {
    for place in Place::ALL {
        let site = tiny_throttle::world::TestSite::for_place(place);
        let course = site.course();
        let mut previous = reflection(place, 0.)?.body;
        let level = match place {
            Place::Appelbacken => 10.,
            Place::Varvet => 7.,
            Place::Koket => 0.925,
            Place::Blueprint | Place::Skaret => 0.,
        };
        for frame in 0..350u16 {
            let camera = reflection(place, f32::from(frame) / 70.)?;
            let position = camera.body.transform_point3(Vec3::ZERO);
            assert!(position.z > level + camera.drone.ground_height_m());
            for hub in camera.drone.motor_centres_m() {
                let start = previous.transform_point3(hub.into());
                let end = camera.body.transform_point3(hub.into());
                assert_eq!(
                    course.clearance(start.into(), end.into(), camera.drone.prop_radius_m()),
                    1.,
                    "motor near {place:?} {frame} {end}"
                );
            }
            previous = camera.body;
            assert_eq!(
                course.clearance(position.into(), camera.eye.into(), 0.012),
                1.,
                "lens at {place:?} {frame}"
            );
            for p in [position, position.with_z(2. * level - position.z)] {
                let ndc = camera.vp.project_point3(p);
                assert!(
                    ndc.x.abs() < 0.8 && ndc.y.abs() < 0.8 && ndc.z > 0.,
                    "{place:?} {frame} {ndc}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn named_views_isolate_scenery_without_changing_flight() -> Result<(), Error> {
    let mut scenery = environment()?;
    assert_eq!(scenery.mode, StudioSettings::WORLD_ONLY);
    let flight = super::settings()?;
    assert_eq!(flight.mode, 0);
    scenery.mode = flight.mode;
    assert_eq!(scenery, flight);
    Ok(())
}
