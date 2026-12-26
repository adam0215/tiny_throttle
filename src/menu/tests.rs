use super::*;
use crate::world::TimeOfDay;
use controls::{A, B, DOWN, LEFT, RIGHT, UP};
use serde::Deserialize;

#[test]
fn every_launch_is_reachable_and_recorded_as_displayed() {
    for place in Place::ALL {
        assert_eq!(place.starts().len(), place.launch_names().len());
        for saved in [false, true] {
            let mut s = Settings::default();
            s.launch(place, 0);
            if saved {
                s.save_position(Some(([1., 2., 3.], 0.)));
            }
            // Preview a different world while the active one has a custom pad.
            let active = if place == Place::Blueprint {
                Place::Skaret
            } else {
                Place::Blueprint
            };
            s.launch(active, 0);
            s.save_position(Some(([4., 5., 6.], 0.)));
            let mut menu = Menu {
                page: Page::Launch(place),
                ..Menu::default()
            };
            let rows = menu.panel(s, true).rows;
            let names = place
                .launch_names()
                .iter()
                .copied()
                .chain(saved.then_some("Saved position"))
                .chain(["Back"]);
            assert!(rows.iter().map(|row| row.name).eq(names));
            for (i, row) in rows.iter().enumerate() {
                menu.selected = i;
                assert_eq!(menu.focus(s, true).0, row.name);
                if i < place.starts().len() {
                    let mut next = s;
                    assert!(matches!(menu.handle(A, &mut next, None), Action::Depart));
                    assert_eq!(
                        (next.place(), usize::from(next.start), next.spawn),
                        (place, i, None)
                    );
                }
            }
        }
    }
}

#[test]
fn developer_is_hidden_and_direction_repeat_cannot_trigger_capture() {
    let mut menu = Menu::default();
    let mut s = Settings::default();
    assert!(
        !menu
            .panel(s, false)
            .rows
            .iter()
            .any(|row| row.name == "Developer")
    );
    for page in [Page::Home, Page::Settings, Page::Input, Page::Display] {
        assert!(
            !page
                .items(&s)
                .any(|item| matches!(item, Record | Microphone | Toggle(Switch::Debug)))
        );
    }
    for key in [LEFT, LEFT, RIGHT] {
        assert!(matches!(menu.handle(key, &mut s, None), Action::Stay));
    }
    assert!(menu.page == Page::Developer);
    assert!(matches!(
        menu.handle(A, &mut s, None),
        Action::ToggleRecording
    ));
    menu.handle(DOWN, &mut s, None);
    assert!(matches!(menu.handle(A, &mut s, None), Action::ToggleMic));
    menu.handle(DOWN, &mut s, None);
    menu.handle(RIGHT, &mut s, None);
    assert!(s.debug);
    menu.handle(B, &mut s, None);
    assert!(menu.page == Page::Home);
    assert_eq!(menu.selected, 0);
}

#[test]
fn daylight_uses_the_same_range_for_pointer_keys_and_saved_settings()
-> Result<(), serde::de::value::Error> {
    let saved = serde::de::value::MapDeserializer::new([("wind", 0.21_f32)].into_iter());
    let mut settings = Settings::deserialize(saved)?;
    assert_eq!(settings.time(), TimeOfDay::AFTERNOON);
    let mut menu = Menu::default();
    for key in [DOWN, DOWN, DOWN, A, RIGHT] {
        menu.handle(key, &mut settings, None);
    }
    assert_eq!(settings.hour, 15.75);
    assert_eq!(Hour.bind(&mut settings).row().value, "15:45");
    menu.handle(DOWN, &mut settings, None);
    let point = crate::hud::Hud::pointer((1280, 720), 70.4 + 322., 40. + 141.);
    assert_eq!(menu.press(&settings, point), (true, 0));
    menu.drag(&mut settings, point[0]);
    assert_eq!(settings.hour, 12.);
    menu.drag(&mut settings, -20.);
    assert_eq!(Hour.bind(&mut settings).row().value, "00:00");
    menu.drag(&mut settings, 999.);
    assert_eq!(Hour.bind(&mut settings).row().value, "24:00");
    menu.handle(LEFT, &mut settings, None);
    assert_eq!(settings.hour, 23.75);
    for place in Place::ALL {
        settings.launch(place, 0);
        assert_eq!(settings.time().hour(), 23.75);
    }
    settings.hour = f32::NAN;
    settings.validate();
    assert_eq!(settings.hour, TimeOfDay::AFTERNOON.hour());
    assert_eq!(settings.wind, 0.21);
    Ok(())
}

#[test]
fn old_air_volume_and_wind_controls_are_independent() -> Result<(), serde::de::value::Error> {
    let saved = serde::de::value::MapDeserializer::new([("wind", 0.17_f32)].into_iter());
    let mut settings = Settings::deserialize(saved)?;
    assert_eq!(settings.mean_wind(), [0.; 3]);
    let mut menu = Menu::default();
    for key in [DOWN, DOWN, DOWN, A, DOWN, RIGHT, DOWN, LEFT] {
        menu.handle(key, &mut settings, None);
    }
    assert_eq!(settings.wind, 0.17);
    assert_eq!(settings.wind_mps, 0.5);
    assert_eq!(settings.wind_from_deg, 165.);
    settings.wind_from_deg = 270.;
    let [east, north, _] = settings.mean_wind();
    assert!((east - 0.5).abs() < 0.0001 && north.abs() < 0.0001);
    settings.wind_mps = f32::NAN;
    settings.validate();
    assert_eq!(settings.wind_mps, 0.);
    Ok(())
}

#[test]
fn migrating_the_room_forgets_only_its_obsolete_coordinates() {
    let old = Some(([25., 0., 12.], 0.3));
    let mut settings = Settings {
        location: Place::Koket as u8,
        start: 2,
        world_revision: 0,
        spawn: old,
        saved_starts: [old; Place::ALL.len()],
        ..Settings::default()
    };
    settings.validate();
    assert_eq!(settings.start, 0);
    assert_eq!(settings.saved(Place::Koket), None);
    assert_eq!(settings.saved(Place::Skaret), old);
    let shelf = Some(([0., 0., 0.45], 0.));
    settings.save_position(shelf);
    settings.validate();
    assert_eq!(settings.saved(Place::Koket), shelf);
}

#[test]
fn orchard_starts_reach_both_ends_of_the_valley() {
    let mut settings = Settings::default();
    let mut menu = Menu {
        page: Page::Launch(Place::Appelbacken),
        ..Menu::default()
    };
    let labels = ["Barn", "Orchard", "Circuit", "Woodland", "Mill bridge"];
    for (index, label) in (0u8..).zip(labels) {
        menu.selected = usize::from(index);
        let rows = menu.panel(settings, false).rows;
        assert_eq!(rows.get(menu.selected).map(|row| row.name), Some(label));
        assert!(matches!(
            menu.handle(A, &mut settings, None),
            Action::Depart
        ));
        settings.validate();
        assert_eq!(settings.start, index);
        assert_eq!(settings.place(), Place::Appelbacken);
    }
    settings.launch(Place::Varvet, 4);
    assert!(usize::from(settings.start) < Place::Varvet.starts().len());
}

#[test]
fn named_launch_keeps_saved_start_in_its_own_world() {
    let custom = Some(([-17., 11., 6.], -0.225));
    let mut settings = Settings {
        spawn: custom,
        ..Settings::default()
    };
    let mut menu = Menu {
        page: Page::Launch(Place::Blueprint),
        ..Menu::default()
    };
    assert!(matches!(
        menu.handle(A, &mut settings, None),
        Action::Depart
    ));
    assert!(settings.spawn.is_none());
    settings.launch(Place::Skaret, 1);
    assert!(settings.spawn.is_none());
    let rows = menu.panel(settings, true).rows;
    assert_eq!(rows.get(3).map(|row| row.name), Some("Saved position"));
    menu.selected = 3;
    assert!(matches!(
        menu.handle(A, &mut settings, None),
        Action::Depart
    ));
    assert_eq!(settings.spawn, custom);
    assert_eq!(settings.place(), Place::Blueprint);
    menu.page = Page::Launch(Place::Skaret);
    assert_eq!(menu.panel(settings, true).rows.len(), 4);
}

#[test]
fn pitch_slider_updates_the_flight_tune_and_display_together() {
    let mut menu = Menu::default();
    let mut settings = Settings::default();
    let [roll, pitch, yaw] = settings.profile().rates;
    for key in [DOWN, DOWN, A, RIGHT, A, DOWN, A, DOWN, RIGHT] {
        menu.handle(key, &mut settings, None);
    }
    assert_eq!(settings.tune().rates, [roll, pitch + 25., yaw]);
    let row = menu
        .current(&settings)
        .row(&mut settings, true, Status::default());
    assert_eq!(row.name, "Pitch");
    assert_eq!(row.value, format!("{:.0}°/s", pitch + 25.));
    for _ in 0..60 {
        menu.handle(LEFT, &mut settings, None);
    }
    assert_eq!(settings.tune().rates, [roll, 300., yaw]);
    assert_eq!(
        menu.current(&settings)
            .row(&mut settings, true, Status::default())
            .progress,
        Some(0.)
    );
}

#[test]
fn tuning_is_available_on_each_row_and_reset_is_scoped_to_one_aircraft() {
    let mut settings = Settings::default();
    let mut menu = Menu::default();
    settings.calibration.deadzone = 0.13;
    settings.profile_mut().camera.tilt = 38.;
    let outdoor = *settings.profile();
    for key in [DOWN, DOWN, A, DOWN] {
        menu.handle(key, &mut settings, None);
    }
    assert_eq!(menu.preview(&settings), Some(Drone::Whoop));
    assert!(settings.profile() == &outdoor);
    assert!(matches!(
        menu.handle(A, &mut settings, None),
        Action::SelectDrone
    ));
    for key in [RIGHT, A, A, LEFT, DOWN, LEFT, DOWN, RIGHT] {
        menu.handle(key, &mut settings, None);
        assert_eq!(menu.preview(&settings), Some(Drone::Whoop));
    }
    assert!(matches!(menu.current(&settings), Adjust(Precision)));
    assert!((settings.tune().throttle_mid - 0.43).abs() < 1e-5);
    assert!((settings.tune().throttle_expo - 0.79).abs() < 1e-5);
    assert!((settings.profile().precision - 0.4).abs() < 1e-5);
    for key in [B, DOWN, A, LEFT, B, DOWN, A, DOWN, RIGHT, B] {
        menu.handle(key, &mut settings, None);
    }
    assert_eq!(settings.profile().camera.tilt, 9.);
    assert_eq!(
        settings.tune().rates[0],
        Tune::for_drone(Drone::Whoop).rates[0] - 25.
    );
    let adjusted = *settings.profile();

    for key in [DOWN, A, A] {
        menu.handle(key, &mut settings, None);
    }
    assert!(settings.profile() == &adjusted);
    for key in [A, DOWN, A] {
        menu.handle(key, &mut settings, None);
    }
    assert!(settings.profile() == &Profile::new(Drone::Whoop));
    assert_eq!(settings.calibration.deadzone, 0.13);
    for key in [B, LEFT, UP, A] {
        menu.handle(key, &mut settings, None);
    }
    assert!(settings.profile() == &outdoor);
    assert_eq!(settings.calibration.deadzone, 0.13);
}

#[test]
fn parameters_never_select_the_aircraft_under_edit() {
    let mut menu = Menu::default();
    let mut s = Settings::default();
    let original = *s.profile();
    for key in [DOWN, DOWN, A, DOWN, RIGHT] {
        menu.handle(key, &mut s, None);
    }
    let picker = menu.panel(s, false);
    assert_eq!(picker.rows.len(), Drone::ALL.len() + 1);
    assert!(matches!(
        picker.layout,
        Layout::Picker {
            parameters: true,
            ..
        }
    ));
    assert_eq!(picker.rows.first().map(|r| r.value.as_str()), Some("✓"));
    for key in [A, DOWN, A, RIGHT, B, DOWN, A, A, B, B] {
        assert!(matches!(menu.handle(key, &mut s, None), Action::Stay));
        assert_eq!(menu.preview(&s), Some(Drone::Whoop));
        assert_eq!(s.drone(), Drone::Freestyle);
        assert!(s.profile() == &original);
    }
    assert!(menu.page == Page::Drones);
    assert_eq!(menu.selected, 1);
    assert_eq!(menu.tuning, Some(Drone::Whoop));
    menu.handle(LEFT, &mut s, None);
    assert!(matches!(menu.handle(A, &mut s, None), Action::SelectDrone));
    assert_eq!(
        s.profile().rates[0],
        Tune::for_drone(Drone::Whoop).rates[0] + 25.
    );
    assert!(s.profile().camera.chase);
}

#[test]
fn clicking_the_square_and_dragging_edits_only_that_rows_profile() {
    let mut menu = Menu {
        page: Page::Drones,
        ..Menu::default()
    };
    let mut s = Settings::default();
    let original = s.tune().throttle_mid;
    let (drag, click) = menu.press(&s, [251., 245.]);
    assert!(!drag && click == A);
    menu.handle(click, &mut s, None);
    assert_eq!(menu.panel(s, false).title, Drone::Scout.name());
    menu.handle(A, &mut s, None);
    assert!(menu.press(&s, [186., 133.]).0);
    menu.drag(&mut s, 171.);
    assert_eq!(s.tune().throttle_mid, original);
    assert_eq!(
        s.fleet.get_mut(Drone::Scout).throttle_mid,
        Tune::MID_RANGE.0
    );
    for key in [B, B] {
        menu.handle(key, &mut s, None);
    }
    let (_, click) = menu.press(&s, [94., 245.]);
    assert!(matches!(
        menu.handle(click, &mut s, None),
        Action::SelectDrone
    ));
    assert_eq!(s.drone(), Drone::Scout);
}

#[test]
fn restore_opens_on_back_and_requires_explicit_confirmation() {
    let mut menu = Menu::default();
    let mut changed = Settings {
        spawn: Some(([5., 4., 1.], 0.3)),
        hud: false,
        motors: 0.,
        ..Settings::default()
    };
    changed.profile_mut().expo = [0.2; 3];
    let mut settings = changed;
    for key in [DOWN, DOWN, DOWN, DOWN, A, UP, UP, A, A] {
        menu.handle(key, &mut settings, None);
    }
    assert!(settings == changed);
    assert!(matches!(menu.current(&settings), Open(Page::Reset)));
    for key in [A, B, A, DOWN, A] {
        menu.handle(key, &mut settings, None);
    }
    assert!(settings == Settings::default());
    assert!(matches!(menu.current(&settings), Play));
}

#[test]
fn ambience_can_be_muted_without_changing_air_or_rotor_levels() {
    let mut settings = Settings::default();
    let mut menu = Menu::default();
    for key in [DOWN, DOWN, DOWN, DOWN, A, DOWN, A, UP, UP] {
        menu.handle(key, &mut settings, None);
    }
    assert_eq!(
        menu.current(&settings)
            .row(&mut settings, true, Status::default())
            .name,
        "Ambience"
    );
    for _ in 0..22 {
        menu.handle(LEFT, &mut settings, None);
    }
    assert!(
        settings
            == Settings {
                ambience: 0.,
                ..Settings::default()
            }
    );
    settings.ambience = f32::NAN;
    settings.validate();
    assert_eq!(settings.ambience, Settings::default().ambience);
}

#[test]
fn loaded_values_and_camera_shortcuts_obey_the_same_limits() {
    let mut settings = Settings::default();
    settings.profile_mut().rates = [1., f32::NAN, 9999.];
    settings.profile_mut().camera.tilt = 90.;
    settings.validate();
    let [_, pitch, _] = Tune::default().rates;
    assert_eq!(settings.profile().rates, [300., pitch, 1500.]);
    assert_eq!(settings.profile().camera.tilt, 65.);
    quick_camera(&mut settings, UP);
    assert_eq!(settings.profile().camera.tilt, 65.);
    quick_camera(&mut settings, DOWN);
    assert_eq!(settings.profile().camera.tilt, 64.);
}
