//! Check early map submission and parallel visibility against a single encoder.
//! Hold a named camera to exercise subpixel edges without changing the pose.
use super::{Error, FORMAT, HEIGHT, Place, Renderer, WIDTH, locations, target};
use tiny_throttle::world::Shot;

const SURVEY: [Place; 4] = [
    Place::Skaret,
    Place::Varvet,
    Place::Appelbacken,
    Place::Koket,
];

pub(crate) fn run() -> Result<(), Error> {
    let args: Vec<_> = std::env::args().skip(2).collect();
    let [mode, rest @ ..] = args.as_slice() else {
        return Err("Use --check-views maps [WORLD [CAMERA]]".into());
    };
    if mode != "maps" || rest.len() > 2 {
        return Err("Use --check-views maps [WORLD [CAMERA]]".into());
    }
    let images = std::env::var("TT_CHECK_IMAGES").as_deref() != Ok("0");
    let repeats = std::env::var("TT_MAP_REPEATS")
        .ok()
        .map_or(Ok(1), |value| value.parse::<usize>())?;
    if !(1..=120).contains(&repeats) {
        return Err("TT_MAP_REPEATS must be between 1 and 120".into());
    }
    if let Some(name) = rest.first() {
        let place = Place::named(name).ok_or_else(|| format!("Unknown world {name:?}"))?;
        check(place, rest.get(1).map(String::as_str), images, repeats)
    } else {
        for place in SURVEY {
            check(place, None, images, repeats)?;
        }
        Ok(())
    }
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

#[derive(Default, Debug, PartialEq, Eq)]
struct Difference {
    peak: u8,
    at: usize,
    outside: usize,
}

fn difference(reference: &[u8], actual: &[u8]) -> Difference {
    assert_eq!(reference.len(), actual.len());
    let mut delta = Difference::default();
    for (at, (left, right)) in reference.iter().zip(actual).enumerate() {
        let d = left.abs_diff(*right);
        if d > delta.peak {
            delta.peak = d;
            delta.at = at;
        }
        delta.outside += usize::from(d > 1);
    }
    delta
}

fn compare(reference: &[u8], actual: &[u8], name: &str, images: bool) -> Result<u8, Error> {
    let Difference { peak, at, outside } = difference(reference, actual);
    if outside == 0 {
        return Ok(peak);
    }
    let pixel = at / 4;
    let (x, y) = (pixel % WIDTH as usize, pixel / WIDTH as usize);
    let channel = at % 4;
    if images {
        for (kind, frame) in [("reference", reference), ("actual", actual)] {
            frottle_workers::write_capture(
                &format!("target/{name}-{kind}.png"),
                WIDTH,
                HEIGHT,
                frame,
            )?;
        }
    }
    Err(format!("{name} changed {outside} channels beyond tolerance. Peak {peak} at ({x}, {y}), channel {channel}").into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Path {
    Split,
    Cached,
    Parallel,
}

fn check(place: Place, requested: Option<&str>, images: bool, repeats: usize) -> Result<(), Error> {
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
                compare(&reference, &read()?, &format!("{name}-{label}"), images)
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
    fn report_first_largest_difference_in_either_direction() {
        let a = [0, 5, 6, 255, 0, 42, 0, 255];
        let b = [0, 6, 8, 255, 0, 32, 0, 255];
        assert_eq!(
            difference(&a, &b),
            Difference {
                peak: 10,
                at: 5,
                outside: 2
            }
        );
        assert_eq!(difference(&b, &a), difference(&a, &b));
        assert_eq!(difference(&a, &a), Difference::default());
    }

    #[test]
    #[ignore = "requires Metal"]
    fn early_maps_match_a_single_submission() -> Result<(), Error> {
        for place in SURVEY {
            check(place, None, true, 1)?;
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires Metal"]
    fn unchanged_camera_still_compares_both_submit_paths() -> Result<(), Error> {
        check(Place::Skaret, Some("street"), true, 4)?;
        check(Place::Koket, Some("island"), true, 2)
    }
}
