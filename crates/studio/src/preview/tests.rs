use super::*;

#[test]
fn presets_keep_all_rotor_discs_visible() {
    for angle in [Angle::ThreeQuarter, Angle::Front, Angle::Side, Angle::Top] {
        for size in [[520., 900.], [940., 720.], [1450., 560.]] {
            for &drone in Drone::ALL {
                let v = Camera::from(angle).view(size, Subject::Model, false, drone);
                for [x, y, _] in drone.motor_centres_m() {
                    let r = drone.rim_radius_m();
                    for i in 0..36 {
                        let (sin, cos) = (i as f32 * TAU / 36.).sin_cos();
                        let tip = Vec3::new(x + r * cos, y + r * sin, r * 0.32);
                        let ndc = (v.vp * v.body).project_point3(tip);
                        assert!(
                            ndc.is_finite() && ndc.truncate().abs().max_element() < 1.,
                            "{drone:?} {angle:?} {size:?} {ndc}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn aircraft_choice_frames_the_model_and_preserves_a_valid_diameter() -> Result<(), String> {
    let mut p = Preview::default();
    p.command("drone whoop; diameter 28; phase 11; reference")?;
    assert_eq!(p.drone, Drone::Whoop);
    assert!(p.command("diameter 32").is_err());
    assert!(p.command("drone unknown").is_err());
    assert_eq!(p.diameter, 28.);
    assert!(p.state(0).contains(r#""model":"whoop""#));
    p.command("drone freestyle")?;
    assert_eq!(p.diameter, 127.);
    assert!(p.command("diameter 31").is_err());
    p.command("compare")?;
    assert_eq!(p.drone, Drone::Whoop);
    assert_eq!(p.diameter, 28.);
    let mut copy = Preview::default();
    copy.command(&p.export())?;
    assert_eq!(copy.drone, p.drone);
    assert_eq!(copy.diameter, p.diameter);
    let camera = copy.view([960., 720.]);
    assert_eq!(camera.drone, Drone::Whoop);
    assert!((camera.eye - camera.body.w_axis.truncate()).length() < 0.2);
    Ok(())
}

#[test]
fn commands_are_absolute_and_invalid_input_preserves_the_view() -> Result<(), String> {
    let mut p = Preview::default();
    p.command("orbit 90 -90")?;
    p.command("zoom 2")?;
    p.command("rpm 60")?;
    p.advance(0.25);
    assert!((p.phase - FRAC_PI_2).abs() < 1e-5);
    p.command("phase 45")?;
    p.advance(1.);
    assert!((p.phase - FRAC_PI_2 * 0.5).abs() < 1e-5);
    let before = p;
    for cmd in [
        "orbit 30 NaN",
        "rpm -1",
        "zoom inf",
        "diameter 0",
        "scene x",
    ] {
        assert!(p.command(cmd).is_err());
        assert_eq!(p, before);
    }
    p.command("reset")?;
    assert_eq!(p, Preview::default());
    Ok(())
}

#[test]
fn edit_script_is_atomic_and_round_trips_scene_settings() -> Result<(), String> {
    let mut p = Preview::default();
    p.command("workspace material; material steel; set wear 0.6; workspace world; place 4 3 2 2 2 4; sun 54 11; set temperature 4200; reflection single; debug normals; stochastic off")?;
    let before = p;
    assert!(
        p.command("set temperature 5500; place 8 8 1 4 4 -2")
            .is_err()
    );
    assert_eq!(p, before);
    let mut restored = Preview::default();
    restored.command(&p.export())?;
    assert_eq!(restored.settings, p.settings);
    assert_eq!(restored.placement, p.placement);
    assert_eq!(restored.workspace, p.workspace);
    Ok(())
}

#[test]
fn free_look_keeps_eye_fixed_and_comparison_preserves_camera() -> Result<(), String> {
    let mut p = Preview::default();
    p.command("fly 4 7 3 45 12; bookmark save a; reference; set exposure 1.8")?;
    let eye = Vec3::new(4., 7., 3.);
    p.camera.orbit(120., 22.);
    let view = p.view([960., 720.]);
    assert!(view.eye.abs_diff_eq(eye, 0.0001));
    let before = p.camera;
    p.command("workspace lighting; compare")?;
    assert_eq!(p.settings.exposure, 1.);
    assert_eq!(before, p.camera);
    p.command("compare; bookmark recall a")?;
    assert_eq!(p.settings.exposure, 1.8);
    assert_ne!(before, p.camera);
    Ok(())
}

#[test]
fn saved_camera_slots_and_selected_block_replay_across_workspaces() -> Result<(), String> {
    let mut p = Preview::default();
    p.command("view top; bookmark save a; fly 8 -4 3 35 -5; bookmark save b; place 1 4 2 4 4 4; place 2 8 1 2 2 2; select 1; set height 5; focus")?;
    let mut restored = Preview::default();
    restored.command(&p.export())?;
    assert_eq!(restored.placement, p.placement);
    assert_eq!(
        restored.placement.objects().first().map(|o| &o.bounds),
        Some(&[1., 4., 2., 4., 4., 5.])
    );
    restored.command("bookmark recall a")?;
    assert_eq!(restored.subject(), Subject::Model);
    assert_eq!(restored.camera.preset, Some(Angle::Top));
    restored.command("bookmark recall b")?;
    assert_eq!(restored.subject(), Subject::World);
    assert!(
        restored
            .view([640., 360.])
            .eye
            .abs_diff_eq(Vec3::new(8., -4., 3.), 0.0001)
    );
    Ok(())
}

#[test]
fn comparison_swaps_geometry_and_sun_and_invalidates_the_bake() -> Result<(), String> {
    let mut p = Preview::default();
    p.command("workspace lighting; reference; place 3 3 1 2 2 2; sun 22 17; compare")?;
    assert!(p.placement.objects().is_empty());
    assert_eq!(p.settings.azimuth, StudioSettings::default().azimuth);
    assert_eq!(p.bake, Some(Bake::Quick));
    p.command("compare")?;
    assert_eq!(p.placement.objects().len(), 1);
    assert_eq!(p.settings.azimuth, 22.);
    Ok(())
}

#[test]
fn palette_transforms_and_probes_replay_without_losing_small_parts() -> Result<(), String> {
    // The catalog spans multiple scenes. Round-trip each full scene as
    // well as the final one so a new model never replaces earlier coverage.
    let mut entries = (0..editor::COUNT).peekable();
    while entries.peek().is_some() {
        let mut p = Preview::default();
        p.command("workspace lighting; probes on; probe 3 6 8 4 1.4; set bloom 0.6")?;
        for id in entries.by_ref() {
            let name = editor::preset(id).0;
            p.command(&format!("place {name} 2 4; set yaw 24"))?;
            if p.placement.full() {
                break;
            }
        }
        assert_palette_export(&p)?;
    }
    Ok(())
}

fn assert_palette_export(p: &Preview) -> Result<(), String> {
    let mut copy = Preview::default();
    copy.command(&p.export())?;
    assert_eq!(copy.placement, p.placement);
    assert_eq!(copy.probes, p.probes);
    assert_eq!(copy.probe, p.probe);
    assert_eq!(copy.settings, p.settings);
    assert!(copy.editing_probes);
    for invalid in [
        "probe 0",
        "probe 7",
        "probe 1 4 3 2 0",
        "place unknown 3 4",
        "set yaw NaN",
    ] {
        let before = copy;
        assert!(copy.command(invalid).is_err());
        assert_eq!(copy, before);
    }
    copy.command("reference; probe reset; bloom off; compare")?;
    assert_eq!(copy.probes, p.probes);
    assert_eq!(copy.settings.bloom, p.settings.bloom);
    Ok(())
}

#[test]
fn undo_restores_selection_order_and_rotated_geometry() -> Result<(), String> {
    let mut p = Preview::default();
    p.command("place Gate 4 7; place Tower 10 5; select 1")?;
    let before = p.placement;
    p.command("set yaw -30; delete; undo")?;
    assert_eq!(p.placement.objects().first().map(|o| o.yaw), Some(-30.));
    p.command("undo")?;
    assert_eq!(p.placement, before);
    p.command("clear; undo; undo")?;
    assert_eq!(p.placement, before);
    Ok(())
}

#[test]
fn saves_every_location_and_recalls_bookmarks_across_them() -> Result<(), String> {
    let mut scene = Preview::default();
    scene.command("world Äppelbacken; launch 2; tour 2; bookmark save a; place Gate -132 54; probe 6 -108 54 41 1.7; sun 115 18")?;
    let orchard = scene.snapshot();
    let orchard_eye = scene.view([1280., 720.]).eye;
    scene.command("world skaret; launch 3; shot harbour; bookmark save b; place Beam 201 120 3.2; probe 2 -38 3 2 1.1")?;
    let coast = scene.snapshot();
    scene.command(
        "world varvet; launch 2; shot dock; workspace lighting; set exposure 1.8; probes on",
    )?;
    let script = scene.export();
    assert!(script.len() < 65_536);
    let mut copy = Preview::default();
    copy.command(&script)?;
    assert_eq!(copy.workspace, Workspace::Lighting);
    assert_eq!(copy.settings, scene.settings);
    assert_eq!(copy.probes, Place::Varvet.probes());
    assert_eq!(copy.launch_title(), "Assembly hall");
    copy.command("bookmark recall a")?;
    assert_eq!(copy.settings, orchard.settings);
    assert_eq!(copy.probes, orchard.probes);
    assert_eq!(copy.placement, orchard.placement);
    assert_eq!(copy.launch_title(), "Orchard");
    assert!(
        copy.view([1280., 720.])
            .eye
            .abs_diff_eq(orchard_eye, 0.0001)
    );
    copy.command("bookmark recall b")?;
    assert_eq!(copy.settings, coast.settings);
    assert_eq!(copy.probes, coast.probes);
    assert_eq!(copy.placement, coast.placement);
    assert_eq!(copy.launch_title(), "Village");
    copy.command("probe reset")?;
    assert_eq!(copy.probes, Place::Skaret.probes());
    assert_eq!(copy.time, 4.);
    Ok(())
}

#[test]
fn new_tours_face_forward_and_clear_the_trees_and_cargo() -> Result<(), String> {
    let mut preview = Preview::default();
    for (place, index, label) in [
        (Place::Appelbacken, 4, "Woodland"),
        (Place::Appelbacken, 5, "Mill bridge"),
        (Place::Varvet, 4, "Container run"),
    ] {
        preview.command(&format!("world {}", place.slug()))?;
        let site = tiny_throttle::world::TestSite::for_place(place);
        preview.command(&format!("launch {index}"))?;
        assert_eq!(preview.launch_title(), label);
        let start = preview.view([1280., 720.]).eye;
        let mut previous = start;
        for i in 1..=240 {
            preview.seek(environments::LENGTH * i as f32 / 240.);
            let frame = preview.view([1280., 720.]);
            assert_eq!(
                site.course()
                    .clearance(previous.into(), frame.eye.into(), 0.095),
                1.
            );
            let forward = frame
                .vp
                .project_point3(frame.eye + (frame.eye - previous).normalize());
            assert!(forward.truncate().length() < 0.2, "{label} {i} {forward:?}");
            previous = frame.eye;
        }
        assert!(previous.distance(start) > 15.);
        if place == Place::Varvet {
            assert!(start.x < -148. && previous.x > -108.);
        }
        let missing = place.starts().len() + 1;
        assert!(preview.command(&format!("launch {missing}")).is_err());
    }
    Ok(())
}

#[test]
fn kitchen_tours_clear_the_furniture() -> Result<(), String> {
    let mut preview = Preview::default();
    preview.command("world koket")?;
    let site = tiny_throttle::world::TestSite::for_place(preview.settings.place);
    let course = site.course();
    for launch in 0..3 {
        preview.go_to_start(launch)?;
        let start = preview.view([1280., 720.]).eye;
        preview.seek(environments::LENGTH);
        let end = preview.view([1280., 720.]).eye;
        assert_eq!(course.clearance(start.into(), end.into(), 0.095), 1.);
    }
    Ok(())
}

#[test]
fn gameplay_and_editor_cameras_frame_the_same_point_at_the_same_time() -> Result<(), String> {
    let mut p = Preview::default();
    for place in Place::ALL {
        p.command(&format!("world {}", place.slug()))?;
        for &(name, eye, target, fov) in place.shots() {
            p.command(&format!("shot {name}"))?;
            let frame = p.view([1920., 1080.]);
            assert!(frame.eye.abs_diff_eq(Vec3::from_array(eye), 0.0001));
            if name == "splash" {
                let hit = frame.splash.ok_or("Studio missed water contact")?;
                assert_eq!(frame.time, hit.preview_time());
                assert!((0.55..0.66).contains(&frame.time));
                p.command("time 1.1")?;
                assert_eq!(p.view([1920., 1080.]).splash, Some(hit));
            } else {
                assert_eq!(frame.time, 4.);
                assert!(frame.splash.is_none());
            }
            let center = frame.vp.project_point3(Vec3::from_array(target));
            assert!(
                center.truncate().length() < 0.0001,
                "{place:?} {name} {center}"
            );
            let f = 2. * (0.52_f32.tan() / p.camera.zoom).atan();
            assert!((f - fov).abs() < 0.0001);
        }
    }
    Ok(())
}

#[test]
fn switches_keep_independent_undo_and_reject_invalid_timelines_atomically() -> Result<(), String> {
    let mut p = Preview::default();
    p.command("world Skäret; place 5 0 2; place 6 0 2; world varvet; place Deck 15 24 6; world skaret; undo")?;
    assert_eq!(p.placement.objects().len(), 1);
    p.command("world VARVET; undo")?;
    assert!(p.placement.objects().is_empty());
    let saved = p;
    for command in [
        "world missing",
        "world skaret; launch 0",
        "world skaret; launch 4",
        "tour NaN",
        "world skaret; shot quay; tour 12.1",
        "shot barn",
    ] {
        assert!(p.command(command).is_err());
        assert_eq!(p, saved);
    }
    p.command("world skaret; launch 1; tour on")?;
    p.advance(3.);
    let quarter = p.view([1920., 1080.]);
    p.command("tour 3")?;
    assert_eq!(p.view([1920., 1080.]).eye, quarter.eye);
    assert!((quarter.eye.z - 0.74).abs() < 0.0001);
    p.command("tour on")?;
    p.advance(19.);
    assert_eq!(p.time, 12.);
    assert!(!p.playing);
    Ok(())
}

#[test]
fn backdrop_translates_camera_and_airframe_to_the_world_launch() -> Result<(), String> {
    let mut p = Preview::default();
    p.command("scene varvet")?;
    let scene = p.view([1024., 720.]);
    assert!(!scene.showcase);
    let pos = scene.body.transform_point3(Vec3::ZERO);
    let anchor = Vec3::from_array(Place::Varvet.launch(0));
    assert!(pos.abs_diff_eq(anchor + Vec3::Z * 1.33, 0.0001));
    assert!(scene.vp.project_point3(pos).truncate().length() < 0.0001);
    Ok(())
}
