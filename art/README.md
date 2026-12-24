# Static scenery

The game and Studio share the [model catalog](../src/world/mesh/asset.rs).
The checked-in generators use the Python standard library. Blender and
its Python module are optional. Keep intermediate exports in `target/`.

Run `scripts/check-models` to regenerate the catalog in temporary storage and
compare each FMP pack byte for byte. The check builds the compiler once,
uses an isolated working directory and preserves local GLB exports.

On Linux, use `scripts/check-models --portable` to compare against packs built
on macOS. It reports exact matches separately. For differing files it compares
decoded packs, allowing one float32 step per RGB channel and treating normal
components below 1e-13 in magnitude as zero. Positions, indices, finishes,
ambient shading and collision proxies must match. Keep the byte-for-byte
check on the Mac before replacing any tracked packs.

## Äppelbacken

The orchard tractor starts as a procedural [source model](tractor.py). Rebuild it from the workspace root with Python 3 and Cargo. The optional final argument exports an indexed OBJ with generated lightmap UVs and the baked shading normals for inspection in Blender.

```sh
python3 art/tractor.py
scripts/compile-model target/tractor.glb art/tractor.fmp target/tractor.obj
cargo studio render 'workspace world; world appelbacken; fly 2.55 -12.45 25.9 -38 -6; zoom 1.2'
```

Open `target/tractor.glb` in Blender to edit individual materials, wheels, frame and proxies. The source places all visible surfaces with the same finish in one primitive. Hide objects whose names begin with `COLLIDER_` to inspect the visible shape. The compiled `.fmp` travels with the game.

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

## Varvet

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

The [gantry legs](stanchion.py) seat on the central pivots. A single [castellated girder](girder.py) section repeats four times in the hall and six times on the gantry. Its rounded openings pass through both beams. Keep the shot and contact tests in [Varvet](../src/world/blueprint/varvet/cranes.rs) in sync with the spacing.

The [steel fanlight](fanlight.py) uses a mix of fixed panes and tilting hoppers. The [machinery house](enginehouse.py) carries the generators, radiator shutters and exhausts on both types of crane. Check their fittings with `--gallery fanlight` and `--gallery machinery`.

The [operator stations](operators.py) share a suspension seat and controls between the crane cab and the two wheelhouses. Rebuild `cabin`, `launch` and `workboat` together after changing the station. The transparent shells use a single layer of glazing without top and bottom caps.

The [wire-feed cart](welder.py) stands beside the rolled steel. The [drum winch](winch.py) sits on the old slipway. The lowest point of each tyre and the bedplate set the respective floor datums. Check both installations and the passage between the workbenches in Studio or through the gallery.

```sh
for part in welder winch; do
    python3 "art/$part.py"
    scripts/compile-model "target/$part.glb" "art/$part.fmp"
    TT_WORLD=varvet cargo fly --gallery "$part"
done
TT_WORLD=varvet cargo fly --gallery joinery
```

## Skäret village

The [chapel](chapel.py) takes its origin at the nave floor. The stone turn
below its west door meets the path at the sampled hill height. Keep the deck of
the [pavilion](pavilion.py) level with the [terrace](parasol.py) and the open
aisle aligned with the two doors. The [estate](estate.py) uses the tread contact
patch as its vertical datum. Inspect the result with `--gallery chapel`,
`--gallery estate`, `--gallery terrace` and `--gallery cafe`.

The [ship chandler](handel.py) faces +Y. Its display curves around the
sill of the western gate pier. Inspect the approach with `--gallery street`
and the window with `--gallery handel`. Keep the passage under the valance
clear in the collision proxies and at both mesh detail levels.

```sh
for model in chapel pavilion parasol estate handel; do
    python3 "art/$model.py"
    scripts/compile-model "target/$model.glb" "art/$model.fmp"
done
TT_WORLD=skaret cargo fly --gallery pavilion
```

The [boathouse generator](shed.py) writes both the planked `port` and the
scrolled `vindskiva`. For the [shoreline models](skaret.py), the reported base
offset locates the original construction datum after the compiler recentres
the model. The [pier](pier.py), [bathing huts and diving tower](baths.py) and
[seamarks](seamarks.py) use the same export convention. The [promenade
furniture](promenade.py) contains a bench, a table and a lantern.

```sh
python3 art/shed.py
for model in port vindskiva; do
    scripts/compile-model "target/$model.glb" "art/$model.fmp"
done
for model in fyr kummel bastu badhus hopptorn kiosk slip bank bord lykta; do
    python3 art/skaret.py "$model"
    scripts/compile-model "target/$model.glb" "art/$model.fmp"
done
TT_WORLD=skaret cargo fly --gallery kiosk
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

## Köket

The [furniture and fittings](koket.py) are built in metres. The mixer
and spindle chairs keep a separate contact on each bent section. The
oven has a clear opening onto the rack behind a pane in the room. The
table runner hangs 245 mm on either side. Its printed base offset puts
the woven surface and tableware back on the oak top after centring.

The [countertop models](kitchenware.py) use millimetres, with their fronts
toward −Y. In [the room](../src/world/blueprint/koket/counter.rs) the coffee
maker and kettle include the power lead and socket in their bounds. Align
the back of the socket with the tiles or plaster. The linen hem hangs 178 mm
below its supporting surface. The oak shelves leave the brackets open.

For the [flowers](blomster.py) and herbs, keep the rim height in
[`stem_origin`](../src/world/mesh/asset.rs) aligned with the lip of the pot
or vase. The vertex profile stores how far each stem can bend above that
height. Both levels respond to the rotor jet. A fixed camera isolates the
flowers from dust and checks that the foot of the vase stays still.

```sh
for part in pinnstol pall pendel spiskapa skalkopp blandare lopare gardin blomstervas ugn krus herbarium; do
    python3 art/koket.py "$part"
    scripts/compile-model "target/$part.glb" "art/$part.fmp"
done
for part in bryggare vattenkokare gryta redskap kvarnar brador basilika fika servering dressing handduk kopp ljusstakar diskmedel; do
    python3 art/kitchenware.py "$part"
    scripts/compile-model "target/$part.glb" "art/$part.fmp"
done
for part in syren pelargon applen citroner; do
    python3 art/blomster.py "$part"
    scripts/compile-model "target/$part.glb" "art/$part.fmp"
done
TT_WORLD=koket cargo fly --gallery joinery
TT_WORLD=koket cargo fly --gallery sink
TT_WORLD=koket cargo fly --gallery coffee
TT_WORLD=koket cargo fly --gallery hob
TT_WORLD=koket cargo fly --gallery shelves
cargo test --locked --features native --bin tiny_throttle rotor_wake_bends -- --ignored --nocapture
```

## Export another object

1. Model in metres, with Z up in Blender. Apply any shear before export. The importer composes the node hierarchy and converts glTF's Y-up axes back to Z up. It centres the assembled bounds before placement.
2. Assign material base colors. A name ending in `@N` selects a [surface tag](../src/world/blueprint.rs), such as `Pine@17`, `Brick@18`, `Glass@15` or `Rubber@7`. Use `Glass@15` for reflective windows on buildings without interiors. Use `Pane@29` for transparent optical glass over real interior geometry. Keep a separate frame and a contact shape for closed panes. Untagged finishes use emissive, metal and roughness factors. The importer rejects image maps, sparse accessors, animation, skinning, morphs and non-triangle primitives.
3. Add separate box and cylinder meshes named `COLLIDER_box_01`, `COLLIDER_cylinder_01`, etc. Their local extents and node transforms generate collision shapes. Keep a cylinder's shaft along local Z in Blender. Leave out collision nodes for small, passable details.
4. Export the active scene to GLB 2.0 with normals. Separate glTF with relative `.bin` buffers under the same directory also works. Run `scripts/compile-model target/source.glb art/name.fmp`.
5. Append a named row to [the model catalog](../src/world/mesh/asset.rs). Preserve catalog order for saved scenes. Call `asset::on_base` with the support point, scale and orientation, or `asset::place` with centre, size and orientation. Rebuild Studio and use `workspace world; palette Tractor; place 5 4; focus` with the new name. The same catalog and proxy transforms drive authored worlds and Studio.

## Distance profiles for Metal

After replacing any FMP files, rebuild the camera-only resources once from
the workspace root. This step requires Python with NumPy and Pillow, Cargo
and Arm astcenc (tested with 5.2.0). The game reads the checked-in output.

```sh
scripts/pack-distance --encoder /path/to/astcenc
scripts/check-models
```

The two existing profiles remain in each FMP. The distance compiler clusters
the detailed mesh at 1/16 of its longest axis, refines the outline, then
stores an extra profile only when it removes more than 20% of the previous
coarse triangles. The model check verifies the input order and derived bytes.
Update the atlas layout and the matching offsets in `mesh/distance.rs` and
the shaders before growing the 75-model catalogue.

Two 1024² ASTC 8×8 layers contain 512 tiles. Six projections per model store
normal XY, hemisphere visibility and depth. Only the third mesh reads its dominant
projection once per vertex and rejects incompatible depths or normals.
Five static building kits have twelve premultiplied views each. Two masks
cover the distant broadleaf and conifer crowns. The RGBA fallback stores
32² tiles. Moving stems keep their wind attributes. The near meshes, collision
proxies and static shadow bake remain independent of the impostors.

At a 1440-line output the third mesh has a 1.25 pixel cell budget.
The camera keeps crown geometry down to eight pixels on the middle axis
and facade geometry down to ten pixels on the longest side. Transparent
panes retain the two winding passes. Small savings on repeated materials
do not split a draw. `TT_DISTANCE=0` keeps the two original mesh levels and
disables impostors for paired checks with the same lighting. Blueprint
and Köket keep two levels by default. In both kitchen reference shots the
third level added draws while saving less than 0.4% of the triangles.

For paired Metal timing use `scripts/check-environments` as described in
[the graphics checks](../AGENTS.md#graphics-checks). Compare draw calls as
well as triangle counts. An extra level can split an instanced draw.

## Data path

The [lighting bake](../src/world/mesh/asset/transport.rs) uses the placed
collision proxies to locate solid material. Split the supports around each
opening so light and the aircraft can pass through. The first opaque swatch
supplies the bounce colour. Disconnected lamps with one material illuminate
their own surroundings independently.

Only vertices referenced by the primitive determine its size and collision bounds.
The compiler clusters positions in metres and keeps hard normals separate.
Each material is checked for silhouette loss along 26 directions. When a
fitting or a railing disappears, the compiler subdivides just the cells that
lost the outline. If local refinement is insufficient, it keeps the near mesh
for that material.

The occlusion bake scans each source triangle in rows parallel to its longest
edge. This keeps broad walls covered while spending fewer samples on thin
members. The far mesh inherits area-weighted normals and visibility from
the near mesh. A normal facing into the new surface is reflected across
its tangent plane.

Each detail level can generate its own lightmap UVs on request. The compiler
projects each triangle onto its longest edge, uses a common texel scale and
keeps a one-texel gutter around every chart. Very small details receive at
least two texels per axis. The GPU keeps sharing indexed vertices. In flight
these models use adaptive light probes and baked vertex occlusion. Rectangular
architecture retains its directional lightmaps.

The compiler verifies that the output decodes before replacing the destination. Each pack supports up to 128 material groups, 512 proxies and 64 MiB. Each material's LOD has its own 16-bit index space. Instances share profile geometry and use preallocated visibility buffers.

```sh
cargo test --locked -p frottle-workers --features studio assets
cargo test --locked --features native --lib mesh::asset
```
