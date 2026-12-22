# Static scenery

The orchard tractor starts as a procedural [source model](tractor.py). Rebuild it from the workspace root with Python 3 and Cargo. The optional final argument exports an indexed OBJ with generated lightmap UVs and the baked shading normals for inspection in Blender.

```sh
python3 art/tractor.py
scripts/compile-model target/tractor.glb art/tractor.fmp target/tractor.obj
cargo studio render 'workspace world; world appelbacken; fly 2.55 -12.45 25.9 -38 -6; zoom 1.2'
```

Open `target/tractor.glb` in Blender to edit individual materials, wheels, frame and proxies. The source places all visible surfaces with the same finish in one primitive. Hide objects whose names begin with `COLLIDER_` to inspect the visible shape. The compiled `.fmp` travels with the game. Keep intermediate exports in `target/`.

The [harbour tug](workboat.py) uses the same [geometry and export helpers](scenery.py). Edit the half-breadth curve to change the waterline, or the moulded sections to adjust the flare and freeboard. Its keel is 1.78 m below mean level. Keep the placement offset in [Varvet](../src/world/blueprint/varvet/quays.rs) aligned with the draft.

```sh
python3 art/workboat.py
scripts/compile-model target/workboat.glb art/workboat.fmp target/workboat.obj
TT_WORLD=varvet cargo fly --gallery tug
```

## Export another object

1. Model in metres, with Z up in Blender. Apply any shear before export. The importer composes the node hierarchy and converts glTF's Y-up axes back to Z up. It centres the assembled bounds before placement.
2. Assign material base colors. A name ending in `@N` selects a [surface tag](../src/world/blueprint.rs), such as `Pine@17`, `Brick@18`, `Glass@15` or `Rubber@7`. Untagged finishes use emissive, metal and roughness factors. The importer rejects image maps, sparse accessors, animation, skinning, morphs and non-triangle primitives.
3. Add separate box and cylinder meshes named `COLLIDER_box_01`, `COLLIDER_cylinder_01`, etc. Their local extents and node transforms generate collision shapes. Keep a cylinder's shaft along local Z in Blender. Leave out collision nodes for small, passable details.
4. Export the active scene to GLB 2.0 with normals. Separate glTF with relative `.bin` buffers under the same directory also works. Run `scripts/compile-model target/source.glb art/name.fmp`.
5. Append a named entry to [the model catalog](../src/world/mesh/asset.rs) following the tractor example. Preserve catalog order for saved scenes. Rebuild Studio and use `workspace world; palette Tractor; place 5 4; focus` with the new name. The same catalog and proxy transforms drive authored worlds and Studio.

## Data path

The compiler clusters vertices in metre space at two resolutions. Material boundaries and normal discontinuities keep separate shading vertices. Both levels inherit area-weighted normals from the source mesh. A sparse shell of the unsimplified geometry supplies ambient attenuation per vertex.

Each LOD has a deterministic, triangle-indexed UV layout with a guard texel on all sides. Its coordinates can be reconstructed without duplicating GPU vertices. Imported geometry uses adaptive light probes plus baked vertex occlusion in flight. Rectangular architecture keeps its directional lightmaps.

The compiler verifies that the output decodes before replacing the destination. Each pack supports up to 128 material groups, 512 proxies and 64 MiB. Each material's LOD has its own 16-bit index space. Instances share profile geometry and use preallocated visibility buffers.

```sh
cargo test --locked -p frottle-workers --features studio assets
cargo test --locked --features native --lib mesh::asset
```
