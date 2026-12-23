# Static scenery

The orchard tractor starts as a procedural [source model](tractor.py). Rebuild it from the workspace root with Python 3 and Cargo. The optional final argument exports an indexed OBJ with generated lightmap UVs and the baked shading normals for inspection in Blender.

```sh
python3 art/tractor.py
scripts/compile-model target/tractor.glb art/tractor.fmp target/tractor.obj
cargo studio render 'workspace world; world appelbacken; fly 2.55 -12.45 25.9 -38 -6; zoom 1.2'
```

Open `target/tractor.glb` in Blender to edit individual materials, wheels, frame and proxies. The source places all visible surfaces with the same finish in one primitive. Hide objects whose names begin with `COLLIDER_` to inspect the visible shape. The compiled `.fmp` travels with the game. Keep intermediate exports in `target/`.

The [farmhouse joinery](carpentry.py) shares a wall datum at local Y = 0. The panes sit 112 mm behind the face and the sill projects 271 mm. The generator prints each anchor offset. Keep [the placement helpers](../src/world/mesh/asset/carpentry.rs) aligned when changing the outer dimensions. The [hay lift and ventilator](barn.py) use the same metre scale. The [timing pavilion](timing.py) has separate contacts for its four piers, treads, braces and guard rails, keeping the undercroft flyable.

```sh
for part in sash veranda verge; do
  python3 art/carpentry.py "$part" && scripts/compile-model "target/$part.glb" "art/$part.fmp"
done
for part in cupola haylift; do
  python3 art/barn.py "$part" && scripts/compile-model "target/$part.glb" "art/$part.fmp"
done
python3 art/timing.py && scripts/compile-model target/timing.glb art/timing.fmp
TT_WORLD=appelbacken cargo fly --gallery timing
TT_WORLD=appelbacken cargo fly --gallery veranda
TT_WORLD=appelbacken cargo fly --gallery hayloft
```

The [harbour tug](workboat.py) uses the same [geometry and export helpers](scenery.py). Edit the half-breadth curve to change the waterline, or the moulded sections to adjust the flare and freeboard. Its keel is 1.78 m below mean level. Keep the placement offset in [Varvet](../src/world/blueprint/varvet/quays.rs) aligned with the draft.

```sh
python3 art/workboat.py
scripts/compile-model target/workboat.glb art/workboat.fmp target/workboat.obj
TT_WORLD=varvet cargo fly --gallery tug
```

The [pilot launch](launch.py) draws 740 mm and sits beside the pile-supported slipway. The [yard forklift](forklift.py) carries an open mast, two independent fork contacts and steering gear. Use the same build commands with `launch` or `forklift` as the file stem. Check `--gallery pilot`, `--gallery berth` and `--gallery truck` for their placements in Varvet.

The [freight container](container.py) and [cable reel](reel.py) put the replaceable finish first. `asset::variant` can repaint the corrugated steel or cable per instance. Secondary finishes, profiles and collision shapes remain shared. Check the different sizes and finishes with `TT_WORLD=varvet cargo fly --gallery quay`.

The [hook block](hoist.py), [lifting chain](sling.py) and [plate stock](plates.py) share the same source geometry in the hall, on the quay and in Studio. In the [crane assembly](../src/world/blueprint/varvet/cranes.rs) the four cables meet the machined grooves 536 mm below the top of the block. The chain hangs from its own master link. Every bundle of plates rests on a separate row of wooden bearers.

```sh
for model in hoist sling plates; do
    python3 "art/$model.py"
    scripts/compile-model "target/$model.glb" "art/$model.fmp"
done
TT_WORLD=varvet cargo fly --gallery hoist
TT_WORLD=varvet cargo fly --gallery stock
```

Use `tube` with `bezier` for bent pipes, hardware and variable-section forgings. Supply a counterclockwise convex outline to `plate` for machined bevels with a separate cut edge. [Decals](finish.py) places opaque wear marks and cut stencils directly in a surface frame. Reusing the existing finishes batches these triangles with the parent model. Give each layer at least one near vertex cell of separation and check both detail levels at a grazing angle.

In Varvet the [hull frames](rib.py) follow four lofting marks. The dock narrows each rib transversely and rotates it toward the stem. The [sliding portals](portal.py) and [operator's cab](cabin.py) use folded sheets and laminated panes. Check `--gallery dock`, `--gallery threshold` and `--gallery cab` from the game. The [bogie](bogie.py) rolls on two parallel rails 1.896 m apart. Check the axle bearings and compression joint with `--gallery bogie`.

## Skäret village

The [chapel](chapel.py) takes its origin at the nave floor. The stone turn
below its west door meets the path at the sampled hill height. Keep the deck of
the [pavilion](pavilion.py) level with the [terrace](parasol.py) and the open
aisle aligned with the two doors. The [estate](estate.py) uses the tread contact
patch as its vertical datum. Inspect the result with `--gallery chapel`,
`--gallery estate`, `--gallery terrace` and `--gallery cafe`.

```sh
for model in chapel pavilion parasol estate; do
    python3 "art/$model.py"
    scripts/compile-model "target/$model.glb" "art/$model.fmp"
done
TT_WORLD=skaret cargo fly --gallery pavilion
```

## Coastal fleet

The [snipa](fishing.py), [net cutter](fiskare.py) and [sloop](seglare.py) use
one section builder for hull planking, camber, cap rails and tapered contacts.
Set each draft in metres below mean water and keep the deployment height in
[boats.rs](../src/world/blueprint/skaret/harbour/boats.rs) in sync. The first
material controls the hull finish. Trim, spars, rigging and gear stay separate.

```sh
python3 art/fishing.py
python3 art/fiskare.py
python3 art/seglare.py
for model in snipa fiskare seglare; do
    scripts/compile-model "target/$model.glb" "art/$model.fmp"
done
TT_WORLD=skaret cargo fly --gallery cutter
```

The [gantry legs](stanchion.py) seat on the central pivots. A single [castellated girder](girder.py) section repeats four times in the hall and six times on the gantry. Its rounded openings pass through both beams. Keep the shot and contact tests in [Varvet](../src/world/blueprint/varvet/cranes.rs) in sync with the spacing.

The [steel fanlight](fanlight.py) uses a mix of fixed panes and tilting hoppers. The [machinery house](enginehouse.py) carries the generators, radiator shutters and exhausts on both types of crane. Check their fittings with `--gallery fanlight` and `--gallery machinery`.

## Export another object

1. Model in metres, with Z up in Blender. Apply any shear before export. The importer composes the node hierarchy and converts glTF's Y-up axes back to Z up. It centres the assembled bounds before placement.
2. Assign material base colors. A name ending in `@N` selects a [surface tag](../src/world/blueprint.rs), such as `Pine@17`, `Brick@18`, `Glass@15` or `Rubber@7`. Untagged finishes use emissive, metal and roughness factors. The importer rejects image maps, sparse accessors, animation, skinning, morphs and non-triangle primitives.
3. Add separate box and cylinder meshes named `COLLIDER_box_01`, `COLLIDER_cylinder_01`, etc. Their local extents and node transforms generate collision shapes. Keep a cylinder's shaft along local Z in Blender. Leave out collision nodes for small, passable details.
4. Export the active scene to GLB 2.0 with normals. Separate glTF with relative `.bin` buffers under the same directory also works. Run `scripts/compile-model target/source.glb art/name.fmp`.
5. Append a named row to [the model catalog](../src/world/mesh/asset.rs). Preserve catalog order for saved scenes. Call `asset::on_base` with the support point, scale and orientation, or `asset::place` with centre, size and orientation. Rebuild Studio and use `workspace world; palette Tractor; place 5 4; focus` with the new name. The same catalog and proxy transforms drive authored worlds and Studio.

## Data path

The compiler clusters vertices in metre space at two resolutions. Material boundaries and normal discontinuities keep separate shading vertices. A second pass tries a wider cluster on dense parts whose distant mesh still carries most of its triangles. The compiler compares silhouette extents along the 26 directions of a cube before accepting the change. Both levels inherit area-weighted normals from the source mesh. A sparse shell of the unsimplified geometry supplies ambient attenuation per vertex.

Each LOD has a deterministic, triangle-indexed UV layout with a guard texel on all sides. Its coordinates can be reconstructed without duplicating GPU vertices. Imported geometry uses adaptive light probes plus baked vertex occlusion in flight. Rectangular architecture keeps its directional lightmaps.

The compiler verifies that the output decodes before replacing the destination. Each pack supports up to 128 material groups, 512 proxies and 64 MiB. Each material's LOD has its own 16-bit index space. Instances share profile geometry and use preallocated visibility buffers.

```sh
cargo test --locked -p frottle-workers --features studio assets
cargo test --locked --features native --lib mesh::asset
```
