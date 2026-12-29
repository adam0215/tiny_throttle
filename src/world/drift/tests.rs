use super::*;
use frottle_flight::{ContactMaterial, Drone, Fixture, HeightField, WaterCell, WaterField};
use glam::{Mat4, Quat};

fn jet(z: f32) -> Jet {
    Jet {
        center: Vec3::Z * z,
        up: Vec3::Z,
        scale: 1.,
        pressure: 0.7,
        wind: Vec3::ZERO,
    }
}

fn advance(h: &mut History, jet: Jet, place: Place, trees: &[Bough], course: Course<'_>, n: u16) {
    for tick in 0..=n {
        h.advance((f32::from(tick) + 0.01) * STEP, jet, place, trees, course);
    }
}

fn active(h: &History) -> &[particles::Particle] {
    h.frames.back().map(Frame::active).unwrap_or_default()
}

#[test]
fn material_only_lifts_within_reach_of_a_powered_jet() -> Result<(), &'static str> {
    let course = Course::default();
    let mut h = History::new();
    let count = |jet, course| {
        let mut h = History::new();
        advance(&mut h, jet, Place::Varvet, &[], course, 48);
        active(&h).len()
    };
    assert_eq!(count(jet(1.05), course), 0);
    assert_eq!(
        count(
            Jet {
                pressure: 0.,
                ..jet(0.13)
            },
            course
        ),
        0
    );
    assert_eq!(
        count(
            Jet {
                up: Vec3::NEG_Z,
                ..jet(0.13)
            },
            course
        ),
        0
    );
    let glass = Fixture::new([0., 0., 0.08], [2., 2., 0.04], Quat::IDENTITY.into(), false)
        .ok_or("glass")?
        .with_material(ContactMaterial::Glass);
    let parts = [glass];
    assert_eq!(
        count(
            jet(0.25),
            Course {
                parts: &parts,
                ..course
            }
        ),
        0
    );
    advance(&mut h, jet(0.18), Place::Varvet, &[], course, 48);
    assert!(active(&h).iter().any(|p| p.kind == Kind::Cloud));
    assert!(active(&h).iter().any(|p| p.kind == Kind::Mote));
    assert!(!active(&h).iter().any(|p| p.kind == Kind::Drop));
    Ok(())
}

#[test]
fn matched_tip_speed_gives_the_whoop_a_smaller_footprint() {
    let source = |drone, rpm| {
        Jet::from_view(&View {
            body: Mat4::from_translation(Vec3::Z * 0.38),
            drone,
            rpm: [rpm; 4],
            fpv: false,
            showcase: false,
            vp: Mat4::IDENTITY,
            eye: Vec3::X,
            wind: [0.; 2],
            airflow: [0.; 3],
            time: 0.,
            phase: None,
            splash: None,
        })
    };
    let big = source(Drone::Freestyle, 12_000.);
    let small = source(
        Drone::Whoop,
        12_000. * Freestyle::PROP_RADIUS_M / Drone::Whoop.prop_radius_m(),
    );
    assert!((big.pressure - small.pressure).abs() < 0.00001);
    let mut h = History::new();
    advance(&mut h, big, Place::Varvet, &[], Course::default(), 48);
    assert!(active(&h).len() > 10);
    advance(&mut h, small, Place::Varvet, &[], Course::default(), 48);
    assert!(active(&h).is_empty());
    let low = Jet {
        center: Vec3::Z * 0.06,
        ..small
    };
    advance(&mut h, low, Place::Varvet, &[], Course::default(), 48);
    assert!(!active(&h).is_empty());
}

#[test]
fn spray_follows_water_and_a_deck_screens_it() -> Result<(), &'static str> {
    let cells = [WaterCell {
        depth_m: 1.,
        amplitude: 0.4,
        ..WaterCell::default()
    }; 4];
    let water = WaterField::new(&cells, 2, 4., 0.2).ok_or("harbour")?;
    let sea = Course {
        water: Some(water),
        sea: true,
        ..Course::default()
    };
    let mut h = History::new();
    advance(&mut h, jet(0.44), Place::Skaret, &[], sea, 80);
    assert!(!active(&h).is_empty());
    assert!(active(&h).iter().all(|p| p.kind == Kind::Drop));
    let bridge = Fixture::new([0., 0., 0.35], [5., 5., 0.04], Quat::IDENTITY.into(), false)
        .ok_or("deck")?
        .with_material(ContactMaterial::Wood);
    let covered = Course {
        parts: &[bridge],
        ..sea
    };
    let mut h = History::new();
    advance(&mut h, jet(0.44), Place::Skaret, &[], covered, 80);
    assert!(!active(&h).is_empty());
    assert!(
        active(&h)
            .iter()
            .all(|p| matches!(p.kind, Kind::Cloud | Kind::Mote))
    );
    Ok(())
}

#[test]
fn history_rewinds_and_branches_without_allocating_or_replaying_wall_time()
-> Result<(), &'static str> {
    let mut h = History::new();
    let sample = |h: &mut History, n: u16, jet| {
        h.advance(
            (f32::from(n) + 0.01) * STEP,
            jet,
            Place::Varvet,
            &[],
            Course::default(),
        )
    };
    let jet = jet(0.17);
    let allocs = allocation_counter::measure(|| {
        for tick in 0..700 {
            sample(&mut h, tick, jet);
        }
    });
    assert_eq!(allocs.count_total, 0);
    assert_eq!(h.frames.len(), HISTORY);
    let prior = h.frames.get(300).ok_or("history")?;
    let count = prior.active().len();
    let previous = prior.tick as f32;
    h.advance(
        (previous + 0.01) * STEP,
        jet,
        Place::Varvet,
        &[],
        Course::default(),
    );
    assert_eq!(h.frames.len(), 301);
    assert_eq!(active(&h).len(), count);
    for _ in 0..60 {
        h.advance(
            (previous + 0.01) * STEP,
            jet,
            Place::Varvet,
            &[],
            Course::default(),
        );
    }
    assert_eq!(h.frames.len(), 301);
    for t in 1..=150u16 {
        h.advance(
            (previous + f32::from(t) + 0.01) * STEP,
            Jet {
                pressure: 0.,
                ..jet
            },
            Place::Varvet,
            &[],
            Course::default(),
        );
    }
    assert!(active(&h).is_empty());
    Ok(())
}

#[test]
fn deciduous_clusters_leave_material_for_the_next_pass() -> Result<(), &'static str> {
    let mut batch = Batch::default();
    let size = Vec3::splat(0.46);
    let leaf = [0.61, 0.48, 0.094, 22.];
    batch.conifer(Vec3::Z, size, leaf);
    assert!(Bough::collect(&batch).is_empty());
    batch.crown(Vec3::Z, size, leaf);
    let trees = Bough::collect(&batch);
    let terrain = HeightField::new(&[0.; 4], 2, 10.).ok_or("floor")?;
    let course = Course {
        terrain: Some(terrain),
        ..Course::default()
    };
    let mut h = History::new();
    let still = Jet {
        pressure: 0.,
        ..jet(0.24)
    };
    advance(&mut h, still, Place::Appelbacken, &trees, course, 15);
    let leaves = active(&h).iter().filter(|p| p.kind == Kind::Leaf).count();
    assert!((5..=24).contains(&leaves), "{leaves}");
    for n in 16..=31u16 {
        h.advance(
            (f32::from(n) + 0.01) * STEP,
            jet(0.24),
            Place::Appelbacken,
            &trees,
            course,
        );
    }
    assert!(
        active(&h)
            .iter()
            .any(|p| p.kind == Kind::Leaf && p.position.z > 0.08)
    );
    assert!(active(&h).iter().any(|p| p.kind == Kind::Cloud));
    for n in 32..=147u16 {
        h.advance(
            (f32::from(n) + 0.01) * STEP,
            still,
            Place::Appelbacken,
            &trees,
            course,
        );
    }
    assert!(active(&h).iter().all(|p| p.position.z < 0.01));
    Ok(())
}

#[test]
fn each_sloop_has_one_telltale_anchored_to_the_physical_mast() {
    let scene = super::super::blueprint::Scene::at(Place::Skaret);
    let site = super::super::blueprint::Site::build(&scene);
    let course = site.course(&scene.obstacles);
    let tips = mastheads(&scene.batch, &site.fleet.tags);
    assert_eq!(tips.len(), 4);
    let sea = course
        .water
        .unwrap_or_else(|| unreachable!("Skäret has a sea"));
    for (tip, slot) in tips {
        assert!(tip.z > 10. && slot > 0);
        let boat = sea
            .moorings()
            .get(slot as usize - 1)
            .unwrap_or_else(|| unreachable!("mast slot"));
        for time in [0., 0.37, 1.52, 4.92, 12.] {
            let ([x, y, h], [dx, dy]) = boat.plane(sea, time);
            let pivot = vec3(x, y, 0.);
            let rotation = Quat::from_rotation_arc(Vec3::Z, vec3(-dx, -dy, 1.).normalize());
            let moved = rotation * (tip - pivot) + pivot.with_z(h);
            let hits = |p: Vec3| {
                course
                    .at_time(time)
                    .clearance((p - Vec3::X).into(), (p + Vec3::X).into(), 0.)
                    < 1.
            };
            assert!(hits(moved), "{slot} {time} {moved:?}");
            assert!(!hits(moved + Vec3::Z * 0.35));
        }
    }
}

#[test]
fn dust_is_carried_by_the_wind_at_the_aircraft() {
    let drift = |wind| {
        let mut h = History::new();
        advance(
            &mut h,
            Jet { wind, ..jet(0.19) },
            Place::Varvet,
            &[],
            Course::default(),
            48,
        );
        let material = active(&h);
        material.iter().map(|p| p.position.x).sum::<f32>() / material.len() as f32
    };
    assert!(drift(Vec3::X * 4.) - drift(Vec3::NEG_X * 4.) > 0.8);
}

#[test]
#[ignore = "timing audit of the near-surface case"]
fn cost_of_a_sustained_low_hover() {
    for (place, index) in [
        (Place::Appelbacken, 1),
        (Place::Varvet, 1),
        (Place::Skaret, 1),
        (Place::Koket, 0),
    ] {
        let scene = super::super::blueprint::Scene::at(place);
        let site = super::super::blueprint::Site::build(&scene);
        let trees = Bough::collect(&scene.batch);
        let mut h = History::new();
        let jet = Jet {
            center: Vec3::from_array(place.launch(index)),
            ..jet(0.)
        };
        let now = std::time::Instant::now();
        advance(
            &mut h,
            jet,
            place,
            &trees,
            site.course(&scene.obstacles),
            600,
        );
        eprintln!(
            "{} · {} active · {:.1} µs/frame",
            place.name(),
            active(&h).len(),
            now.elapsed().as_secs_f64() * 1e6 / 600.
        );
    }
}

#[test]
fn cleared_dust_stays_on_the_receiver_fades_and_rewinds() -> Result<(), &'static str> {
    let course = Course::default();
    let mut h = History::new();
    let place = Place::Varvet;
    let powered = jet(0.27);
    let stopped = Jet {
        pressure: 0.,
        ..powered
    };
    advance(&mut h, powered, place, &[], course, 42);
    let trace = |h: &History| h.frames.back().map(|f| f.traces[0]).ok_or("missing frame");
    let full = trace(&h)?;
    assert!(full.z.abs() < 0.001 && full.w > 0.9);
    for tick in 43..=180u16 {
        h.advance((f32::from(tick) + 0.01) * STEP, stopped, place, &[], course);
    }
    assert_eq!(trace(&h)?.w, 0.);
    h.advance(42.01 * STEP, powered, place, &[], course);
    assert_eq!(trace(&h)?, full);
    h.advance(0., stopped, place, &[], course);
    assert_eq!(trace(&h)?.w, 0.);
    Ok(())
}
