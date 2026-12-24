# Workshop

The picker draws the flight meshes together on one 730 × 370 × 3 mm ESD mat. The table, cabinet, lamp and loose parts share the millimetre builder from `mesh/forms.rs`. The plane behind the bench is 1.76 m from the origin. Its garage door also supplies the direction of the warm rim light.

Two shadow maps project the tools and aircraft onto the worktop from the lamp and the open garage door. A third looks up through the bench and measures clearance for contact shadows. Each aircraft has a self-shadow with four projections. The camera reuses all shadows, including during selection. Exiting the picker releases the self-shadow maps and the lens depth buffer.

Run `cargo fly --workshop` to capture entry, the approach, each aircraft and its tuning pages. Move the right stick or hold J or L to orbit. Press right on the D-pad and A to tune a row. Press A on its name to fly it. When adding a model, place it with `stand` and include the lowest part of its cage or skids in `ground_height_m`.

The camera follows a continuous arc across the same mat and moves closer to smaller aircraft. Redirecting it mid-whip carries over its position and velocity. The field of view stays fixed during a change at the bench. Each pixel uses its depth and the camera poses at both ends of a 1/48 second exposure to integrate motion. Rune draws the list after this pass.

The motion rehearsal sends nine seconds of 1080p RGBA to standard output. It moves to the Whoop, orbits, then checks Scout and opens its tuning page. The checkmark stays on Scout as the cursor returns to the five-inch quad.

```sh
cargo fly --workshop motion | ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1080 -framerate 30 -i - -c:v libx264 -crf 16 -pix_fmt yuv420p -movflags +faststart target/workshop.mp4
```

## Texture pack

Flight does not need the raw inputs. The GPU array contains the following layers in order.

1. The distant garage and garden, an original AI-generated background.
2. The worn ESD pad, an original AI-generated overhead material.
3. [Wood Table by Dimitrios Savva](https://polyhaven.com/a/wood_table), diffuse and ambient occlusion under [CC0](https://polyhaven.com/license).
4. The same scan’s OpenGL normal XY, roughness and height.
5. [Original equipment labels](labels.svg), including the spare flight packs, solder reel and iron display.

For an art rebuild, put `garage.png`, `mat.png` and the four 2K Poly Haven JPG maps `wood_table_{diff,arm,nor_gl,disp}.jpg` in a local source folder. Use ImageMagick, Python with NumPy and Pillow, and astcenc 5.7.1.

```sh
scripts/pack-workshop references/workshop --encoder /path/to/astcenc
```

The square storage is restored to the dimensions of each surface by its UVs. The 8×8 ASTC file contains 2048-pixel mip chains. The 128-pixel RGBA fallback works on adapters without the optional compression feature.
