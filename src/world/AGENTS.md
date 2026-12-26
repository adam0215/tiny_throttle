# Scenery and rendering

Read [environment principles](../../environments.md) for composition. Keep authored properties in the location and rendering shared by the game and Studio. Build static geometry, textures and visibility data before flight. Keep the draw path free of allocations, reads from disk and GPU waits.

## Author a location

- Start in `blueprint/{varvet,appelbacken,skaret,koket}.rs` or `blueprint.rs` for the training course. `places.rs` connects `Place` to launches, shots, probes, lighting, water and the playable `Site`.
- Use metres, full extents, +X forward, +Y left and +Z up. `Scene::solid`, `obb`, `pillar` and `limb` pair shapes with contacts. `Scene::group` transforms the whole assembly. Reserve `trim` and direct batch calls for details a drone can brush through.
- Author elevation in `ground` and turf colour and density in `biome`. Anchor props with `Place::footing` at their final XY to match flight triangles between grid points. Keep `Place::pitch` in metres across flight, shore and terrain. `land.rs` draws that grid, `land/drainage.rs` traces runoff, `terrain.rs` extends the horizon and `meadow.rs` places ground cover.
- Follow the [glTF guide](../../art/README.md) for mesh generation, proxy naming and baking. Append packs to `mesh/asset.rs` without reordering saved IDs. Run `scripts/check-models`. For new primitive shapes, update `mesh/surface.rs`, `mesh/profiles.rs` and `scene_packet.rs` together.
- Use [planting](blueprint/planting.rs) for fruit trees. Supply the actual soil height under each root and windfall. Keep foliage detail independent of route placement.

## Render and bake

- `Paint` stores sRGB and a finish tag. Use `regional.wgsl` for surface response, `materials.wgsl` for shared BRDFs and `surfaces.rs` for procedural layers. Preserve normal variance and coverage when filtering [surface scans](scans/README.md) and foliage.
- Use finish 2 for luminous strips and bulbs or 16 for opal diffusers. Keep separate bulbs disconnected in imported meshes. `bake_data/lamps.rs` gathers spill from their physical bounds. A thin horizontal diffuser wider than 40 cm on both axes gains a downward beam. Keep the emitting face separate from its housing so workshop lights reach the floor.
- `daylight.rs` controls the orbit and twilight ramp. Clock scenes reuse the authored diffuse bounce at every hour and tint it with the changing hemisphere. The shadow maps, sky and local reflections follow the selected time. Call `World::preview_time` while dragging and `World::set_time` to restore full detail, even at the same hour.
- Use tag 15 for reflective windows on sealed buildings. Tag 29 draws transparent panes after opaque geometry. Build a real interior, frame and separate contact for closed glass.
- `water/shore.rs` prepares the shoreline. `water.rs` generates the shader spectrum from `WaterField` in [flight](../../crates/flight/src/water.rs). Change physical waves there. Keep displacement, phase and refraction aligned with `water.wgsl`. Check low passes and water contacts together.
- `settings.rs` supplies defaults. `bake_data.rs` caches stages independently. Bump affected keys and verify downstream invalidation. Match probe grids and refined bricks to `transport.wgsl`. Use `environment.rs` for static probes and `mesh/reflections.rs` for planar silhouettes.
- Register shaders in `shader_files!` in [world.rs](../world.rs). [Pipelines](pipelines.rs) selects shader variants and depth conventions. [Drawing](draw.rs) prepares the camera data and encodes the passes. Match Rust `Uniforms` to WGSL `Flight` and bindings in `lighting.rs`. Camera depth is reversed. Shadow depth is conventional.

## Verify the change

- Add clearance sweeps through gaps and into obstacles beside the location. Run `cargo test --locked --features native --lib world::`. Add `-- --include-ignored` on Metal for bake and draw tests.
- Compare `TT_WORLD=appelbacken cargo fly --gallery grass` with `cargo studio proof 'world appelbacken; shot grass'`. Check motion with `TT_WORLD=skaret cargo fly --stability tide`. Use the same named shot and lighting across revisions.
- Compare `TT_WORLD=skaret TT_HOUR=18 cargo fly --gallery street` with `TT_HOUR=0` for the same shot. Offscreen hours are decimal, with `15.5` for the default afternoon. Run `cargo test --locked --features native --bin tiny_throttle daylight_changes -- --ignored --nocapture` to verify preview, commit, moon position and the return to afternoon on one device.
- Record with `TT_WORLD=varvet cargo fly --sequence`. Append the saved `target/varvet-flight.track` path to replay the same camera motion. See [graphics checks](../../AGENTS.md#graphics-checks) for paired runs across worlds.
- [Studio](../../crates/studio/README.md) reloads geometry and WGSL. Restart for terrain functions, launches, probe defaults, catalogues, packet formats or pipeline layouts. Test flight's specialized shader and Studio's live uniforms.
- `TT_WORLD=varvet cargo fly --bake final` prepares CPU stages and verifies reuse from disk. Profile with `TT_WORLD=varvet cargo fly --profile` and use the [frame budget](../../AGENTS.md) without concurrent builds.
- When a sound source moves, update `blueprint/ambience.rs` and check `TT_WORLD=varvet cargo fly --listen hall`.

## Aircraft

Register each build with a permanent ID in the [aircraft catalogue](../../crates/flight/src/drone.rs). Flight, Studio, lab tracks and the [workshop](workshop/README.md) share that catalogue. For the two guarded frames see `mesh/whoop.rs`. Check the rotor centres, camera mount and resting height against the flight profile. Place each new aircraft with `stand` in `workshop.rs` and check its clearance to neighbouring frames.

Start in `mesh/airframe.rs`. Convert `Freestyle` dimensions at the boundary. Loft counterclockwise sections in millimetres with `mesh/forms.rs`. Match finishes to `craft.wgsl`. Keep fixed windings separate from spinning bells in `mesh/rotor.rs`. Signed shaft indices run from 1 to 4 in flight motor order. Draw opaque parts before lenses and rotor envelopes. The last two front assemblies form the FPV range. Compare `cargo studio render -38 23 1.22` with `cargo fly --capture`.
