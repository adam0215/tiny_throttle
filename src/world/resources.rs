//! Keep the bytes sent to Metal and the release inventory in one place.
//! Each typed read checks the full mip chain at compile time.
// A static slice also serialises its bytes into the crate metadata.
// Keep the literals in function bodies, with one accessor per typed image.
macro_rules! textures {
    ($($name:ident: $ty:ty = $path:literal;)+) => {
        $(pub(super) fn $name() -> &'static $ty {
            include_bytes!($path)
        })+

        #[cfg(feature = "native")]
        fn textures() -> impl Iterator<Item = (&'static str, &'static [u8])> {
            [$((concat!("src/world/", $path), $name().as_slice()),)+].into_iter()
        }
    };
}

textures! {
    coast: [u8; 8_389_632] = "scans/coast.blocks";
    coast_rgba: [u8; 524_256] = "scans/coast.rgba";
    interior: [u8; 2_097_408] = "scans/interior.blocks";
    interior_rgba: [u8; 131_064] = "scans/interior.rgba";
    distance: [u8; 699_136] = "scans/distance.blocks";
    distance_rgba: [u8; 2_796_032] = "scans/distance.rgba";
    bench: [u8; 6_990_720] = "workshop/bench.blocks";
    bench_rgba: [u8; 436_900] = "workshop/bench.rgba";
    tony: [u8; 148 + 48 * 48 * 48 * 4] = "color/tony.dds";
    industrial: super::sky::File = "skies/industrial_sunset.sky";
    evening: super::sky::File = "skies/evening_road_01.sky";
    kloppenheim: super::sky::File = "skies/kloppenheim_06.sky";
}

pub(super) const BENCH_SHADER: &str = include_str!("workshop/bench.wgsl");

/// Validate without opening Metal, audio or the pilot database. This must
/// work when the packaged game has no source checkout beside it.
#[cfg(feature = "native")]
pub fn inventory() -> Result<frottle_workers::assets::Manifest, String> {
    use wgpu::naga::{
        front::wgsl,
        valid::{Capabilities, ValidationFlags, Validator},
    };

    let mut files = frottle_workers::assets::Manifest::default();
    files.audio()?;
    super::mesh::asset::verify(&mut files)?;
    for (path, bytes) in textures().chain(super::SOURCES.iter().copied()) {
        files.add(path, bytes)?;
        if path.ends_with(".sky") {
            let Some([b'F', b'S', b'K', b'2', a, b, c, d]) = bytes.first_chunk().copied() else {
                return Err(format!("Invalid sky header in {path}"));
            };
            if !f32::from_le_bytes([a, b, c, d]).is_finite() {
                return Err(format!("Invalid sun angle in {path}"));
            }
        }
    }
    let lut = tony();
    if !lut.starts_with(b"DDS ")
        || lut.get(84..88) != Some(b"DX10")
        || lut.get(128..132) != Some(&67u32.to_le_bytes())
    {
        return Err("Invalid shared-exponent LUT in src/world/color/tony.dds".into());
    }
    files.add(
        "src/world/color/LICENSE-MIT",
        include_bytes!("color/LICENSE-MIT"),
    )?;
    for (name, source) in [
        ("src/world/workshop/bench.wgsl", BENCH_SHADER),
        ("src/hud.wgsl", include_str!("../hud.wgsl")),
    ] {
        files.add(name, source.as_bytes())?;
        let module = wgsl::parse_str(source).map_err(|e| e.emit_to_string(source))?;
        Validator::new(ValidationFlags::all(), Capabilities::all())
            .validate(&module)
            .map_err(|e| e.emit_to_string(source))?;
    }
    super::material_shaders_validate_for_flight_and_studio()?;
    Ok(files)
}

#[cfg(all(test, feature = "native"))]
#[test]
fn release_inventory_covers_every_model_surface_source_and_sound() -> Result<(), String> {
    let mut report = Vec::new();
    inventory()?.write(&mut report).map_err(|e| e.to_string())?;
    let text = std::str::from_utf8(&report).map_err(|e| e.to_string())?;
    let count = |suffix: &str| text.lines().filter(|l| l.ends_with(suffix)).count();
    assert_eq!(count(".fmp"), super::mesh::asset::CATALOG.len());
    assert_eq!(count(".wgsl"), super::SHADERS.len() + 2);
    assert_eq!(count(".pcm"), 13);
    assert_eq!(count(".sky"), 3);
    assert_eq!(count(".blocks"), 4);
    assert_eq!(count(".rgba"), 4);
    assert_eq!(count(".dds"), 1);
    assert_eq!(count("distance.bin"), 1);
    assert_eq!(count("LICENSE-MIT"), 1);
    Ok(())
}
