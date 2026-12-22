use super::*;

fn texel(tex: &[u8], index: usize) -> Result<[u8; 4], &'static str> {
    tex.as_chunks::<4>()
        .0
        .get(index)
        .copied()
        .ok_or("missing texel")
}

#[test]
fn lighting_covers_the_volume_and_recessed_lamps() -> Result<(), &'static str> {
    let grid = Grid::new(Quality::Quick);
    let bake = bake(Vec3::new(1., 0.62, 0.34), Quality::Quick, false);
    println!("{}", bake.report);
    assert_eq!(bake.irradiance.len(), 4 * grid.probes());
    assert_eq!(bake.direction.len(), 4 * grid.probes());
    assert_eq!(bake.floor.len(), 4 * grid.pixels());
    assert!((1..grid.probes()).contains(&bake.report.refined));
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
    assert_eq!(same.report.hits, 4);
    assert_eq!(changed.report.hits, 2);
    assert_eq!(first.irradiance, same.irradiance);
    assert_eq!(first.floor, same.floor);
    assert_eq!(first.direction, changed.direction);
    assert!(first.irradiance != changed.irradiance);
    assert!(first.floor != changed.floor);
    std::fs::remove_dir_all(root)
}

#[test]
fn quality_bake_is_repeatable() {
    let sun = Vec3::new(1., 0.62, 0.34);
    let a = bake(sun, Quality::Quality, false);
    let b = bake(sun, Quality::Quality, false);
    println!("{}", a.report);
    assert!(a.report.probes > Grid::new(Quality::Quick).probes());
    assert!(a.irradiance == b.irradiance && a.direction == b.direction && a.floor == b.floor);
}

#[test]
fn overhead_slab_blocks_bounced_sun_on_the_ground_only_below_it() {
    let slab = Solid {
        lo: Vec3::new(-3., -4., 4.),
        hi: Vec3::new(3., 4., 4.5),
        color: Vec3::ONE,
        lamp: false,
        radius: 6.,
    };
    let depth = sun::Sun::raster(Vec3::Z, 512, &[slab]);
    assert!(!depth.visible(Vec3::ZERO));
    assert!(depth.visible(Vec3::X * 4.));
    assert!(depth.visible(Vec3::Z * 4.5));
}
