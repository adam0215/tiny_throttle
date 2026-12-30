# Frottle Studio

Run `cargo studio` at the workspace root on an Apple Silicon Mac. One window per checkout listens on a local socket under `target/`. Studio keeps adjustments in memory until you save. It leaves the game world, pilot database, audio and controller untouched.

## Inspect a scene

Drag to orbit, middle-drag to pan and scroll or pinch to zoom. Double-click or press **R** to restore the camera. **1–4** select views. **Backspace** resets the preview and **Esc** quits.

- **Model** inspects the airframe. Click the aircraft name to switch models. The camera and propeller diameter follow the selected airframe. Use **B** to switch between the studio and the active location. The low RPM range makes individual blades easy to follow.
- **Material** previews a finish on a sphere and slab, the airframe or the world. Open **Finishes** to choose a material, then adjust its tint, roughness, metallic response, normal strength, scale and wear.
- **World** holds up to 32 modules for each location. Click the palette name, then choose **Structures** or a **Models** page. Reopening the palette returns to the selected module. Use **Add** near the launch or right-click a visible surface. Picking uses the flight terrain and collision shapes. Click a placed module to select it by its oriented bounds. Use **Prev** and **Next** for overlapping selections. Edit position, dimensions and yaw with the sliders. The orange outline follows the selected object during a drag. Releasing it triggers one quick bake. **Undo** rolls back one placement, deletion or transform at a time. Press **F** to fly, drag to aim, move with **WASD**, descend with **Q**, ascend with **E** and hold **Left Shift** for speed.
- **Lighting** controls the sun, colour temperature, exposure, fog, indirect light, shadows, bloom and tone mapping. Open **Probes** to edit the position and influence radius of each reflection probe, switch reflection modes or change stochastic local lights. Click a diamond in the viewport to select a probe. Its orange box marks the outer limit of its local influence. The guides only appear in the inspector and `proof` captures. A sun angle change leaves the static maps stale until **Quick bake** or **Final bake**. Use Quick to iterate and Final to inspect the result.

**Save 1** and **Save 2** remember views and locations. Use **Set A** to pin the current setup, change the scene, then press **Tab** to compare variants from the same camera. **P** enables continuous redraw. The panel reports presentation intervals and CPU submission time in 30-frame batches against the 14.29 ms frame budget. Profiling needs a live window.

## Visit a location

Choose **World** and click the location name or press **M** to cycle through Blueprint, Varvet, Äppelbacken, Skäret and Köket. Click a camera name for the same framing as a game capture. The camera list appears when the location has no placed modules. Use `shot NAME` at any time.

Press **L** to cycle through the launch points. **T** plays or pauses a twelve-second pass through the selected lane. Each location keeps its own camera, placements, undo history, sun, material, time and six reflection probes. The world does a quick bake when you switch.

The [shared gallery](../../src/world/places.rs) lists all named camera angles. `TT_WORLD=skaret cargo fly --listen pier` writes 48 kHz stereo ambience from the same camera. Omit the camera name for a complete flight with motors and early reflections.

Use `shot splash` at any water location to inspect a simulated drop. The default frame shows the first spray 118 ms after impact. Scrub with `time 0.4`, `time 0.6` and `time 1.1` to compare approach, ejection and the trailing ripple.

**Sun & Sky** bakes a [photographic sky](../../src/world/skies/README.md) for each outdoor location. The azimuth and elevation controls move the bright region, diffuse fill and reflections together. Blueprint keeps its procedural cloud deck.

## Render without opening a window

These commands start from defaults and replace the previous output. They work alongside a running editor.

```sh
cargo studio --panels
cargo studio render -40 24 1.2
cargo studio render 'world skaret; shot harbour; time 3'
cargo studio proof 'drone whoop; orbit -45 34; zoom 1.12'
cargo studio proof 'world varvet; launch 2; tour 5.25'
cargo studio proof 'world appelbacken; shot barn; workspace lighting; probes on'
cargo studio proof 'workspace world; place Tractor 5 4 1.5 2.4 4 3 -23; focus'
cargo studio proof 'world skaret; place Tugboat 38 -50 5.186 20.887 7.762 13.932 8; focus'
cargo studio proof 'workspace material; material steel; set wear 0.6'
cargo studio proof 'workspace world; place Gate 5 4 3 0.8 9 6 -23; focus; debug collision'
cargo studio proof 'workspace lighting; probes on; probe 3 6 8 4 1.4; set bloom 0.6'
cargo studio render 'workspace lighting; tone agx; sun 68 14; bake final'
```

`cargo studio --panels` writes each Rune inspector at 2× scale to `target/studio-panel-*.png`. It skips scene loading and lighting.

`render` writes a clean 1920 × 1440 image to `target/model.png`. `proof` includes the Rune panel in `target/studio-proof.png` at 1770 × 1080. Both accept a command script, three camera numbers (yaw, elevation, zoom) or `load` for the last saved setup.

Use `TT_SMOKE=1` to light the chimney in Skäret. A paused view simulates up to four seconds of rising smoke at the chosen pose. The fire starts at `time 0`. Use the same command with `TT_SMOKE=0` for comparison.

```sh
TT_SMOKE=1 cargo studio proof 'world skaret; fly -5.776 15.987 14.700 99.36 -14.14; zoom 1.56; time 4'
```

`get` and `proof` report the actual HDR format, disk cache, panel occlusion, distance meshes and smoke. Set `TT_HDR=16` to request RGBA16F. The four switches `TT_CACHE`, `TT_OCCLUSION`, `TT_DISTANCE` and `TT_SMOKE` accept 0 or 1. They belong to the process and stay out of exported scenes.

## Control the open editor

Use `cargo studio get` or call the already built executable directly. The latter also works while a Rust edit fails to compile.

```sh
studio=target/debug/frottle-studio
"$studio" 'workspace lighting; sun 68 14; bake quick'
"$studio" get
"$studio" capture
"$studio" save
```

`capture` replaces `target/studio.png` with the current Metal view and Rune layer. `save` writes a replayable script to `target/studio.scene`, including camera bookmarks and each visited location's geometry, material, lighting and probe positions. `load` restores it and runs a quick bake. The panel offers the same actions under **Save scene** and **Load scene**. Use `cargo studio export` to print the replay script. Undo history stays in the session. Switching locations clears the A/B reference.

For live edits, write commands to `target/studio.edit` while Studio is open. Separate commands with newlines or semicolons. Use `#` for comments. Studio validates each batch before applying it. Invalid input preserves the last good preview. Scripts are limited to 64 KiB. Send `capture`, `save`, `export`, `load`, `shaders`, `reload`, `scenery` and `quit` individually over the socket.

| Command | Effect |
| --- | --- |
| `get` | Read JSON state including revision, colliders, bake time, cache hits, stale flag and profiling samples |
| `world koket` | Visit blueprint, varvet, appelbacken, skaret or koket. Swedish spellings work too |
| `launch 1`, `shot harbour` | Select a numbered start or a named camera. Varvet has `launch 4` (Container run). Äppelbacken has `launch 4` (Woodland) and `launch 5` (Mill bridge) |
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
| `tone neutral`, `reflection local`, `stochastic off` | Choose neutral, agx or tony. Set reflections to off, single or local. Toggle stochastic local lights with on/off |
| `bake quick`, `bake final` | Refresh static lighting |
| `debug shaded` | Inspect shaded, albedo, normals, roughness, indirect, sun, probes, collision or LOD |
| `profile on`, `profile off` | Collect or stop frame timing |
| `reference`, `compare` | Pin a variant or swap variants |
| `reset`, `quit` | Restore all preview values or close the window |

The [module library](../../src/world/blueprint/library.rs) supplies the palette alongside the plain Block. It includes Gate, Deck, Tower, Rail, Practice, Light, Drain, Pillar, Grate, Beam, Truss, Vent, Spot, Plate, Channel and Tube. The [asset pipeline](../../art/README.md) adds imported models such as Tractor to the same palette. Angled modules keep their oriented colliders. Fine decoration remains passable.

## Live scenery edits

Saving Rust files in [the world directory](../../src/world/blueprint/) or [blueprint.rs](../../src/world/blueprint.rs) builds a fresh set of surfaces and collision shapes. Use `cargo studio scenery` to trigger the same operation. The worker runs Cargo offline with one build job and executes the exporter in this checkout. Only use this in a trusted working tree.

Studio validates all locations together and keeps the previous revision on failure. Accepted edits retain the camera, placements, probes and bake quality. Changes to terrain functions, authored launches, probe defaults or the compiled model catalogue require a restart.

## Live shader edits

Save any WGSL file listed in [the renderer](../../src/world.rs) to validate and install a replacement. Run `cargo studio shaders` for a synchronous rebuild. A rejected edit leaves the previous pipeline active. Successful reloads retain the current camera, model, placements, probes and bake quality. Check the launching terminal for details and `get` for `shader_error`. The Metal regression runs without an open editor.

```sh
cargo test -p frottle-studio --bin frottle-studio -- failed_shader_edit --ignored
```

Use the hidden window to exercise all four workspaces, five locations and a failed shader edit followed by repair. The check compares preview pixels at each step of the repair. It uses private socket pairs, ignores human input and leaves the active editor, scene files and disk cache alone. Add `reload` to rebuild and reinstall both exporters in the test window.

```sh
cargo studio --window-test
TT_HDR=16 cargo studio --window-test reload
TT_SMOKE=1 TT_DISTANCE=0 TT_OCCLUSION=0 cargo studio --window-test
```

## Editing the model

Start at [the freestyle frame](../../src/world/mesh/airframe.rs) or [the whoop](../../src/world/mesh/whoop.rs). Studio watches Rust files under `src/world/mesh/`, [mesh.rs](../../src/world/mesh.rs) and [the exporter](examples/model.rs). Saving runs Cargo offline with a single build job and executes the exporter in this checkout. Only use this in a trusted working tree.

The exporter sends indexed triangles, surface classes, shaft pivots and the FPV draw range. The editor validates each packet before replacing the GPU buffers. A successful reload increments `revision`, preserves the view and invalidates the aircraft shadow map. Adjusting diameter only changes a uniform. Use `reload` for a synchronous check. Compiler errors appear in the launching terminal.

Changes to Rust pipeline layouts, the shader file list, packet layout or editor code require a restart. Test those with `cargo studio proof` first. The model uses millimetres. See [the geometry guide](../../src/world/AGENTS.md) for units and draw order.
