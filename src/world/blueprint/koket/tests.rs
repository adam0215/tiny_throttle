//! Exercise the sealed room with the same contacts as a powered flight.
use crate::world::{Place, TestSite};
use frottle_flight::{ContactMaterial, Drone, Input, Quad, Tune};

#[test]
fn cookbooks_keep_their_own_contacts_and_the_gap_above_the_stack() {
    let site = TestSite::for_place(Place::Koket);
    let room = site.course();
    let covers = &crate::world::mesh::asset::KOKBOK.pack.proxies;
    assert_eq!(covers.len(), 11);

    // The shelf faces west. Every upright book has its own depth,
    // and each volume in the stack is exactly 42 mm thick.
    let approach = |y, z| room.clearance([0.1, y, z], [0.55, y, z], 0.006);
    for (y, x) in [
        (0.501, 0.369),
        (0.447, 0.358),
        (0.401, 0.38),
        (0.35, 0.335),
        (0.294, 0.395),
        (0.248, 0.39),
        (0.21, 0.395),
    ] {
        let hit = 0.106 + 0.45 * approach(y, 0.32);
        assert!((hit - x).abs() < 0.001, "spine at {y} has front {hit}");
    }
    for z in [0.543, 0.585, 0.627, 0.669] {
        let hit = 0.106 + 0.45 * approach(0.35, z);
        assert!((hit - 0.3635).abs() < 0.001, "stack at {z} has front {hit}");
    }
    assert_eq!(approach(0.35, 0.764), 1.);
}

#[test]
fn each_aircraft_can_settle_and_climb_from_all_three_surfaces() {
    let tune = Tune::default();
    let site = TestSite::for_place(Place::Koket);
    let room = site.course();
    for index in 0..3 {
        let start = Place::Koket.launch(index);
        let [x, y, z] = start;
        let (up, back) = 18_f32.to_radians().sin_cos();
        let chase = [x - 1.6 * back, y, z + 1.6 * up];
        assert!((room.height(start) - 0.12).abs() < 0.005);
        assert_eq!(room.clearance(start, chase, 0.05), 1., "camera {index}");
        for &aircraft in Drone::ALL {
            let mut craft = Quad::launch(aircraft, start, 0.);
            let id = (aircraft, index);
            for _ in 0..150 {
                craft.step_in(Input::default(), &tune, room);
            }
            let rest = z - 0.12 + aircraft.ground_height_m();
            let contact = craft.position_m()[2];
            assert!((contact - rest).abs() < 0.012, "{id:?} {contact} vs {rest}");
            let throttle = aircraft.hover_stick() * 1.85;
            for _ in 0..105 {
                craft.step_in(
                    Input {
                        throttle,
                        ..Input::default()
                    },
                    &tune,
                    room,
                );
            }
            let height = craft.position_m()[2];
            assert!(
                height > rest + 0.08 && craft.velocity_mps()[2] > 0.,
                "{id:?} {height}"
            );
        }
    }
}

#[test]
fn dining_chairs_bar_stools_and_mixer_have_real_openings() {
    let site = TestSite::for_place(Place::Koket);
    let room = site.course();
    let whoop = Drone::Whoop.radius_m() + 0.018;
    let large = Drone::Freestyle.radius_m();
    for (a, b, r) in [
        ([-4.18, 0.08, 0.371], [-0.28, 0.08, 0.371], large),
        ([-2.5, -1.68, 0.283], [-2.5, 1.73, 0.283], whoop),
        ([1.631, -1.34, 0.416], [1.631, -0.29, 0.416], whoop),
        ([4.534, -0.42, 1.066], [4.534, 0.42, 1.066], whoop),
    ] {
        let hit = room.clearance(a, b, r);
        assert_eq!(hit, 1., "{a:?} to {b:?}, radius {r}");
    }
    // Move the same path into a seat, the spout and the solid island base.
    for (a, b) in [
        ([-2.50, -1.62, 0.44], [-2.50, -0.5, 0.44]),
        ([4.467, -0.36, 1.184], [4.467, 0.36, 1.184]),
        ([1.72, -0.29, 0.413], [1.72, 0.28, 0.413]),
    ] {
        assert!(room.clearance(a, b, whoop) < 1., "{a:?} to {b:?}");
    }
}

#[test]
fn every_window_and_wall_is_closed_at_whoop_scale() {
    let site = TestSite::for_place(Place::Koket);
    let room = site.course();
    for (a, b) in [
        ([-2.86, -2.61, 1.77], [-2.86, -3.82, 1.77]),
        ([0.18, -2.61, 1.74], [0.18, -3.82, 1.74]),
        ([2.66, -2.61, 1.72], [2.66, -3.82, 1.72]),
        ([4.18, -0.23, 1.73], [5.40, -0.23, 1.73]),
    ] {
        assert_eq!(room.acoustic_ray(a, b).1, ContactMaterial::Glass);
    }
    let radius = Drone::Whoop.radius_m();
    for i in -48_i16..=48 {
        let x = f32::from(i) * 0.1;
        for sign in [-1., 1.] {
            for z in [0.09, 0.735, 1.069, 1.96, 2.553, 2.925] {
                assert!(room.clearance([x, sign * 2.35, z], [x, sign * 3.63, z], radius) < 1.);
                let y = x * 0.672;
                assert!(room.clearance([sign * 4.06, y, z], [sign * 5.25, y, z], radius) < 1.);
            }
            assert!(room.clearance([x, 1.87, 1.6], [x, 1.87, 1.6 + sign * 2.], radius) < 1.);
        }
    }
}
