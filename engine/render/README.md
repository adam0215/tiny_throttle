# Render and measure Tiny Throttle

Use an Apple Silicon Mac. Start at the workspace root and leave the game, Studio and other GPU workloads closed during timing. `scripts/fly` builds the release before launching. Build diagnostics go to standard error so captures can stream raw RGBA to a pipe.

## Inspect a frame

```sh
scripts/fly --gpu-test
TT_WORLD=varvet scripts/fly --gallery hall
TT_WORLD=appelbacken scripts/fly --gallery stream
TT_WORLD=skaret TT_HOUR=0 scripts/fly --gallery street
TT_WORLD=koket scripts/fly --gallery joinery
TT_WORLD=bergrummet scripts/fly --gallery sump
TT_WORLD=blueprint scripts/fly --capture
scripts/fly --workshop
```

Omit the name after `--gallery` to render every [camera](../world/gallery.blood) in that location. Use `TT_PREVIEW=1` for smaller inspection images. The [game](../../game/host.blood) and [Studio](../studio/README.md) both upload the [prepared scene](prepare.blood) to Metal. Studio keeps the full set of material shaders so a new world, sample or live edit can use a different finish. The game selects [reachable finishes](flight.blood) for the loaded location.

[Blood constructs the Metal library](shaders.blood) from [the shader sources](../../shaders), the place, the finish table, surface layers and the physical wave spectrum. The renderer compiles shaders while the workers bake the scene. The host owns texture uploads, command submission and presentation.

For a new camera pose the [frame kernel](../frame/frustum.blood) tests clusters, then groups of four items using [SIMD](../frame/packets.blood). The low bit comes first so each detail level preserves its original draw order. A [scoped task](culling.blood) can do this while the host prepares light maps and reflections. Each frame borrows a pair of existing scratch buffers. The [draw pass](draw.blood) consumes them after the join. The GPU sees map updates before scene draws because both commands use one queue.

To isolate CPU visibility, run the [gallery trace](../world/visibility_cost_tests.blood). It alternates between the authored cameras for each location and reports mean and p95 over 48 passes per camera. The trace measures culling and draw selection with occlusion enabled. It excludes scene construction, camera setup and GPU commands.

```sh
BLOOD_NO_VERDICT_CACHE=1 blood --frozen test --release --engine native --tag profile --show-output engine/world/visibility_cost_tests.blood
```

The [display pass](../../shaders/display.metal) and [instrument layer](../../shaders/overlay.metal) output linear colour. Metal blends the two and writes sRGB into either the BGRA window or the RGBA capture. All numeric atlases keep linear formats. An offscreen pixel read therefore sees the same transfer function as a pixel in the window.

While the pilot moves the clock, the [preview](capture.blood) uses one shadow map and the sky. Holding an hour still for 160 ms or leaving the menu restores the detailed shadows and local reflections. Moving foliage, rotor wash and boats stay out of the static capture. Varvet and Bergrummet keep electric lights separate from sunlight even with a manual sun. Elsewhere, prepare the location with a clock value for electric lighting. Switching modes there requires a new [lighting table](../lighting/stages.blood).

In Varvet the [quay bake](../lighting/apron.blood) reuses the floor cache. The last 1,024 rows of the 2,048-wide chart atlas store signed clearance with a 20 cm offset, overhead shade, rubber and polish. These channels stay fixed to the 7 m deck in world space. The water pages keep their own layout.

## Inspect wet finishes

Open **Time & weather → Wetness** from the flight menu. The midpoint keeps the authored shoreline, seepage and puddles. Moving towards zero drains low spots. Above the midpoint the [live uniform](uniforms.blood) supplies water without changing the lighting bake. This is a steady state controlled by the slider. It does not integrate rainfall, runoff or drying over time.

```sh
TT_WORLD=varvet TT_WETNESS=1 scripts/fly --gallery patch,primer,tracks,hall
TT_WORLD=skaret TT_WETNESS=0.8 scripts/fly --gallery planks,street,granite
TT_WORLD=appelbacken TT_WETNESS=1 TT_DEBUG=1 scripts/fly --gallery cleats
TT_WORLD=varvet TT_WETNESS=1 scripts/fly --stability patch
TT_CHECK_IMAGES=0 scripts/fly --check-views wetness
```

The last two lanes of each [finish](material.blood) set pore uptake and retained film independently. The [surface shader](../../shaders/flight/regional.metal) combines projected area, roof exposure and local relief. End grain and rust take up water early. Intact paint and bare metal retain the original pigment. On the quay the traffic map and overhead clearance control where water collects. [Loose soil](../../shaders/flight/terrain.metal) absorbs more than a compacted tyre print. The indoor sources are damp varnish, gallery seepage and water on the training floor.

The [optical model](../../shaders/flight/materials.metal) separates absorption from reflection, following [Jensen, Legakis and Dorsey](https://graphics.stanford.edu/~henrik/papers/egwr99/egwr99.pdf). For a diffuse pore under water, the escape cone passes a fraction `q = 1 / 1.333²` of the projected hemisphere. Repeated returns to a pigment of linear reflectance `A` give `A q / (1 − (1 − q) A)` per channel. Interpolate towards this limit with uptake. This approximation neglects the angular variation of transmission inside the pore.

The air–water boundary reflects about 2% at normal incidence. The water–mineral boundary reflects about 0.35% for a mineral index of 1.5. The film and the underlying finish have separate GGX highlights and share one filtered environment lookup. [Lagarde's real-time shading notes](https://seblagarde.wordpress.com/2013/03/19/water-drop-3a-physically-based-wet-surfaces/) motivate keeping absorption, gloss and standing water distinct. For [small drops](../../shaders/flight/stock.metal), the [Bond number](https://web.mit.edu/nnf/education/wettability/gravity.html) scales the stretch along the projected gravity vector. Filter the caps out as their radii fall below the pixel footprint.

Compare the same camera at `TT_WETNESS=0.5` and `1`. Use `TT_DEBUG=1` for pigment, `2` for normals and `3` for effective roughness. The [Metal check](../../game/check_wetness.blood) checks the roughness progression through 80%, restores the midpoint and allows at most one level of residual error per 8-bit channel.

## Record a flight

With FFmpeg on the path, pipe the 1920 × 1080 frames straight to the encoder. Choose a fresh output name for each movie. Motion uses 70 frames per second. The stationary rotor wash experiment uses 60.

```sh
TT_WORLD=koket scripts/fly --capture motion scout | \
  ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1080 -framerate 70 -i - \
  -c:v libx264 -crf 16 -pix_fmt yuv420p -movflags +faststart target/scout.mp4

TT_WORLD=appelbacken scripts/fly --capture wake | \
  ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1080 -framerate 60 -i - \
  -c:v libx264 -crf 16 -pix_fmt yuv420p -movflags +faststart target/wake.mp4
```

To compare a renderer change on the same flight, use `--sequence` twice. The first call records a camera track, a contact sheet and a CSV. Give the second call the track as input. Preserve the first sheet and measurements before repeating the run.

```sh
TT_WORLD=skaret scripts/fly --sequence
mkdir target/skaret-before
cp target/skaret-flight.* target/skaret-before/
TT_WORLD=skaret scripts/fly --sequence target/skaret-before/skaret-flight.track
```

## Check the picture

On Apple Silicon, `blood --frozen test --release --engine native --tag profile engine/surfaces/bake_tests.blood` compares all 42 generated materials and nine levels per material to the uncompressed reference atlas. See the [material tests](../surfaces/bake_tests.blood).

Use `scripts/check --metal` for the full check, a gallery frame from each location and the automated view checks. Set `TT_CACHE=0 TT_CHECK_IMAGES=0` to skip persistent caches and diagnostic PNGs. The gallery still writes one PNG per location.

```sh
TT_CACHE=0 MTL_DEBUG_LAYER=1 scripts/fly --check-views all
TT_CACHE=0 TT_MAP_REPEATS=12 scripts/fly --check-views maps varvet
TT_CACHE=0 TT_CHECK_IMAGES=0 TT_MAP_REPEATS=120 scripts/fly --check-views maps koket island
TT_WORLD=skaret scripts/fly --stability tide
TT_WORLD=koket scripts/fly --window-test
scripts/studio --window-test
```

[View checks](../../game/check_views.blood) accept `reflection`, `wake`, `maps`, `daylight`, `wetness`, `hud`, `switch`, `alignment` and `lab`. Supply a location after the check to restrict it to one eligible world. The switch test visits every world. `maps` compares a single submission, an early submission, the warm cache and the live task path. Supply a gallery camera after `maps WORLD` to hold that exact pose. `TT_MAP_REPEATS` runs the survey or named pose 1 to 120 times. The limit is one level per 8-bit channel. A failure saves the reference and observed images under `target/`. Set `TT_CHECK_IMAGES=0` to skip PNG output for all view checks. The comparisons still run and report the first failed view. For `maps` the report includes the peak difference, number of channels outside tolerance and pixel coordinates. The stability test reprojects the same camera through small shifts and rotations. To inspect distant bevels use `TT_DEBUG=2` for normals, `3` for roughness and `8` for detail levels. The [fillet shader](../../shaders/flight/blueprint.metal) samples both ends of a pixel derivative with the same finish and radius. This keeps thin highlights stable near a material boundary.

The window test uses fresh in-memory settings. It selects a location through the menu and reports submission intervals. Display composition, input polling and the offscreen benchmark have different timing boundaries. `TT_PACING=0` disables adaptive window pacing. `TT_LOW_LATENCY=1` requests two drawables.

## Measure through GPU completion

```sh
for world in blueprint varvet appelbacken skaret koket bergrummet
do
    TT_WORLD="$world" TT_LAPS=3 scripts/fly --bench &&
    scripts/lab budget "target/$world-frames.json" || exit 1
done
```

The [rehearsal](../../game/rehearsal.blood) discards 60 warmup frames per lap and measures 600 frames at 2560 × 1440 with 4× MSAA. The kitchen uses the Tiny Whoop and the other courses use the five-inch quad. The serial measurement starts before simulation and ends after GPU completion. It includes camera, scene and instruments. It excludes physical input and display latency. Mean and nearest-rank p95 must each fit 1/70 second. The lab reports the 60 Hz threshold separately. Keep every failure, including slow individual laps.

`TT_FRAME_TRACE=1` also records nanoseconds through submission and completion in `target/<world>-frames.csv`. The auxiliary `-gpu.csv` separates queue time, the final command buffer and the delay before the CPU observed completion. Earlier maps can overlap encoding. A zero row means the driver did not supply a consistent timestamp pair. Use the complete JSON timings for the budget.

```sh
scripts/check-environments before --laps 3
scripts/check-environments after --against before --laps 3
TT_WORLD=skaret scripts/fly --profile
TT_WORLD=skaret scripts/fly --profile-water piles
scripts/check-lighting
```

Choose fresh names for each run. `target/flights/<name>/<world>/` holds the flight measurements, camera track, contact sheet and summary. A comparison replays the baseline camera for the pictures. `--profile` draws twelve cumulative stages at each of 86 poses, one pose per seven simulation frames. The first stage rotates between poses. The geometry subtotal covers opaque surfaces, foliage, glass and drifting material. The next rows separate terrain, water, grass, sky with hills, and the background floor. Each signed difference uses the same camera. Work may overlap, so a change can be negative. `--profile-water` compares flat water, optics and planar reflection at matching camera poses. The [fluid guide](../review/README.md) describes the separate 60 Hz paced and two-frame tests.

## Compare one setting

| Variable | Values |
| --- | --- |
| `TT_WORLD` | `blueprint`, `varvet`, `appelbacken`, `skaret`, `koket`, `bergrummet` |
| `TT_HOUR` | Decimal hour from 0 to 24 for offscreen jobs |
| `TT_HDR` | 16 uses RGBA16Float for the scene and bloom in both game and Studio. The default uses RG11B10Float |
| `TT_GALLERY_DIR` | Directory for named gallery PNGs, defaults to `target` |
| `TT_GROUNDED` | 1 keeps the drone still in `--window-test` |
| `TT_PACE` | 60 releases each benchmark frame on a fixed 60 Hz clock and enables the trace |
| `TT_STREAM` | 1 measures GPU completion intervals on two alternating targets during an unpaced benchmark |
| `TT_TONE` | 0 Khronos Neutral, 1 AgX, 2 Tony McMapface, 3 Film |
| `TT_REFLECTION` | 0 off, 1 single probe, 2 local probes |
| `TT_WETNESS` | 0 dry, 0.5 authored weather, 1 fully wet |
| `TT_WATER` | 0 flat, 1 optics, 2 planar |
| `TT_STOCHASTIC` | 0 filtered sum, 1 fixed importance sample |
| `TT_DEBUG` | 0 final, 1 albedo, 2 normals, 3 roughness, 4 indirect light, 5 sun, 6 probes, 7 collisions, 8 detail |
| `TT_BLOOM` | 0 off, 1 on |
| `TT_OCCLUSION` | 0 frustum alone, 1 opaque panels |
| `TT_DISTANCE` | 0 disable distance representations, 1 enable them |
| `TT_SMOKE` | 1 lights the stove in Skäret |
| `TT_CACHE` | 0 bypasses disk caches, 1 uses them |

[Options](../../game/options.blood) separates offscreen controls from options shared with the window. To populate the local lighting cache, run `scripts/fly --bake final` or try `scripts/fly --bake quick 32 16` for a specified azimuth and elevation. Use `TT_CACHE=0` for an isolated render when disk space is scarce.

## Lighting and disk usage

The [scene loader](prepare.blood) builds meshes, surface textures and lighting concurrently. [Lighting](../lighting/bake.blood) calculates the local probe layout, ground contacts and reflection candidates while the sky field is prepared. Blood reads the cached visibility, irradiance, ground lighting and face atlas together with `all`. A cache miss triggers computation in dependency order. Once the indirect light is ready, the face atlas and the local 3D texture can finish independently.

[Cache slots](../workers/cache.blood) hold one revision per stage. For fields of at least 16 KiB, Blood tries Zstandard and keeps the compressed version when it saves at least one eighth. For light fields of at least 2 MiB, the workers compress independent 1 MiB frames and concatenate them in order. The reader checks frame boundaries and sizes before assigning separate slices to parallel decoding tasks. It verifies the complete field against the expected length and checksum, so reordered frames cannot silently change the light. A missing, truncated or damaged entry causes the affected stage to be rebuilt. A failed write leaves the previous file intact.

A `--bake` run from the project root writes to `target/lighting` and verifies the result in a second pass. For cold measurements use a fresh working directory with access to `art/` and run the compiled game there. The standalone game keeps its own cache under `~/Library/Caches/Tiny Throttle Blood/lighting`. Set `TT_CACHE=0` for a flight or capture without persistent lighting or terrain caches.
