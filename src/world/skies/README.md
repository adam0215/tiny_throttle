# Outdoor skies

The three upper hemispheres come from [Poly Haven](https://polyhaven.com/license) under [CC0](https://creativecommons.org/publicdomain/zero/1.0/). Each source is a sky-only HDR panorama. The landscape, boats and buildings belong to the game world.

| World | Panorama | 4K Radiance source |
| --- | --- | --- |
| Varvet | [Industrial Sunset](https://polyhaven.com/a/industrial_sunset_puresky) | [HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/industrial_sunset_puresky_4k.hdr) |
| Äppelbacken | [Evening Road 01](https://polyhaven.com/a/evening_road_01_puresky) | [HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/evening_road_01_puresky_4k.hdr) |
| Skäret | [Kloppenheim 06](https://polyhaven.com/a/kloppenheim_06_puresky) | [HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/kloppenheim_06_puresky_4k.hdr) |

Sergej Majboroda photographed Industrial Sunset and Evening Road 01. Greg Zaal photographed Kloppenheim 06. Jarod Guest prepared the sky-only versions.

Keep the three source files in a local directory with their original filenames. Run `scripts/pack-skies INPUT_DIRECTORY PATH_TO_ASTCENC` from the workspace root with Rust and astcenc 5.7.1. The script caches each encoded panorama under `target/sky-cache` based on its content, encoder version and packing code. Flight and Studio use the checked-in sky files directly.

Use `scripts/pack-skies INPUT_DIRECTORY --encoder PATH_TO_ASTCENC --verify` to check the shipped skies. This requires Python 3 and uses only its standard library. The decoder reads the upper hemisphere, validates the Radiance rows and filters in linear light. A cache entry needs a matching length and SHA-256 digest. All three panoramas must bake successfully before any replacement.

Each file stores the measured sun elevation, four 8×8 ASTC mip levels from 4096 × 1024 down to 512 × 128, and a 512 × 128 RGBA fallback. Logarithmic RGB stores scene-linear values from zero to nine, avoiding a shared exponent across colourful clouds. Each mip averages linear radiance before encoding. The fallback also feeds a CPU integral of diffuse sky light against the first four real spherical harmonics.

The sun starts on the central meridian. A monotone mapping moves it to the authored elevation without tilting the horizon. Both the diffuse integral and the cubemap bake apply the same mapping. The camera, reflection probes and water sample the same linear HDR cube. A separate directional key supplies the solar disc and cast shadows.

Inspect a low-sun reflection with `cargo studio render 'world skaret; fly -79 2 12 -40 10; bake final'`. Run `cargo test --locked --features native --lib world::sky` to check the elevation mapping and illumination under rotation.
