# Workshop

Run `scripts/fly --workshop` to capture the approach, three aircraft and
tuning pages. In the Drones menu, move the right stick or hold J or L to
orbit the bench. Select a model to fly it, or move right and select its
tuning button.

## Geometry and light

The [aircraft and tools](../../engine/models/README.md) share a millimetre
builder. A 730 × 370 × 3 mm ESD mat supports all three aircraft. When moving a
model, adjust [its stand](../../engine/render/crane.blood) and check that
the lowest point of its cage or skids agrees with the flight profile.

The [renderer](../../engine/render/workbench.blood) projects two shadows
from the lamp and the open garage door. A third projection from below the
bench measures clearance for contact shadows. Each aircraft has four
self-shadow projections. A 2048 × 1024 table texture holds stationary light
and contact terms across visits. [Leaving the picker](../../game/bench.blood)
releases the depth and lens targets.

The camera moves closer to smaller aircraft. Changing the selection
mid-pan preserves position and velocity. The [lens pass](../../shaders/workshop.metal)
uses depth and both camera poses over a 1/48 second exposure. Inspect the
fine spring under the lamp at entry, the near tools during a fast pan and
the ESD mat under the Whoop at rest.

```sh
blood test engine/models engine/render/crane.blood
```

## Rebuild the textures

The five layers in `bench.blocks` and `bench.rgba` share this order.

1. The distant garage and garden, an original AI-generated background.
2. The worn ESD pad, an original AI-generated overhead material.
3. [Wood Table by Dimitrios Savva](https://polyhaven.com/a/wood_table),
   diffuse and ambient occlusion under [CC0](https://polyhaven.com/license).
4. The same scan's OpenGL normal XY, roughness and height.
5. [Original equipment labels](labels.svg), including spare flight packs,
   solder reel and iron display. [The bench builder](../../engine/models/bench.blood)
   sets their UV coordinates.

Keep `garage.png`, `mat.png` and the four 2K JPGs
`wood_table_{diff,arm,nor_gl,disp}.jpg` in a local source directory.
The [Blood packer](../../engine/tools/workshop.blood) uses ImageMagick
`magick` to read the images and labels, then Arm `astcenc` 5.7.1 to
encode the 2048-pixel mip chains as ASTC 8×8. It also writes a 128-pixel
RGBA fallback. Surface UVs restore each image's aspect ratio.

```sh
scripts/pack-workshop /path/to/inputs --encoder /path/to/astcenc --verify
```

Omit `--encoder` and its argument if `astcenc` is on `PATH`. Omit
`--verify` to replace changed packs. Flight uses the checked-in ASTC file.

## Record and measure

The [workshop rehearsal](../../game/workshop.blood) covers selections,
reversals, orbits and tuning pages. Each timing lap warms up for 60 frames,
then measures 600 frames through GPU completion at 2560 × 1440 with 4× MSAA.
Set `TT_RECORD=1` to include the debug writer under `target/recordings-test/`.

```sh
TT_LAPS=3 scripts/fly --workshop bench
scripts/lab budget target/workshop-frames.json
```

Inspect a timed frame using a separate replay. Sample 1 of every measured
lap corresponds to video frame 60 counting from zero. The timing file
stays unchanged.

```sh
scripts/fly --workshop replay | ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1080 -framerate 70 -i - -c:v libx264 -crf 16 -pix_fmt yuv420p -movflags +faststart target/workshop-replay.mp4
```

For a nine-second preview, follow the camera to the Whoop, orbit the
bench and inspect Scout's tuning page.

```sh
scripts/fly --workshop motion | ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1080 -framerate 30 -i - -c:v libx264 -crf 16 -pix_fmt yuv420p -movflags +faststart target/workshop.mp4
```

## Blender layout

[layout.blend](layout.blend) is a neutral Blender 5.3.1 file. It supplies
the default workspace, data definitions and examples of Blender's data
blocks. The [Blood writer](../../engine/art/blend_blocks.blood) checks its
size and checksum before using those offsets. It emits fresh meshes,
materials and object links for [each workbench](../README.md#open-a-native-blender-workbench)
and the nine assembly views. The game bundle leaves this file out.

Keep the template unchanged when editing a model. Save your own project
under `target/` or elsewhere. To update the template, compare the block
headers and [Blender DNA](https://developer.blender.org/docs/features/core/dna/)
with the writer, then open all 19 exports in Blender. Verify the polygons,
material slots, parenting, camera, lights and collision visibility before
changing the accepted checksum.
