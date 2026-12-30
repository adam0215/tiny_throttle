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
- Dressed granite setts, 41 courses across 6.4 m. Rebuild just this pair with `scripts/pack-surfaces --setts --encoder PATH_TO_ASTCENC`.
- [concrete floor 02](https://polyhaven.com/a/concrete_floor_02)
- [forrest ground 01](https://polyhaven.com/a/forrest_ground_01)

Köket and Studio append three material pairs. Use the same command below with `--interior` and the following maps.

- [oak veneer 01](https://polyhaven.com/a/oak_veneer_01)
- [white marble](https://polyhaven.com/a/white_marble), diffuse and ARM only with a flat polished surface
- [rough linen](https://polyhaven.com/a/rough_linen)

Flight and Studio read the included arrays directly. To rebuild with Python, Pillow, NumPy and astcenc 5.7.1, export the 1K JPG diffuse, OpenGL normal, ARM and displacement maps as `{asset}_{diff,nor_gl,arm,disp}.jpg` under a local folder. Run `scripts/pack-surfaces FOLDER --encoder PATH_TO_ASTCENC`. Changed surfaces are compressed separately. The 64-pixel fallback uses the same mip chain.

Use `--verify` to compare either array pair without changing the shipped files. This also works with `--interior` or `--setts`. A cache hit needs both the expected lengths and matching SHA-256 digests. The cache key includes the recipes, source bytes and tool versions.

Run `scripts/check-astc --encoder PATH_TO_ASTCENC` to measure 4×4 block compression of the separate procedural atlas. It exports the same 40 layers and nine mip levels used by Metal. Per-channel errors and combined PSNR go to `target/astc-test/metrics.json`.
