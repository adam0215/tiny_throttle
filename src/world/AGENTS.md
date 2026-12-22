# Blueprint scenery

- Place scenery in `blueprint.rs` at load time. Use metres, +X forward, +Y left and +Z up. Sizes are full extents.
- Use `Scene::solid` for a box with a matching collision surface. Use `trim` or `Batch::cylinder` for decoration. For a hittable cluster, derive one axis-aligned `collider` from its dimensions. Keep small ground cover passable.
- Reuse the unit meshes in `mesh.rs`. Cylinders start along local Z and accept nonuniform scale and rotation. Static instances automatically enter the sun bake. Append moving parts separately so their shadows stay out of the atlas.
- Check the launch lane with `cargo test --features native --lib world::`. Add `-- --include-ignored` on a Mac with Metal to exercise the bake and draw passes.

## Aircraft

- Run `cargo studio render -38 23 1.22` for a repeatable comparison in `target/model.png`. Use `cargo studio get` and `cargo studio capture` to check a live reload. [Studio commands](../../crates/studio/README.md).
- Start with `mesh/airframe.rs`. Use `mesh/forms.rs` to loft counterclockwise sections in millimetres. Aircraft coordinates share the flight frame. Convert physical dimensions from `Freestyle` at the model boundary.
- Keep fixed windings separate from the spinning bells in `mesh/rotor.rs`. Signed shaft indices run from 1 to 4 in flight motor order. Draw opaque parts first, then lenses and transparent rotor envelopes. The last two front propeller assemblies are the FPV range.
- Pair swatch classes with `craft.wgsl`. Avoid per-frame rebuilds. The studio key shadow bakes once per revision and excludes the moving blades and glass.
