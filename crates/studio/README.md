# Frottle Studio

Run `cargo studio` at the workspace root on an Apple Silicon Mac. One window per checkout listens on a local socket under `target/`. Studio keeps adjustments in memory until you save. It leaves the game world, pilot database, audio and controller untouched.

## Inspect a scene

Drag to orbit, middle-drag to pan and scroll or pinch to zoom. Double-click or press **R** to restore the camera. **1–4** select views. **Backspace** resets the preview and **Esc** quits.

- **Model** inspects the airframe. Use **B** to switch between the studio and Blueprint. The low RPM range makes individual blades easy to follow.
- **Material** previews a finish on a sphere and slab, the airframe or the world. Start with a material, then adjust its tint, roughness, metallic response, normal strength, scale and wear.
- **World** accepts up to 24 collidable blocks. Right-click the ground to add one. Moving or resizing a block triggers a quick bake on release. Press **F** to fly, drag to aim, move with **WASD**, descend with **Q**, ascend with **E** and hold **Left Shift** for speed.
- **Lighting** controls the sun, colour temperature, exposure, fog, indirect light, shadows, tone mapping and reflections. A sun angle change leaves the static maps stale until **Quick bake** or **Final bake**. Use Quick to iterate and Final to inspect the result.

**Save 1** and **Save 2** remember views. Use **Set A** to pin the current setup, change the scene, then press **Tab** to compare variants from the same camera. **P** enables continuous redraw. The panel reports presentation intervals and CPU submission time in 30-frame batches against the 14.29 ms frame budget. Profiling needs a live window.

## Render without opening a window

These commands start from defaults, render with Metal and replace the previous output. They work alongside a running editor.

```sh
cargo studio render -40 24 1.2
cargo studio proof 'workspace material; material steel; set wear 0.6'
cargo studio proof 'workspace world; place 5 4 2 3 2 4; focus; debug collision'
cargo studio render 'workspace lighting; tone agx; sun 68 14; bake final'
```

`render` writes a clean 1920 × 1440 image to `target/model.png`. `proof` includes the Rune panel in `target/studio-proof.png` at 1770 × 1080. Both accept a command script, three camera numbers (yaw, elevation, zoom) or `load` for the last saved setup.

## Control the open editor

Use `cargo studio get` or call the already built executable directly. The latter also works while a Rust edit fails to compile.

```sh
studio=target/debug/frottle-studio
"$studio" 'workspace lighting; sun 68 14; bake quick'
"$studio" get
"$studio" capture
"$studio" save
```

`capture` replaces `target/studio.png` with the current Metal view and Rune layer. `save` writes a replayable script to `target/studio.scene`, including camera bookmarks and placed geometry. `load` restores it and runs a quick bake. The A/B reference lasts for the session.

For live edits, write commands to `target/studio.edit` while Studio is open. Separate commands with newlines or semicolons. Use `#` for comments. Studio validates each batch before applying it. Invalid input preserves the last good preview. Scripts are limited to 64 KiB. Send `capture`, `save`, `load`, `reload` and `quit` individually over the socket.

| Command | Effect |
| --- | --- |
| `get` | Read JSON state including revision, colliders, bake time, cache hits, stale flag and profiling samples |
| `workspace model` | Choose model, material, world or lighting |
| `view three-quarter` | Frame the three-quarter, front, side or top view |
| `orbit YAW ELEVATION`, `offset X Y Z`, `zoom FACTOR` | Use degrees from +X toward +Y, focus offset in metres and magnification from 0.52 to 5 |
| `fly X Y Z YAW PITCH`, `free on` | Set a world camera in metres and degrees (+X at zero, positive pitch looks up) or toggle free flight with on/off |
| `bookmark save a`, `bookmark recall b` | Save or recall view a or b |
| `scene studio`, `scene blueprint` | Choose the model backdrop |
| `diameter MM`, `rpm SPEED`, `phase DEGREES` | Set diameter (76–127 mm), speed (0–360 RPM) or stop at a repeatable angle (0–360°) |
| `sample swatch` | Inspect swatch, model or world |
| `material steel` | Select enamel, orange, LED, steel, lacquer, aluminium, concrete, rubber, epoxy, reflective or zinc. Use authored to clear the override |
| `tint R G B`, `set wear VALUE` | Set RGB components in 0–1 or edit roughness, metallic, normal, scale or wear |
| `place X Y Z W D H`, `select INDEX`, `focus` | Add a block by centre and full dimensions in metres, select by number starting at 1, frame the selection |
| `set width VALUE`, `undo`, `clear` | Adjust x, y, z, width, depth or height. Remove the last block or all blocks |
| `sun AZIMUTH ELEVATION`, `set exposure VALUE` | Set angles in degrees or adjust temperature (K), exposure, fog, indirect or softness |
| `tone neutral`, `reflection local`, `stochastic off` | Choose neutral, agx or tony. Set reflections to off, single or local. Toggle stochastic local lights with on/off |
| `bake quick`, `bake final` | Refresh static lighting |
| `debug shaded` | Inspect shaded, albedo, normals, roughness, indirect, sun, probes, collision or LOD |
| `profile on`, `profile off` | Collect or stop frame timing |
| `reference`, `compare` | Pin a variant or swap variants |
| `reset`, `quit` | Restore all preview values or close the window |

## Editing the model

Start at [Model::freestyle](../../src/world/mesh/airframe.rs). Studio watches Rust files directly under `src/world/mesh/`, [mesh.rs](../../src/world/mesh.rs) and [the exporter](examples/model.rs). Saving runs Cargo offline with a single build job and executes the exporter in this checkout. Only use this in a trusted working tree.

The exporter sends indexed triangles, surface classes, shaft pivots and the FPV draw range. The editor validates each packet before replacing the GPU buffers. A successful reload increments `revision`, preserves the view and invalidates the aircraft shadow map. Adjusting diameter only changes a uniform. Use `reload` for a synchronous check. Compiler errors appear in the launching terminal.

Shader, packet layout and editor changes require a restart. Test those with `cargo studio proof` first. The model uses millimetres. See [the geometry guide](../../src/world/AGENTS.md) for units and draw order.
