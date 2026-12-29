//! Check early map submission and parallel visibility against a single encoder.
//! Hold a named camera to exercise subpixel edges without changing the pose.
use super::{Error, FORMAT, HEIGHT, Place, Renderer, WIDTH, locations, target};
use tiny_throttle::world::Shot;

pub(super) fn run(place: Place, requested: Option<&str>) -> Result<(), Error> {
    let repeats = std::env::var("TT_MAP_REPEATS")
        .ok()
        .map_or(Ok(1), |value| value.parse::<usize>())?;
    if !(1..=120).contains(&repeats) {
        return Err("TT_MAP_REPEATS must be between 1 and 120".into());
    }
    check(place, requested, repeats)
}

fn cameras(place: Place, requested: Option<&str>) -> Result<Vec<Shot>, Error> {
    let survey = match place {
        Place::Skaret => ["boardwalk", "street", "tide"],
        Place::Varvet => ["quay", "hall", "splash"],
        Place::Appelbacken => ["orchard", "canopy", "stream"],
        Place::Koket => ["joinery", "island", "book"],
        Place::Blueprint => return Err("The runway has no early map pass".into()),
    };
    if let Some(name) = requested {
        return Ok(vec![locations::shot(place, name)?]);
    }
    survey
        .into_iter()
        .map(|name| locations::shot(place, name))
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Path {
    Split,
    Cached,
    Parallel,
}

fn check(place: Place, requested: Option<&str>, repeats: usize) -> Result<(), Error> {
    let shots = cameras(place, requested)?;
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (r, mut world) = Renderer::offscreen(&adapter, FORMAT, [WIDTH, HEIGHT], place.lighting())?;
    let surface = target(&r.device);
    let view = surface.create_view(&Default::default());
    let read = || tiny_throttle::readback::rgba(&instance, &r.device, &r.queue, &surface);

    for i in 0..repeats {
        for &shot in &shots {
            let camera = locations::camera(shot, 1.);
            world.invalidate_visibility();
            let mut single = r.device.create_command_encoder(&Default::default());
            world.draw(&r.queue, &mut single, &view, &camera);
            r.queue.submit([single.finish()]);
            let reference = read()?;
            let name = format!("maps-{}-{}-{i}", place.slug(), shot.0);
            let mut measure = |mode: Path, label: &str| -> Result<u8, Error> {
                let mut encoder = r.device.create_command_encoder(&Default::default());
                let mut sent = false;
                let submit = |maps: &mut wgpu::CommandEncoder| {
                    sent = true;
                    r.submit_maps(maps);
                };
                if mode != Path::Cached {
                    world.invalidate_visibility();
                }
                match mode {
                    Path::Split => {
                        drop(world.draw_split(&r.queue, &mut encoder, &view, &camera, submit))
                    }
                    Path::Cached => world.draw(&r.queue, &mut encoder, &view, &camera),
                    Path::Parallel => {
                        drop(world.draw_flight(&r.queue, &mut encoder, &view, &camera, submit))
                    }
                }
                r.queue.submit([encoder.finish()]);
                if mode == Path::Split && !sent {
                    return Err(format!("{name} did not submit the early maps").into());
                }
                super::checks::compare(&reference, &read()?, &format!("{name}-{label}"), 1)
            };
            let split = measure(Path::Split, "split")?;
            let cached = measure(Path::Cached, "cached")?;
            let parallel = measure(Path::Parallel, "parallel")?;
            eprintln!(
                "{name} · maximum channel difference {split} · cached {cached} · parallel {parallel}"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survey_and_fixed_camera_share_the_same_pose() -> Result<(), Error> {
        let island = cameras(Place::Koket, Some("island"))?;
        let survey = cameras(Place::Koket, None)?;
        assert_eq!(island.len(), 1);
        assert_eq!(survey.len(), 3);
        assert_eq!(island.first(), survey.get(1));
        assert!(cameras(Place::Varvet, Some("island")).is_err());
        assert!(cameras(Place::Blueprint, None).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires Metal"]
    fn early_maps_match_a_single_submission() -> Result<(), Error> {
        for place in Place::ALL.into_iter().filter(|p| *p != Place::Blueprint) {
            check(place, None, 1)?;
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires Metal"]
    fn unchanged_camera_still_compares_both_submit_paths() -> Result<(), Error> {
        check(Place::Skaret, Some("street"), 4)?;
        check(Place::Koket, Some("island"), 2)
    }
}
