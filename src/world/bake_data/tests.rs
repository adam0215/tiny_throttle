use super::*;

#[test]
fn failed_cache_writes_keep_the_scene_and_warn_the_pilot() -> std::io::Result<()> {
    // A regular file cannot hold a stage, even when tests run as root.
    let cache = Cache::at(std::env::current_exe()?);
    let place = crate::world::Place::Blueprint;
    let scene = Scene::at(place);
    let bake = generate(&scene, place.lighting().sun(), Quality::Quick, Some(&cache));
    assert_eq!(bake.report.hits, 0);
    assert_eq!(bake.report.write_failures, bake.report.stages);
    assert!(!bake.irradiance.is_empty());
    assert!(bake.report.to_string().contains("cache writes failed"));
    Ok(())
}

/// Run with TT_CACHE=0 to exclude existing terrain caches as well. Hash one bake
/// at a time to keep the coastal light field out of memory during the next pass.
#[test]
#[ignore = "bakes all ten lighting variants twice"]
fn compare_cold_and_cached_fields_in_every_world() -> std::io::Result<()> {
    let root = std::env::temp_dir().join(format!("frottle-all-fields-{}", std::process::id()));
    let cache = Cache::at(root.clone());
    for place in crate::world::Place::ALL {
        let scene = Scene::at(place);
        for quality in [Quality::Quick, Quality::Quality] {
            let run = || {
                let bake =
                    prepare_fields(&scene, place.lighting().sun(), quality, Some(&cache), true);
                let interest: Vec<_> = bake.shadow_interest.iter().map(|p| p.to_array()).collect();
                let hashes = [
                    &bake.direction[..],
                    &bake.irradiance,
                    &bake.floor,
                    &bake.bricks,
                    &bake.charts,
                    &bake.footprints,
                    bytemuck::cast_slice(&bake.addresses),
                    bytemuck::cast_slice(&interest),
                ]
                .map(|field| {
                    let mut hash = DefaultHasher::new();
                    hash.write(field);
                    hash.finish()
                });
                (bake.report, hashes)
            };
            let (cold, before) = run();
            let (warm, after) = run();
            println!(
                "{} {quality:?} {before:016x?} · cold {cold} · warm {warm}",
                place.slug()
            );
            assert_eq!(cold.hits, 0);
            assert_eq!(cold.write_failures + warm.write_failures, 0);
            assert_eq!(warm.stages, warm.hits);
            assert_eq!(before, after);
            std::fs::remove_dir_all(&root)?;
        }
    }
    Ok(())
}

fn texel(tex: &[u8], index: usize) -> Result<[u8; 4], &'static str> {
    tex.as_chunks::<4>()
        .0
        .get(index)
        .copied()
        .ok_or("missing texel")
}

#[test]
fn chart_index_keeps_faces_bricks_and_lamps_disjoint() {
    let words = [
        0x1234_5678,
        0x0102_0304, // two brick addresses
        0,
        0x8765_4321,
        0,
        0,
        0,
        0xffff_fffe, // one six-sided receiver
        0xaaaa_aaaa, // first colour texel
    ];
    let atlas = words.map(u32::to_le_bytes);
    let table = addresses(atlas.as_flattened(), 2, 1, vec![789, 0]);
    assert_eq!(
        table,
        [
            6,
            8,
            0,
            0x8765_4321,
            0,
            0,
            0,
            0xffff_fffe,
            0x1234_5678,
            0x0102_0304,
            789,
            0
        ]
    );
    let short = addresses(&[7; 4], 1, 1, vec![789]);
    assert_eq!(short, [6, 7, 0, 0, 0, 0, 0, 0, 0x0707_0707, 789]);
}

#[test]
fn lighting_covers_the_volume_and_recessed_lamps() -> Result<(), &'static str> {
    let grid = Grid::new(Quality::Quick);
    let bake = bake(Vec3::new(1., 0.62, 0.34), Quality::Quick, false);
    println!("{}", bake.report);
    assert_eq!(bake.irradiance.len(), 4 * grid.probes());
    assert_eq!(bake.direction.len(), 4 * grid.probes());
    assert_eq!(bake.floor.len(), 4 * grid.pixels());
    assert!((1..bake.report.probes).contains(&bake.report.refined));
    let inside = grid.nearest(Vec3::new(12., 23., 1.));
    let open = grid.nearest(Vec3::new(-65., 44., 1.));
    let [_, _, _, covered] = texel(&bake.irradiance, inside)?;
    let [_, _, _, sky] = texel(&bake.irradiance, open)?;
    assert!(covered < sky && sky > 245);
    let [_, _, _, occlusion] = texel(&bake.direction, inside)?;
    assert!(occlusion < 235);
    let [_, _, up, ao] = texel(&bake.direction, open)?;
    assert!(up > 245 && ao > 245);
    // Lamp near (3,1.4) compared with the centre of the runway.
    let [_, green, _, _] = texel(&bake.floor, 259 * 512 + 221)?;
    let [_, plain, _, _] = texel(&bake.floor, 256 * 512 + 221)?;
    assert!(green > plain + 15);
    Ok(())
}

#[test]
fn cache_reuses_visibility_and_contact_after_sun_change() -> std::io::Result<()> {
    let scene = Scene::new();
    let root = std::env::temp_dir().join(format!("frottle-probe-test-{}", std::process::id()));
    let cache = Cache::at(root.clone());
    let run = |sun| generate(&scene, sun, Quality::Quick, Some(&cache));
    let first = run(Vec3::X);
    let same = run(Vec3::X);
    let changed = run(Vec3::NEG_X);
    println!(
        "cold {} / cached {} / changed {}",
        first.report, same.report, changed.report
    );
    assert_eq!(first.report.stages, 7);
    assert_eq!(same.report.hits, 5);
    assert_eq!(same.report.stages, 5);
    assert_eq!(changed.report.stages, 7);
    assert_eq!(
        first.charts.len(),
        (first.chart_size * first.chart_height * 4) as usize
    );
    assert_eq!(changed.report.hits, 3);
    assert_eq!(first.irradiance, same.irradiance);
    assert_eq!(first.floor, same.floor);
    assert!(first.charts == same.charts);
    assert!(first.bricks == same.bricks);
    assert!(first.charts != changed.charts);
    assert_eq!(first.direction, changed.direction);
    assert!(first.irradiance != changed.irradiance);
    assert!(first.floor != changed.floor);
    std::fs::remove_dir_all(root)
}

#[test]
fn local_geometry_edits_reuse_unaffected_columns_and_match_a_cold_bake() -> std::io::Result<()> {
    let root = std::env::temp_dir().join(format!("frottle-tiles-{}", std::process::id()));
    let cache = Cache::at(root.clone());
    let mut scene = Scene {
        place: crate::world::Place::Varvet,
        ..Scene::default()
    };
    scene
        .batch
        .block(Vec3::new(26., 26., 2.0), Vec3::new(0.6, 2., 4.), [1.; 4]);
    let run = |s: &Scene| generate(s, Vec3::Z, Quality::Quick, Some(&cache));
    let first = run(&scene).report;
    scene
        .batch
        .block(Vec3::new(28., 29., 2.), Vec3::ONE, [1.; 4]);
    let changed = run(&scene);
    let regenerated = generate(&scene, Vec3::Z, Quality::Quick, None);
    let same = run(&scene).report;
    // The local edit changes one visibility tile. It neither roofs the
    // yard nor moves a machine, so the traffic page is a 64th cache hit.
    assert_eq!(first.stages, 72);
    assert_eq!(changed.report.hits, 64);
    assert!(changed.footprints == regenerated.footprints);
    assert_eq!(same.hits, same.stages);
    assert!(changed.direction == regenerated.direction);
    assert!(changed.irradiance == regenerated.irradiance);
    assert!(changed.charts == regenerated.charts);
    assert!(changed.bricks == regenerated.bricks);
    std::fs::remove_dir_all(root)
}

#[test]
fn a_wall_thinner_than_the_probe_spacing_blocks_lamp_spill() {
    let grid = Grid::new(Quality::Quick);
    let mut scene = Scene::default();
    scene.batch.block(
        Vec3::new(0., 1., 2.),
        Vec3::new(0.15, 5., 5.),
        [0.8, 0.8, 0.8, 18.],
    );
    let gather = |s: &Scene| {
        let solids: Vec<_> = s.batch.surfaces().filter_map(Solid::new).collect();
        light::bounce(
            grid,
            &light::columns(grid),
            &solids,
            &vec![255; grid.probes()],
            Vec3::Z,
            Quality::Quick,
        )
    };
    let off = gather(&scene);
    scene.batch.block(
        Vec3::new(0.65, 1., 2.),
        Vec3::splat(0.08),
        [1., 0.1, 0., 2.],
    );
    let on = gather(&scene);
    let read = |tex: &[u8], sign: f32| {
        let point = Vec3::new(sign * 0.195, 1., 2.);
        let mut red = 0.;
        let weight = grid.interpolate(point, Vec3::X * sign, |idx, t| {
            if let Ok([r, _, _, _]) = texel(tex, idx) {
                red += f32::from(r) * t;
            }
        });
        red / weight
    };
    assert!(read(&on, 1.) > read(&off, 1.) + 10.);
    assert!((read(&on, -1.) - read(&off, -1.)).abs() < 0.01);
}

#[test]
fn quality_bake_is_repeatable() {
    let sun = Vec3::new(1., 0.62, 0.34);
    let a = bake(sun, Quality::Quality, false);
    let b = bake(sun, Quality::Quality, false);
    println!("{}", a.report);
    assert!(a.report.probes > Grid::new(Quality::Quick).probes());
    assert!(a.charts == b.charts && a.bricks == b.bricks);
    assert!(a.irradiance == b.irradiance && a.direction == b.direction && a.floor == b.floor);
}

#[test]
fn overhead_slab_blocks_bounced_sun_on_the_ground_only_below_it() {
    let slab = Solid {
        center: Vec3::new(0., 0., 4.25),
        half: Vec3::new(3., 4., 0.25),
        rotation: glam::Quat::IDENTITY,
        opacity: 1.,
        lo: Vec3::new(-3., -4., 4.),
        hi: Vec3::new(3., 4., 4.5),
        color: Vec3::ONE,
        lamp: false,
        radius: 6.,
    };
    let depth = sun::Sun::raster(Vec3::Z, 512, &[slab], Grid::new(Quality::Quick).volume);
    assert!(!depth.visible(Vec3::ZERO));
    assert!(depth.visible(Vec3::X * 4.));
    assert!(depth.visible(Vec3::Z * 4.5));
}

#[test]
fn atlas_recovers_the_same_sample_on_both_sides_of_a_brick_boundary() -> Result<(), &'static str> {
    let mut scene = Scene::default();
    scene
        .batch
        .block(Vec3::new(0., 2., 2.), Vec3::splat(1.), [1.; 4]);
    for (quality, n) in [(Quality::Quick, 4u8), (Quality::Quality, 8u8)] {
        let data = for_scene(&scene, Vec3::Z, quality, false);
        let [w, h, _] = data.brick_dims;
        // Split down X=0, Y in [0,4], Z in [0,4]. No other cells touch the 1.2m support.
        assert_eq!(data.report.refined, 2 * (usize::from(n) + 1).pow(3));
        assert_eq!(texel(&data.charts, 0)?, [0; 4]);
        let sample = |cell: usize, local_x: u8| -> Result<[u8; 4], &'static str> {
            let [x, y, lo, hi] = texel(&data.charts, cell + 48 * 24)?;
            let brick = u32::from_le_bytes([x, y, lo, hi]);
            assert_eq!(data.addresses.get(2 + 6 + cell + 48 * 24), Some(&brick));
            let intervals = hi >> 4;
            let z = u16::from_le_bytes([lo, hi & 15]);
            assert_eq!(intervals, n);
            let x = u32::from(x) + u32::from(local_x);
            let y = u32::from(y) + u32::from(n / 2);
            let z = u32::from(z) + u32::from(n / 2);
            texel(&data.bricks, (x + w * (y + h * z)) as usize)
        };
        let left = sample(19, n)?;
        assert_eq!(left, sample(20, 0)?);
        let [_, _, _, near] = left;
        let [_, _, _, far] = sample(20, n)?;
        assert!(near > 40 && far == 0);
    }
    Ok(())
}

#[test]
fn directional_chart_resolves_a_washer_without_darkening_the_opposite_face()
-> Result<(), &'static str> {
    let mut scene = Scene::default();
    scene
        .batch
        .block(Vec3::new(0., 0., 1.), Vec3::new(0.5, 0.5, 0.048), [1.; 4]);
    let bare = for_scene(&scene, Vec3::Z, Quality::Quality, false);
    scene.batch.cylinder(
        Vec3::new(0., 0., 1.027),
        Vec3::new(0.067, 0.067, 0.006),
        glam::Quat::IDENTITY,
        [1.; 4],
    );
    let with = for_scene(&scene, Vec3::Z, Quality::Quality, false);
    let at = |b: &Bake, side: usize, dx: u32| -> Result<[u8; 4], &'static str> {
        let desc = u32::from_le_bytes(texel(&b.charts, bricks::CELLS + 4 + side)?);
        assert_eq!(b.addresses.get(2 + 4 + side), Some(&desc));
        let w = 1 + ((desc >> 22) & 31);
        let h = 1 + (desc >> 27);
        let x = (desc & 2047) + w + w / 2 + dx;
        let y = ((desc >> 11) & 2047) + h / 2;
        texel(&b.charts, (y * b.chart_size + x) as usize)
    };
    let [_, _, _, a] = at(&bare, 1, 0)?;
    let [_, _, _, b] = at(&with, 1, 0)?;
    let [_, _, _, c] = at(&with, 1, 7)?;
    assert!(b + 70 < a && c == a);
    assert_eq!(at(&bare, 0, 0)?, at(&with, 0, 0)?);
    let [r, _, _, _] = at(&with, 1, 1)?;
    assert!(r > 150);
    Ok(())
}

#[test]
fn decode_display_swatches_before_baking_diffuse_light() {
    let mut scene = Scene::default();
    scene
        .batch
        .block(Vec3::ZERO, Vec3::ONE, [0.5, 0.02, 1., 1.]);
    let solid = scene
        .batch
        .surfaces()
        .find_map(Solid::new)
        .unwrap_or_else(|| unreachable!());
    assert!(
        solid
            .color
            .abs_diff_eq(Vec3::new(0.214041, 0.001548, 1.), 0.00001)
    );
}

#[test]
fn farm_lighting_layout_stays_within_the_quality_atlas() {
    let scene = Scene::at(crate::world::Place::Appelbacken);
    let surfaces: Vec<_> = scene.batch.surfaces().collect();
    let physical = asset::receivers(&surfaces);
    let solids: Vec<_> = physical
        .iter()
        .filter_map(|&(_, s)| Solid::new(s))
        .collect();
    let grid = Grid::for_place(scene.place, Quality::Quality);
    let atlas = bricks::Layout::new(&solids, Quality::Quality, grid);
    eprintln!(
        "{} probes in {:?} · {} bytes",
        atlas.used,
        atlas.dims,
        atlas.size()
    );
    assert!(atlas.size() < 100 * 1024 * 1024);
}

#[test]
#[ignore = "Measure uncached full-sized worlds apart from the hot build"]
fn rehearse_all_field_sizes() {
    use crate::world::Place;
    for place in Place::ALL.into_iter().filter(|&p| p != Place::Blueprint) {
        let scene = Scene::at(place);
        let sun = place.lighting().sun();
        let data = for_scene(&scene, sun, Quality::Quality, false);
        let volume = Volume::new(place);
        let prefix = volume.count() + 6 * scene.batch.surfaces().count();
        eprintln!(
            "{} {} · brick dims {:?}, atlas {}×{}",
            place.name(),
            data.report,
            data.brick_dims,
            data.chart_size,
            data.chart_height
        );
        let apron_rows = if place == Place::Varvet {
            assert!(data.floor.is_empty());
            assert_eq!(data.chart_size, apron::WIDTH);
            assert!(data.chart_height > apron::HEIGHT);
            let field = data
                .charts
                .rchunks_exact(4)
                .take((apron::WIDTH * apron::HEIGHT) as usize);
            let mut peaks = [0u8; 4];
            for pixel in field {
                for (peak, &channel) in peaks.iter_mut().zip(pixel) {
                    *peak = (*peak).max(channel);
                }
            }
            assert!(peaks.into_iter().all(|b| b > 128));
            apron::HEIGHT
        } else {
            0
        };
        assert!(data.chart_size <= 2048 && data.chart_height - apron_rows <= 2048);
        assert!(data.charts.len() >= 4 * prefix);
        assert!(data.brick_dims.into_iter().max().is_some_and(|d| d <= 2048));
        assert!(data.bricks.len() < 100 * 1024 * 1024);
        for &at in place.starts() {
            let at = Vec3::from_array(at);
            let mut found = false;
            volume.visit(at - 0.18, at + 0.18, |id| {
                found |= data
                    .charts
                    .as_chunks::<4>()
                    .0
                    .get(id)
                    .is_some_and(|v| v[3] >> 4 == 8);
            });
            assert!(found, "no local refinement around {} {at}", place.name());
        }
    }
}

#[test]
fn imported_awning_shades_the_shop_without_filling_the_aisle() {
    use crate::world::mesh::asset;
    use glam::{Quat, vec3};

    let mut scene = Scene::default();
    let rotation = Quat::from_rotation_z(-0.783);
    let at = vec3(14.1, 21.3, 2.22);
    asset::on_base(
        &mut scene,
        asset::HANDEL_ID,
        at + rotation * vec3(-0.0355, 0.142, 0.),
        Vec3::ONE,
        rotation,
    );
    let draw: Vec<_> = scene.batch.surfaces().collect();
    let pieces: Vec<_> = asset::receivers(&draw)
        .into_iter()
        .filter_map(|(_, s)| Solid::new(s))
        .collect();
    assert_eq!(pieces.iter().filter(|s| s.lamp).count(), 3);
    let blocked = |local: Vec3| {
        let p = at + rotation * local;
        pieces
            .iter()
            .any(|s| !s.lamp && s.closest(p).distance_squared(p) < 1.0e-6)
    };
    assert!(!blocked(vec3(0., 0.91, 1.14)), "air under the canopy");
    assert!(blocked(vec3(0., 0.91, 2.44)), "canvas");
    assert!(blocked(vec3(0., 0.49, 1.14)), "window");
}

#[test]
fn clock_stages_stay_in_each_places_lighting_slots() {
    // Switching to Varvet must not evict Blueprint's quality bake via
    // the shoreline tile slots starting at 50100.
    for place in crate::world::Place::ALL {
        let start = u32::from(place as u8) * 1000;
        let manual = stage_base(place, false);
        let clock = stage_base(place, true);
        assert_eq!(manual, start);
        assert!(clock >= manual + 200 && clock + 199 < start + 500);
    }
}
