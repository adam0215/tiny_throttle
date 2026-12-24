//! Named views give art reviews the same rays in game, Studio and regression runs.
use super::{Error, FORMAT, HEIGHT, Renderer, WIDTH, capture, gpu_ready, target};
use crate::world::{Place, Shot, StudioSettings, View};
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

pub(super) fn environment() -> Result<StudioSettings, Error> {
    Ok(StudioSettings {
        mode: StudioSettings::WORLD_ONLY,
        ..super::settings()?
    })
}

pub(crate) fn gallery() -> Result<(), Error> {
    let settings = environment()?;
    let place = settings.place;
    let requested = std::env::args().nth(2);
    let start = Instant::now();
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (r, world) = Renderer::offscreen(&adapter, FORMAT, [WIDTH, HEIGHT], settings)?;
    let target = target(&r.device);
    let view = target.create_view(&Default::default());
    gpu_ready(&instance, &r.queue, start);
    let mut frames = 0;
    for &shot in place.shots() {
        if requested.as_ref().is_some_and(|name| name != shot.0) {
            continue;
        }
        let mut encoder = r.device.create_command_encoder(&Default::default());
        let mut take = camera(shot, 4.);
        if let Some(hit) = crate::world::Splash::rehearsal(shot, world.course()) {
            take.time = hit.preview_time();
            take.splash = Some(hit);
        }
        world.draw(&r.queue, &mut encoder, &view, &take);
        r.queue.submit([encoder.finish()]);
        capture(
            &instance,
            &r,
            &target,
            &format!("target/{}-{}.png", place.slug(), shot.0),
        )?;
        frames += 1;
    }
    if frames == 0 {
        return Err(format!("Unknown view {requested:?} for {}", place.name()).into());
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
