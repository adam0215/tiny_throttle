# Frottle Studio

Run `scripts/studio` at the workspace root on an Apple Silicon Mac. One window per checkout listens on a local socket under `target/`. Studio keeps adjustments in memory until you save. It leaves the game world, pilot database, audio and controller untouched.

## Inspect a scene

Drag to orbit, middle-drag to pan and scroll or pinch to zoom. Double-click or press **R** to restore the camera. **1–4** select views. **Backspace** resets the preview and **Esc** quits.

- **Model** inspects the airframe. Click the aircraft name to switch models. The camera and propeller diameter follow the selected airframe. Use **B** to switch between the studio and the active location. The low RPM range makes individual blades easy to follow.
- **Material** previews a finish on a sphere and slab, the airframe or the world. Open **Finishes** to choose a material, then adjust its tint, roughness, metallic response, normal strength, scale and wear.
- **World** holds up to 32 modules for each location. Click the palette name, then choose **Structures** or a **Models** page. Reopening the palette returns to the selected module. Use **Add** near the launch or right-click a visible surface. Picking uses the flight terrain and collision shapes. Click a placed module to select it by its oriented bounds. Use **Prev** and **Next** for overlapping selections. Edit position, dimensions and yaw with the sliders. The orange outline follows the selected object during a drag. Releasing it triggers one background bake. You can move the camera and continue editing while the worker runs. An obsolete result is discarded before reaching Metal. **Undo** rolls back one placement, deletion or transform at a time. Press **F** to fly, drag to aim, move with **WASD**, descend with **Q**, ascend with **E** and hold **Shift** for speed.
- **Lighting** controls the sun, colour temperature, exposure, fog, indirect light, shadows, bloom and tone mapping. Open **Probes** to edit the position and influence radius of each reflection probe, switch reflection modes or change stochastic local lights. Click a diamond in the viewport to select a probe. Its orange box marks the outer limit of its local influence. When only a probe moves, releasing it refreshes reflections and retains the current static bake. The guides only appear in the inspector and `proof` captures. A sun angle change leaves the static maps stale until **Quick bake** or **Final bake**. Use Quick to iterate and Final to inspect the result.

**Save 1** and **Save 2** remember views and locations. Use **Set A** to pin the current setup, change the scene, then press **Tab** to compare variants from the same camera. **P** enables continuous redraw. The panel reports presentation intervals and CPU submission time in 30-frame batches against the 14.29 ms frame budget. Profiling needs a live window.

## Visit a location

Choose **World** and click the location name or press **M** to cycle through Blueprint, Varvet, Äppelbacken, Skäret, Köket and Bergrummet. Click a camera name for the same framing as a game capture. The camera list appears when the location has no placed modules. Use `shot NAME` at any time.

Press **L** to cycle through the launch points. **T** plays or pauses a twelve-second pass through the selected lane. Each location keeps its own camera, placements, undo history, sun, material, time and six reflection probes. The world does a quick bake when you switch.

The [shared gallery](../world/gallery.blood) lists all named camera angles. `TT_WORLD=skaret scripts/fly --listen pier` writes 48 kHz stereo ambience from the same camera. Omit the camera name for a complete flight with motors and early reflections.

Use `shot splash` at any water location to inspect a simulated drop. The current course, including placed objects, determines the impact. Adding a platform can intercept the drop. Undo restores the splash. The default frame shows the first spray 118 ms later. Scrub with `time 0.4`, `time 0.6` and `time 1.1` to compare approach, ejection and the trailing ripple.

**Sun & Sky** bakes a [photographic sky](../../art/skies/) for each outdoor location. The azimuth and elevation controls move the bright region, diffuse fill and reflections together. Blueprint keeps its procedural cloud deck. In Bergrummet the fluorescent tubes and emergency lamps stay on at every hour.

## Match the game settings

The window, `render` and `proof` share four switches that accept `0` or `1`. The open editor keeps its original options through scene loads, resets and shader reloads. Run `scripts/studio get` to see the active values in `cache`, `occlusion`, `distance` and `smoke`. Set `TT_HDR=16` at launch to inspect the scene and bloom in RGBA16Float. The `hdr` field reports `rgba16f` or the default `rg11b10f`. These settings stay out of exported scenes.

| Option | Default | Effect |
| --- | --- | --- |
| `TT_CACHE` | 1 | Reuse lighting, surface and terrain data in `target/lighting` |
| `TT_OCCLUSION` | 1 | Skip geometry hidden behind opaque panels |
| `TT_DISTANCE` | 1 | Use the distant scenery atlas where the location supports it |
| `TT_SMOKE` | 0 | Light a chimney in Skäret. Other locations keep smoke off |

For a close view above the village, compare the same command with `TT_SMOKE=0`. A still simulates up to four seconds of rising smoke before the chosen frame. At `time 0` the fire has just started.

```sh
TT_SMOKE=1 scripts/studio proof 'world skaret; fly -5.776 15.987 14.700 99.36 -14.14; zoom 1.56; time 4'
```

## Render without opening a window

These commands start from defaults, render with Metal and replace the previous output. They work alongside a running editor.

```sh
scripts/studio render -40 24 1.2
scripts/studio render 'world skaret; shot harbour; time 3'
scripts/studio render 'world skaret; shot rollers'
scripts/studio proof 'drone whoop; orbit -45 34; zoom 1.12'
scripts/studio proof 'world varvet; launch 2; tour 5.25'
scripts/studio proof 'world bergrummet; launch 5; tour 6.0'
scripts/studio proof 'world appelbacken; shot barn; workspace lighting; probes on'
scripts/studio proof 'workspace world; place Tractor 5 4 1.5 2.4 4 3 -23; focus'
scripts/studio proof 'world skaret; place Tugboat 38 -50 5.186 20.887 7.762 13.932 8; focus'
scripts/studio proof 'workspace material; material steel; set wear 0.6'
scripts/studio proof 'workspace world; place Gate 5 4 3 0.8 9 6 -23; focus; debug collision'
scripts/studio proof 'workspace lighting; probes on; probe 3 6 8 4 1.4; set bloom 0.6'
scripts/studio render 'workspace lighting; tone agx; sun 68 14; bake final'
```

`scripts/studio --panels` writes each isolated inspector at twice its logical size to `target/studio-panel-*.png` without baking the world.

`render` writes a clean 1920 × 1440 image to `target/model.png`. `proof` includes the Rune panel in `target/studio-proof.png` at 1770 × 1080. Both accept a command script, three camera numbers (yaw, elevation, zoom) or `load` for the last saved setup.

## Control the open editor

Use `scripts/studio get` or call the already built executable directly. Both use the last built client while the window is open so a failed source edit leaves the command channel available.

```sh
studio=target/frottle-studio
"$studio" 'workspace lighting; sun 68 14; bake quick'
"$studio" get
"$studio" capture
"$studio" save
```

`capture` replaces `target/studio.png` with the current Metal view and Rune layer. `save` writes a replayable script to `target/studio.scene`, including camera bookmarks and each visited location's geometry, material, lighting and probe positions. `load` restores it and runs a quick bake. The panel offers the same actions under **Save scene** and **Load scene**. Studio processes panel and socket saves in order. It checks that each script can replay before replacing the previous file and finishes pending saves on close.

Use `scripts/studio export` to print the replay script. Both `get` and `export` leave keyboard movement and active slider drags alone. Undo history stays in the session. Switching locations clears the A/B reference.

For live edits, write commands to `target/studio.edit` while Studio is open. Separate commands with newlines or semicolons. Use `#` for comments. Studio validates each batch before applying it. Invalid input preserves the last good preview. Scripts are limited to 64 KiB. Send `capture`, `save`, `export`, `load`, `shaders`, `reload`, `scenery` and `quit` individually over the socket.

| Command | Effect |
| --- | --- |
| `get` | Read JSON state including revision, colliders, bake time, cache hits, stale flag and profiling samples |
| `world koket` | Visit blueprint, varvet, appelbacken, skaret, koket or bergrummet. Swedish spellings work too |
| `launch 1`, `shot harbour` | Select a numbered start or a named camera. Varvet has `launch 4` (Container run). Äppelbacken has `launch 4` (Woodland) and `launch 5` (Mill bridge). Bergrummet has `launch 5` (Turbine hall) and `launch 6` (Lift shaft) |
| `tour on`, `tour off`, `tour 3.5` | Play, pause or seek to a time from 0 to 12 seconds |
| `time 4` | Freeze the environment at the specified time in seconds without moving the camera |
| `workspace model` | Choose model, material, world or lighting |
| `drone scout`, `drone whoop`, `drone freestyle` | Inspect Scout 65, Tiny Whoop 65 or the five-inch quad |
| `view three-quarter` | Frame the three-quarter, front, side or top view |
| `orbit YAW ELEVATION`, `offset X Y Z`, `zoom FACTOR` | Use degrees from +X toward +Y, focus offset in metres and magnification from 0.52 to 5 |
| `fly X Y Z YAW PITCH`, `free on` | Set a world camera in metres and degrees (+X at zero, positive pitch looks up) or toggle free flight with on/off |
| `bookmark save a`, `bookmark recall b` | Save or recall view a or b |
| `scene studio`, `scene skaret` | Choose the studio or any location as the model backdrop |
| `diameter MM`, `rpm SPEED`, `phase DEGREES` | Set diameter (19–31 mm on either ducted quad, 76–127 mm for freestyle), speed (0–360 RPM) or stop at a repeatable angle (0–360°) |
| `sample swatch` | Inspect swatch, model or world |
| `material steel` | Select enamel, orange, LED, steel, lacquer, aluminium, concrete, rubber, epoxy, reflective, zinc, glass, opal, wood, brick, patina, asphalt, rock, leaves, tiles, plaster, gravel, boards, grass, cobbles or water. Use authored to clear the override |
| `tint R G B`, `set wear VALUE` | Set RGB components in 0–1 or edit roughness, metallic, normal, scale or wear |
| `palette Gate`, `place X Y` | Select a module and place it on the ground at its authored size |
| `place NAME X Y Z W D H YAW` | Set centre and local full dimensions in metres, yaw in degrees. Omit yaw for 0°. Omit the name to use the selected palette entry |
| `select INDEX`, `focus`, `set width VALUE` | Select an object by number starting at 1 and frame it. Edit x, y, z, width, depth, height or yaw |
| `delete`, `clear`, `undo` | Remove the selection or all objects. Undo up to 32 object edits, including individual removals during clear |
| `probes on`, `probe INDEX X Y Z RADIUS` | Show the probe panel and move a probe (1–6) in metres. Radius multiplies influence from 0.1× to 4× |
| `probe INDEX`, `probe reset` | Select a probe and restore its authored settings |
| `bloom off`, `set bloom VALUE` | Toggle bloom with on/off or set its strength from 0× to 3× |
| `sun AZIMUTH ELEVATION`, `set exposure VALUE` | Set angles in degrees or adjust temperature (K), exposure, fog, indirect or softness |
| `tone neutral`, `reflection local`, `stochastic off` | Choose neutral, agx, tony or film. Set reflections to off, single or local. Toggle stochastic local lights with on/off |
| `bake quick`, `bake final` | Refresh static lighting |
| `debug shaded` | Inspect shaded, albedo, normals, roughness, indirect, sun, probes, collision or LOD |
| `profile on`, `profile off` | Collect or stop frame timing |
| `reference`, `compare` | Pin a variant or swap variants |
| `reset`, `quit` | Restore all preview values or close the window |

The [module library](../world/design_library.blood) supplies the palette alongside the plain Block. It includes Gate, Deck, Tower, Rail, Practice, Light, Drain, Pillar, Grate, Beam, Truss, Vent, Spot, Plate, Channel and Tube. The [asset catalogue](../workers/fmp_catalog.blood) adds imported models such as Tractor to the same palette. Angled modules keep their oriented colliders. Fine decoration remains passable.

## Live scenery edits

Saving Blood files in [the world directory](../world/) or the [scenery exporter](../scenery/) builds a fresh set of surfaces and collision shapes. Use `scripts/studio scenery` for the same operation. The worker runs `blood --frozen run scenery.main` inside the checkout. Use live reload only with trusted source files.

Studio validates all locations together and keeps the previous revision on failure. Accepted edits retain the camera, placements, probes and bake quality. Restart Studio after changing terrain functions, launch points, probe defaults, gallery cameras, location settings, placement constructors or the compiled model catalogue. These files supply data and behaviour that the running editor keeps in memory.

## Live shader edits

Save a Metal file under [shaders](../../shaders/) to rebuild the [flight pipelines](../render/shaders.blood) and the [inspector](../../shaders/studio.metal) together. Run `scripts/studio shaders` for a synchronous rebuild. A rejected edit leaves the previous pipeline active. Successful reloads retain the current camera, model, placements, probes and bake quality. Check the launching terminal for details and `get` for `shader_error`. Run the private socket and Metal regression with a hidden, non-focusable test window.

```sh
scripts/studio --window-test
scripts/studio --window-test reload
TT_SMOKE=1 TT_DISTANCE=0 TT_OCCLUSION=0 scripts/studio --window-test
```

These commands exercise all four workspaces, visit each location, reject a malformed batch and compare pixels before and after a failed and repaired shader. `reload` also compiles and installs the aircraft and scenery exporters. The test owns a separate socket and closes its window automatically.

## Editing the model

Start at [the freestyle frame](../models/airframe.blood) or [the whoop](../models/whoop.blood). Studio watches Blood files under `engine/models/` and [the drone specifications](../flight/drone.blood). Saving runs `blood --frozen run models.main` using [the aircraft exporter](../models/export.blood) in this checkout.

The exporter sends indexed triangles, surface classes, shaft pivots and the FPV draw range. The editor validates each packet before replacing the GPU buffers. A successful reload increments `revision`, preserves the view and invalidates the aircraft shadow map. Adjusting diameter only changes a uniform. Restart after changing flight specifications that affect camera placement or stock diameter so the controls match the geometry. Use `reload` for a synchronous check. Compiler errors appear in the launching terminal.

Changes to pipeline layouts, the shader file list, packet layout or editor code require a restart. Test those with `scripts/studio proof` first. The model uses millimetres. See [the model primitives](../models/forms.blood) for dimensions and draw order.
