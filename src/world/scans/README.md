# Surface scans

The GPU texture arrays are derived from [Poly Haven's CC0 materials](https://polyhaven.com/license).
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
- [cobblestone floor 05](https://polyhaven.com/a/cobblestone_floor_05)
- [concrete floor 02](https://polyhaven.com/a/concrete_floor_02)
- [forrest ground 01](https://polyhaven.com/a/forrest_ground_01)
- [Red Sand](https://polyhaven.com/a/red_sand)
- [Cliff Side](https://polyhaven.com/a/cliff_side)

Flight and Studio read the included arrays directly. To rebuild with Python, Pillow, NumPy and astcenc 5.7.1, export the 1K JPG diffuse, OpenGL normal, ARM and displacement maps as `{asset}_{diff,nor_gl,arm,disp}.jpg` under a local folder. Run `scripts/pack-surfaces FOLDER --encoder PATH_TO_ASTCENC`. Changed surfaces are compressed separately. The 64-pixel fallback uses the same mip chain.
