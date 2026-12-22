# Blueprint scenery

- Place scenery in `blueprint.rs` at load time. Use metres, +X forward, +Y left and +Z up. Sizes are full extents.
- Use `Scene::solid` for a box with a matching collision surface. Use `trim` or `Batch::cylinder` for decoration. For a hittable cluster, derive one axis-aligned `collider` from its dimensions. Keep small ground cover passable.
- Reuse the unit meshes in `mesh.rs`. Cylinders start along local Z and accept nonuniform scale and rotation. Static instances automatically enter the sun bake. Append moving parts separately so their shadows stay out of the atlas.
- Check the launch lane with `cargo test --features native --lib world::`. Add `-- --include-ignored` on a Mac with Metal to exercise the bake and draw passes.
