# Blueprint scenery

- Place scenery in `blueprint.rs` at load time. Use metres, +X forward, +Y left and +Z up. Sizes are full extents.
- Use `Scene::solid` for a box with a matching collision surface. Use `trim` or `Batch::cylinder` for decoration. For a hittable cluster, derive one axis-aligned `collider` from its dimensions. Keep small ground cover passable.
- Reuse the unit meshes in `mesh.rs`. Cylinders start along local Z and accept nonuniform scale and rotation. Static instances automatically enter the sun bake. Append moving parts separately so their shadows stay out of the atlas.
- Check the launch lane with `cargo test --features native --lib world::`. Add `-- --include-ignored` on a Mac with Metal to exercise the bake and draw passes.

## Lighting

- Change authored defaults in `settings.rs`. Flight specializes its shader at launch. Studio keeps live uniforms. Test both with `cargo fly --capture` and `cargo studio proof 'workspace lighting; bake final'`.
- Keep `Uniforms` and WGSL `Flight` in sync. Bindings live in `lighting.rs`. Use `blueprint.wgsl` for paint and floor markings, `materials.wgsl` for shared BRDFs, `transport.wgsl` for baked illumination, `environment.rs` for probe captures and `bloom.rs` for linear resolve and display. Mirror new shader files in `shader_files!` so Studio watches the same source as flight. Perspective depth is reversed. Shadow comparisons use conventional depth.
- `bake_data.rs` resolves visibility, bounce, contacts and the floor composite independently. Bump the relevant stage key on algorithm changes and check downstream keys. Height samples follow a quadratic distribution. Refined bricks use explicit indirection near geometry. Keep grid extents aligned with WGSL `field_uv`.
- With 4× MSAA the scene resolves to RG11B10 unsigned HDR if the adapter supports filtering, blending and multisample resolve. Set `TT_HDR=16` to compare against the RGBA16F fallback. Check the same gallery view and the GPU bloom and post tail in each mode.
- Run `cargo fly --profile` for paired GPU timings. Run `scripts/check-lighting` without concurrent builds for six budget checks. Use `scripts/check-astc` with an external astcenc to evaluate material packing.

## Aircraft

- Run `cargo studio render -38 23 1.22` for a repeatable comparison in `target/model.png`. Use `cargo studio get` and `cargo studio capture` to check a live reload. [Studio commands](../../crates/studio/README.md).
- Start with `mesh/airframe.rs`. Use `mesh/forms.rs` to loft counterclockwise sections in millimetres. Aircraft coordinates share the flight frame. Convert physical dimensions from `Freestyle` at the model boundary.
- Keep fixed windings separate from the spinning bells in `mesh/rotor.rs`. Signed shaft indices run from 1 to 4 in flight motor order. Draw opaque parts first, then lenses and transparent rotor envelopes. The last two front propeller assemblies are the FPV range.
- Pair swatch classes with `craft.wgsl`. Avoid per-frame rebuilds. The studio key shadow bakes once per revision and excludes the moving blades and glass.
