# Surface scans

The GPU texture arrays combine procedural paving with [Poly Haven's CC0 materials](https://polyhaven.com/license).
In layer order, each pair holds sRGB albedo and ambient occlusion, then tangent normal XY, roughness and normalized height. Metallic response comes from the finish.

- [weathered brown planks](https://polyhaven.com/a/weathered_brown_planks)
- [brick wall 02](https://polyhaven.com/a/brick_wall_02)
- [rusty metal 02](https://polyhaven.com/a/rusty_metal_02)
- [asphalt 02](https://polyhaven.com/a/asphalt_02)
- [rock face 03](https://polyhaven.com/a/rock_face_03)
- [leafy grass](https://polyhaven.com/a/leafy_grass)
- [roof tiles](https://polyhaven.com/a/roof_tiles)
- [rough plaster broken](https://polyhaven.com/a/rough_plaster_broken)
- [brown mud leaves 01](https://polyhaven.com/a/brown_mud_leaves_01)
- [Dressed granite setts](../../engine/tools/granite.blood), 41 courses across 6.4 m
- [concrete floor 02](https://polyhaven.com/a/concrete_floor_02)
- [forrest ground 01](https://polyhaven.com/a/forrest_ground_01)

Köket and Studio append three material pairs.

- [oak veneer 01](https://polyhaven.com/a/oak_veneer_01)
- [white marble](https://polyhaven.com/a/white_marble), diffuse and ARM only with a flat polished surface
- [rough linen](https://polyhaven.com/a/rough_linen)

## Rebuild the arrays

Flight and Studio read the checked-in arrays. For a rebuild, put each
set of 1K JPG maps in a local folder. Name them `{asset}_diff.jpg`,
`{asset}_nor_gl.jpg`, `{asset}_arm.jpg` and `{asset}_disp.jpg` using
the asset ID from the link. White marble takes just `diff` and `arm`.
Blood generates the granite directly.

Use ImageMagick `magick` for JPEG decoding and Arm `astcenc` 5.7.1 for
compression. Run the desired check from the project root.

```sh
scripts/pack-surfaces /path/to/coast --encoder /path/to/astcenc --verify
scripts/pack-surfaces /path/to/kitchen --interior --encoder /path/to/astcenc --verify
scripts/pack-surfaces --setts --encoder /path/to/astcenc --verify
```

Omit `--encoder` and its argument if `astcenc` is on `PATH`. Omit
`--verify` to replace changed arrays. The `--setts` command updates only
the granite pair in the existing coast arrays. It runs without a source
directory or ImageMagick.

The [packer](../../engine/tools/surfaces.blood) caches each pair in
`target/surface-cache/`. The 64-pixel RGBA fallback starts at the same
mip as the 64-pixel ASTC level. The [runtime atlas](../../engine/surfaces/atlas.blood)
appends [distance profiles](../README.md#distance-profiles-for-metal)
after the final material pair. Run `blood test engine/surfaces/atlas.blood`
to check the layer order at both resolutions.
