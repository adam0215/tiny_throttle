# Outdoor skies

The three upper hemispheres come from [Poly Haven](https://polyhaven.com/license) under [CC0](https://creativecommons.org/publicdomain/zero/1.0/). Each source is a sky-only HDR panorama. The landscape, boats and buildings belong to the game world.

| World | Panorama | 4K Radiance source |
| --- | --- | --- |
| Varvet | [Industrial Sunset](https://polyhaven.com/a/industrial_sunset_puresky) | [HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/industrial_sunset_puresky_4k.hdr) |
| Äppelbacken | [Evening Road 01](https://polyhaven.com/a/evening_road_01_puresky) | [HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/evening_road_01_puresky_4k.hdr) |
| Skäret and Köket | [Kloppenheim 06](https://polyhaven.com/a/kloppenheim_06_puresky) | [HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/kloppenheim_06_puresky_4k.hdr) |

Sergej Majboroda photographed Industrial Sunset and Evening Road 01. Greg Zaal photographed Kloppenheim 06. Jarod Guest prepared the sky-only versions.

Flight and Studio read the checked-in sky files. [World preparation](../../engine/render/prepare.blood)
selects the panorama for each location. Blueprint uses an analytic sky.

## Rebuild the panoramas

Place the three original `*_puresky_4k.hdr` files in a local directory.
The [Blood packer](../../engine/tools/skies.blood) expects 4096 × 2048
Radiance RGBE files, top row first. From the project root, check the
existing packs with Arm `astcenc` 5.7.1.

```sh
scripts/pack-skies /path/to/inputs /path/to/astcenc --verify
```

Omit the encoder path if `astcenc` is on `PATH`. Omit `--verify` to
replace changed packs. The cache in `target/sky-cache/` keys each panorama
by source content, encoder version and packing code.

Each file stores the sine of the measured solar elevation, four ASTC 8×8
levels from 4096 × 1024 down to 512 × 128 and a 512 × 128 RGBA fallback.
Logarithmic RGB stores scene-linear values from zero to nine. The packer
averages linear radiance before encoding each level.

The sun starts on the central meridian. A monotone mapping moves it to the
authored elevation while keeping the horizon level. The [diffuse light
integral](../../engine/render/sky.blood) uses the fallback to project the
sky onto the first four real spherical harmonics. The camera, reflection
probes and water sample one linear HDR cube. A directional light supplies
the solar disc and cast shadows.

Test Radiance decoding, mip filtering and the elevation mapping, then
inspect the reflection under a low sun in [Studio](../../engine/studio/README.md).

```sh
blood test engine/tools/skies.blood engine/render/sky.blood
scripts/studio render 'world skaret; fly -79 2 12 -40 10; bake final'
```
