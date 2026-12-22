# Frottle Studio

Run `cargo studio` at the workspace root on an Apple Silicon Mac. One window per checkout listens on a local socket under `target/`. All adjustments live in memory. Studio never opens the pilot database, audio or controller.

Drag to orbit. Scroll or pinch to zoom. Double-click the model or press **R** to restore the camera. **1–4** select views, **B** toggles Blueprint and **Backspace** resets the preview. The RPM range is deliberately slow for blade inspection.

## Agent workflow

Use `cargo studio render -40 24 1.2` to render a 1920 × 1440 proof of the current code to `target/model.png` without opening a window. Omit all three numbers for the default view. This also tests shader changes before restarting the editor.

For live changes, keep the window open. From the same checkout, use `cargo studio get` or call the already built executable directly. The latter also works while a Rust edit fails to compile.

```sh
studio=target/debug/frottle-studio
"$studio" get
"$studio" orbit -55 37
"$studio" zoom 1.4
"$studio" phase 23
"$studio" capture
```

`capture` writes the current Metal view and Rune layer to `target/studio.png`, replacing the previous capture. Copy the file before capturing a second view for comparison. State commands print JSON. Invalid commands exit with an error and leave the view intact.

| Command | Effect |
| --- | --- |
| `get` | Read model revision, scene, camera and rotor settings |
| `view three-quarter`, `view front`, `view side`, `view top` | Restore a framed camera |
| `orbit YAW ELEVATION` | Set absolute angles in degrees, measured from +X toward +Y and above the horizontal |
| `zoom FACTOR` | Set magnification from 0.52 to 5 |
| `scene studio`, `scene blueprint` | Switch lighting and surroundings |
| `diameter MM` | Set propeller diameter from 76 to 127 mm |
| `rpm SPEED` | Set rotor speed from 0 to 360 RPM |
| `phase DEGREES` | Stop at a repeatable rotor angle from 0 to 360 degrees |
| `reload` | Build and apply the current model, returning the new revision or the compiler error |
| `reset`, `quit` | Restore all preview values or close the window |

## Editing the model

Start at [Model::freestyle](../../src/world/mesh/airframe.rs). Studio watches Rust files directly under `src/world/mesh/`, [mesh.rs](../../src/world/mesh.rs) and [the exporter](examples/model.rs). Saving runs Cargo offline with a single build job and executes the exporter in this checkout. Only use this in a trusted working tree.

The exporter sends indexed triangles, surface classes, shaft pivots and the FPV draw range. The editor validates each packet before replacing the GPU buffers. A successful reload increments `revision`, preserves the view and invalidates the aircraft shadow map. Adjusting diameter only changes a uniform. Use `reload` for a synchronous check. Compiler errors appear in the launching terminal.

Shader, packet layout and editor changes require a restart. Test those with `cargo studio render` first. The model uses millimetres. See [the geometry guide](../../src/world/AGENTS.md) for units and draw order.
