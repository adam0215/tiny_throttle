//! Exercise the full authored courses with the same flight kernel as a player.
//! Geometry-only lane tests cannot detect a bad spawn height or rigging proxy.
use crate::world::{Place, TestSite};
use frottle_flight::{Freestyle, Input, Quad, Tune};

#[test]
fn gallery_shots_have_unambiguous_names() {
    for place in Place::ALL {
        let mut names = std::collections::BTreeSet::new();
        for (name, ..) in place.shots() {
            assert!(names.insert(name), "{place:?} repeats the shot {name}");
        }
    }
}

#[test]
fn all_launches_settle_on_the_deck_and_accelerate_into_open_air() {
    let tune = Tune::default();
    // The enclosed room has dedicated, furniture-scale launch tests.
    for place in Place::ALL.into_iter().filter(|p| *p != Place::Koket) {
        let site = TestSite::for_place(place);
        let course = site.course();
        assert_eq!(place.starts().len(), place.launch_names().len());
        if place != Place::Blueprint {
            assert!(!course.canopies.is_empty(), "missing foliage in {place:?}");
        }
        for (index, label) in (0u8..).zip(place.launch_names()) {
            let at = place.launch(index);
            let name = format!("{} · {label}", place.name());
            let mut quad = Quad::new(at, 0.);
            let [x, y, z] = at;
            assert!(
                (course.height(at) - 0.12).abs() < 0.01,
                "{name} · {at:?} AGL {}",
                course.height(at)
            );
            assert_eq!(course.clearance(at, [x, y, z + 1.36], 0.08), 1., "{name}");
            let a = [x, y, z + 1.23];
            let b = [x + 10., y, z + 1.23];
            assert_eq!(course.clearance(a, b, 0.227), 1., "{name} launch corridor");
            // The default 1.6 m chase boom tilts up 18 degrees behind the craft.
            let (up, back) = 18_f32.to_radians().sin_cos();
            let chase = [x - 1.6 * back, y, z + 1.6 * up];
            assert_eq!(course.clearance(at, chase, 0.05), 1., "{name} camera");
            for _ in 0..150 {
                quad.step_in(Input::default(), &tune, course);
            }
            let settled = quad.position_m()[2];
            let expected = z - 0.12 + Freestyle::HEIGHT_TO_GROUND_M;
            assert!(
                (settled - expected).abs() < 0.012,
                "{name}: {settled} vs {expected}"
            );
            // Throttle pulse, pitch forward, ease back to cruise. No position
            // corrections, attitude assists or artificial initial velocity.
            for (ticks, throttle, pitch) in [
                (87, 0.55, 0.),
                (64, 0.061, 0.524),
                (98, 0.061, 0.),
                (1150, 0.319, 0.),
            ] {
                for _ in 0..ticks {
                    quad.step_in(
                        Input {
                            throttle,
                            axes: [0., pitch, 0.],
                        },
                        &tune,
                        course,
                    );
                }
            }
            let [ex, ey, ez] = quad.position_m();
            let speed = quad.velocity_mps()[0];
            eprintln!(
                "{name}: {:.2}m ahead, {:.2}m left, {:+.2}m high at {speed:.2} m/s · crash={}",
                ex - x,
                ey - y,
                ez - settled,
                quad.crashed()
            );
            assert!(
                !quad.crashed()
                    && ex - x > 8.
                    && speed > 5.
                    && (ey - y).abs() < 0.3
                    && (0.25..3.2).contains(&(ez - settled)),
                "{name}"
            );
        }
    }
}

#[test]
fn a_drop_over_each_watercourse_hits_the_displaced_surface() -> Result<(), &'static str> {
    let tune = Tune::default();
    let dry = TestSite::for_place(Place::Blueprint);
    assert!(dry.course().water.is_none());
    // Harbour below the repair gantry, mill stream under the bridge, open
    // coastal water. Surface levels are metres above the same world datum.
    for (place, [x, y], level) in [
        (Place::Varvet, [-102., -108.], 0.),
        (Place::Appelbacken, [96., 0.], 10.),
        (Place::Skaret, [-59., -9.], 0.),
    ] {
        let site = TestSite::for_place(place);
        let course = site.course();
        let water = course.water.ok_or("missing water field")?;
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for i in 0..24_i16 {
            let seconds = f32::from(i) * 0.083;
            let surface = water.sample(x, y, seconds);
            assert!(
                surface.depth_m > 0.2 && surface.amplitude > 0.,
                "{place:?} · {surface:?}"
            );
            let at = [x, y, level + 0.407];
            let timed = course.at_time(seconds);
            let from_agl = at[2] - timed.height(at);
            assert!((surface.height_m - from_agl).abs() < 1e-5, "{place:?}");
            // A vertical, one-metre camera sweep reports the same displacement.
            let t = timed.clearance(at, [x, y, at[2] - 1.], 0.018);
            assert!(
                (at[2] - t - 0.018 - surface.height_m).abs() < 1e-5,
                "{place:?}"
            );
            min = min.min(from_agl);
            max = max.max(from_agl);
        }
        let mut quad = Quad::new([x, y, level + 1.159], 0.);
        for _ in 0..340 {
            quad.step_in(Input::default(), &tune, course);
            if quad.crashed() {
                break;
            }
        }
        let speed = quad.water_impact_mps();
        eprintln!(
            "{place:?} heave {min:.6}..{max:.6}, water contact {speed:.3}m/s at t={:.3}",
            quad.elapsed_s()
        );
        assert!(max - min > 0.0001, "{place:?} static sea");
        // A 1.11 m fall at g gives 4.67 m/s before rotor drag and heave.
        // Below the 6 m/s solid-contact threshold, only water should crash.
        assert!(quad.crashed() && (3.85..5.2).contains(&speed), "{place:?}");
        let h = water.sample(x, y, quad.elapsed_s()).height_m;
        assert!((quad.position_m()[2] - h - Freestyle::HEIGHT_TO_GROUND_M).abs() < 0.019);
    }
    Ok(())
}

#[test]
fn planted_props_follow_the_actual_flight_triangle() -> Result<(), &'static str> {
    for place in [Place::Appelbacken, Place::Skaret, Place::Koket] {
        let site = TestSite::for_place(place);
        let field = site.course().terrain.ok_or("missing ground")?;
        for i in -99_i16..=99 {
            let x = f32::from(i) * 1.53 + 0.173;
            let y = f32::from(i) * -0.812 + 21.673;
            let h = field.sample(x, y).0;
            let foot = place.footing(x, y);
            assert!(
                (h - foot).abs() < 0.0001,
                "{place:?} gap at {x},{y}: display {foot} vs {h}"
            );
        }
    }
    Ok(())
}
