# Static scenery

The game and Studio share the [model catalog](../src/world/mesh/asset.rs).
The checked-in generators use the Python standard library. Blender and
its Python module are optional. Keep intermediate exports in `target/`.

Build a single model with `scripts/model tractor`. It writes `target/tractor.glb`
and reports the visible triangle count and base offset in metres. Supply a
second path to choose the output. For the four hand-built distant silhouettes
use `--horizon`, for example `scripts/model knap target/knap-far.glb --horizon`.

Run `scripts/check-models tractor knap` to check only those packs. Omit the
names to rebuild all 83 and verify the distance meshes, textures and their
source fingerprints. The check builds the compiler once, runs up to four
jobs in isolated directories and preserves local GLB exports.

On Linux, use `scripts/check-models --portable` to compare against packs built
on macOS. It reports exact matches separately. For differing files it compares
decoded packs, allowing one float32 step per RGB channel and treating normal
components below 1e-13 in magnitude as zero. Positions, indices, finishes,
ambient shading and collision proxies must match. Keep the byte-for-byte
check on the Mac before replacing any tracked packs.

## Inspect an assembly

`scripts/assembly varvet` builds the container, forklift and reel together in
`target/varvet-assembly.glb`. Choose a different path with the second argument.
The [nine layouts](layouts.py) share camera calibration with [Blender](assembly.py).
The default scene includes a floor, lights and inspection materials for glass,
metal and lamps. Switch to the Contacts scene to see the collision proxies.

## Edit a fitting

`scripts/fittings yard/fittings` writes a GLB and a proposed source OBJ under
`target/fittings/yard/`. Run `scripts/fittings --check` to round-trip all ten
[workbenches](workbenches.py) in memory. Add a name to check just one.

To change the wooden cheek of the cable drum, save
`[{"shape":"timber","scale":[1,1,1.05]}]` in `target/cheek.json`, then run
`scripts/fittings yard/fittings --edit target/cheek.json`. Inspect the result
under `target/edited/yard/`. The [adjustments](adjust.py) run in file order
in local metres with Z up. Each shared point moves once per adjustment.

| Field | Effect |
| --- | --- |
| `shape` | Select a named part in the OBJ. |
| `min_m`, `max_m`, `feather_m` | Select an XYZ box and fade the displacement beyond its edges. |
| `origin_m`, `scale` | Set a pivot and three positive scale factors. |
| `twist_deg_m`, `taper_per_m` | Vary the Z rotation and radial scale with height above the pivot. |
| `angles_deg`, `offset_m` | Rotate about X, Y and Z in order, then translate. |

For topology edits, export the whole workbench as an uncompressed Y-up GLB.
Keep each named part independent, preserve its local origin and keep the
number at the start of each material name. Run
`scripts/fittings yard/fittings --from target/modified.glb`. Table positions
are ignored. Unchanged triangles keep their original ordering, winding and
multiplicity. An optional `--edit` applies after import. Save your edited
GLB separately since generated files are replaced on the next export.

## Rebuild from dimensions

Run `scripts/fittings --recipe farm/cycle` to create
`target/recipes/farm/cycle.glb` and its OBJ from the [cycle recipe](farm/cycle.py).
This works even if the original OBJ is missing. Run
`scripts/fittings --check --recipe` to compare all ten fresh builds with
their checked-in sources. Add a name to compare one. You can also start
from a recipe when using `--from` or `--edit`.

The [recipes](recipes.py) share their profiles and dimensions with the
Blender scripts below. [Forms](blender_forms.py) connect sections, turn a
profile around a spindle or sweep a pipe along a path. [Sheets](sheet.py)
preserve the outside of a folded grid and close the edge. For each of the
67 parts, [tessellation](tessellate.py) orders the original polygons by
material and first corner on a 0.1 mm grid. Winding, repeated lettering and
loose door welds survive export. The current 33,429 polygons produce 68,459
triangles. Check intentional topology changes in [the geometry tests](test_forms.py).

Before publishing an edit, carry the change back to the recipe and inspect
a fresh build. Replace only the reviewed source and affected FMPs, then
rebuild the distance resources.

## Open a Blender project

```sh
scripts/fittings --recipe --blend farm/cycle
scripts/assembly varvet target/varvet.blend
```

The first command adds `target/recipes/farm/cycle.blend` next to the GLB
and OBJ. The unedited recipe keeps its original quads and larger polygons.
With `--from`, `--edit` or an OBJ as the source, Blender gets the edited
triangles. The assembly keeps the calibrated camera and two area lights.
Contact shapes are parented to their models and start hidden. Reveal them
in the Outliner to inspect their fit.

When returning a recipe project through Blender's GLB exporter, keep
`--recipe` on import, for example
`scripts/fittings --recipe home/books --from target/edited-books.glb`.
This preserves the full-precision contours while editing and cuts intact
polygons on the OBJ grid when Blender chose a different diagonal.

The [writer](blend_file.py) uses a [fixed Blender 5.3.1 workspace](workshop/layout.blend)
to build these files without launching Blender. Save your changes under
a fresh name. The workspace supplies the Blender DNA and reference blocks.
Its SHA-256 must match before the writer uses any field offsets. When
updating the layout, verify the offsets and open all ten workbenches and
nine assemblies in Blender before updating the checksum. The game bundle
excludes this workspace.

## Äppelbacken

The [round baler](baler.py) winds the cut crop around local Z in Blender.
The seam advances 120 mm per turn, with twine drawn into the barrel at
±338 mm and split stalks projecting from the shoulders. Both finishes
use material 27. The [game mesh](../src/world/mesh/asset.rs) supplies
local XY in metres at every level so the fine fibres follow the same
spiral across groups. Keep the 1.45 m diameter, 1.31 m axial length
and single round contact centred on the spindle.

Check the indexed [straw mesh](bale.obj) with Blender 5.3.1 from the
repository root. Omit `-- --check` to create the editable Blender file
and export a fresh source mesh. After inspection, copy
`target/varvet-blender/bale.obj` to `art/bale.obj` before rebuilding.

```sh
blender=/Applications/Blender.app/Contents/MacOS/Blender
"$blender" --background --factory-startup --python-exit-code 1 --python art/baler.py -- --check
"$blender" --background --factory-startup --python-exit-code 1 --python art/baler.py
open target/varvet-blender/bale.blend
```

```sh
python3 -B art/bale.py
scripts/compile-model target/bale.glb art/bale.fmp
scripts/pack-distance --encoder /path/to/astcenc
scripts/check-models
TT_WORLD=appelbacken cargo fly --gallery bales
TT_WORLD=appelbacken cargo fly --gallery straw
```

The [distant profile](bale.py) keeps the rounded shoulders and bindings
with 16 radial segments. The distance build compiles this second GLB and
selects its first level with `--horizon SOURCE.fmp PROFILE.fmp`. The
compiler checks the finish, material bounds and silhouette in 26 directions
against both existing levels. The original proxies and placement stay fixed.

The [orchard tractor](tractor.py) carries moulded tyres, a sprung vinyl
seat, a three-spoke wheel and four gauges behind the raked glass. The
[machine workbench](farm/machine.py) includes the cast weights, headlamp
reflectors and open ladder treads. Check the lugs where the tyre flattens
against the ground. Its original loaded radius sets the exact anchor.

Check the source geometry with Blender 5.3.1. Omit `-- --check` to recreate
the machine workbench. Copy the inspected `target/varvet-blender/farm/machine.obj`
to `art/farm/` before rebuilding. The optional final argument of the compiler
exports an indexed OBJ with lightmap UVs and baked shading normals.

```sh
blender=/Applications/Blender.app/Contents/MacOS/Blender
"$blender" --background --factory-startup --python-exit-code 1 --python art/farm/machine.py -- --check
mkdir -p target/varvet-blender/built
python3 -B art/tractor.py
cp target/tractor.glb target/varvet-blender/built/
scripts/compile-model target/tractor.glb art/tractor.fmp target/tractor.obj
"$blender" --background --factory-startup --python-exit-code 1 --python art/assembly.py -- tractor
open target/varvet-blender/tractor.blend
scripts/pack-distance --encoder /path/to/astcenc
TT_WORLD=appelbacken cargo fly --gallery tractor
cargo studio render 'workspace world; world appelbacken; fly 2.55 -12.45 25.9 -38 -6; zoom 1.2'
```

Open `target/tractor.glb` in Blender to edit individual materials, wheels, frame and proxies. The source places all visible surfaces with the same finish in one primitive. Hide objects whose names begin with `COLLIDER_` to inspect the visible shape. The compiled `.fmp` travels with the game.

The [wash line](tvatt.py) keeps six broad contacts. The [folds](farm/linen.py)
gather around pairs of wooden clips on a curved cord. All dyed surfaces use
material 24. Across detail levels the game supplies metres along the line
and drop from that curve to the wind shader. The hardware stays fixed.
Keep `WASH_LINE` aligned with the printed bounds centre if changing the folds.
To edit, omit `-- --check` and copy the reviewed `linen.obj` from
`target/varvet-blender/farm/` to `art/farm/` before re-exporting.

```sh
"$blender" --background --factory-startup --python-exit-code 1 --python art/farm/linen.py -- --check
python3 -B art/tvatt.py
cp target/tvatt.glb target/varvet-blender/built/
scripts/compile-model target/tvatt.glb art/tvatt.fmp
"$blender" --background --factory-startup --python-exit-code 1 --python art/assembly.py -- linen
open target/varvet-blender/linen.blend
scripts/pack-distance --encoder /path/to/astcenc
```

The [roadster](farm/cycle.py) uses a laced pair of wheels and one pressed
chain guard. Its bars, pedals and cable sit outside the central bike contact,
which remains in [the garden](../src/world/blueprint/appelbacken/garden/domestic.rs).
Use the printed centre to align the tyre patches with the ground. Omit
`-- --check` to edit the workbench, then copy the reviewed `cycle.obj`
from `target/varvet-blender/farm/` to `art/farm/`.

```sh
"$blender" --background --factory-startup --python-exit-code 1 --python art/farm/cycle.py -- --check
python3 -B art/cykel.py
cp target/cykel.glb target/varvet-blender/built/
scripts/compile-model target/cykel.glb art/cykel.fmp
"$blender" --background --factory-startup --python-exit-code 1 --python art/assembly.py -- cycle
open target/varvet-blender/cycle.blend
scripts/pack-distance --encoder /path/to/astcenc
```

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

The [fitter’s bench](fitters.py) sits against the south wall of Varvet’s
plate shop. Keep the lamp separate so its bulb drives both local spill and
the light on the drawings. Rebuild with `python3 art/fitters.py` and
`scripts/compile-model target/fitters.glb art/fitters.fmp`, then repack
the distance meshes.

The [harbour tug](workboat.py) uses the same [geometry and export helpers](scenery.py). Edit the half-breadth curve to change the waterline, or the moulded sections to adjust the flare and freeboard. Its keel is 1.78 m below mean level. Keep the placement offset in [Varvet](../src/world/blueprint/varvet/quays.rs) aligned with the draft.

```sh
python3 art/workboat.py
scripts/compile-model target/workboat.glb art/workboat.fmp target/workboat.obj
TT_WORLD=varvet cargo fly --gallery tug
```

The [pilot launch](launch.py) draws 740 mm and sits beside the pile-supported slipway. The [yard forklift](forklift.py) carries an open mast, two independent fork contacts and steering gear. Use the same build commands with `launch` or `forklift` as the file stem. Check `--gallery pilot`, `--gallery berth` and `--gallery truck` for their placements in Varvet.

The [freight container](container.py) and [cable reel](reel.py) put the replaceable finish first. `asset::variant` can repaint the corrugated steel or cable per instance. Secondary finishes, profiles and collision shapes remain shared. Check the different sizes and finishes with `TT_WORLD=varvet cargo fly --gallery quay`.

The [yard tools](yard/blender.py) use Blender's BMesh to form the three-way
corner castings, pressed door skins and locking handles. The cable drum uses
the same tools for sawn cheeks and pressed spindle flanges. The seat and
mudguards follow the lift truck's wheel and cockpit datums. The [source mesh
library](yard/fittings.obj) keeps each component in its local frame in metres.
Blender tessellates the faces at 0.1 mm precision. The [assembly helper](yard/__init__.py)
mirrors windings and assigns the parent model's finishes. This lets the game,
Studio and the portable model check use the parts without a Blender install.

Run these commands from the repository root with Blender 5.3.1 to check the
tooling and open all three assembled models. Each assembly has a named parent
in the Outliner. The `COLLIDER_` meshes are hidden. The container's side card
is blank until [Varvet](../src/world/blueprint/varvet/district/cargo.rs) adds
the unique number used by flight notes.

The inspection scene uses base materials and a neutral light rig. Check
rain, exposed primer, timber grain and wear in the game. Keep the 12.19 m
box, 1.922 m rolling diameter and 4.685 m truck envelope aligned with the
contacts. The drum's axis is local Y. The forks point down local +X.

```sh
blender=/Applications/Blender.app/Contents/MacOS/Blender
"$blender" --background --factory-startup --python-exit-code 1 --python art/yard/blender.py -- --check
for part in container reel forklift; do
    python3 -B "art/$part.py" "target/varvet-blender/built/$part.glb"
done
"$blender" --background --factory-startup --python-exit-code 1 --python art/assembly.py -- varvet
open target/varvet-blender/varvet.blend
```

After changing a tool, run the Blender command without `-- --check`. Inspect
`target/varvet-blender/fittings.blend`, copy `target/varvet-blender/fittings.obj`
to `art/yard/fittings.obj` and regenerate the three GLBs. Rebuild the packs
and [distance profiles](#distance-profiles-for-metal) together.

```sh
for part in container reel forklift; do
    scripts/compile-model "target/varvet-blender/built/$part.glb" "art/$part.fmp"
done
scripts/pack-distance --encoder /path/to/astcenc
scripts/check-models
for view in freight cargo cable truck cabside tunnel; do
    TT_WORLD=varvet cargo fly --gallery "$view"
done
```

Inspect the sail across the corrugations at `cargo` and along the fold at
`freight`. The two sides of the cable drum have opposite roll arrows. Fly
the open boxes along Y = 35 m at Z = 8.3 m. The partly open west door narrows
the approach on the north side. Time the dedicated scenery passes with
`TT_WORLD=varvet cargo fly --bench freight`, then repeat with `reels` and
`tunnel`. Keep the full flight budget separate.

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

The [shop workbench](coast/store.py) carries the pressed ice cream pans,
three sculpted fills, the serving spade and waffle cone, a miniature sloop,
a storm lantern and the forged hardware on the fish sheds. In Blender 5.3.1,
omit `-- --check` to recreate `target/varvet-blender/coast/store.blend`.
After reviewing the new geometry, copy the neighbouring `store.obj` into
`art/coast/` and rebuild the chandler, kiosk and shed doors together.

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

```sh
blender=/Applications/Blender.app/Contents/MacOS/Blender
"$blender" --background --factory-startup --python-exit-code 1 --python art/coast/store.py -- --check
mkdir -p target/varvet-blender/built
python3 -B art/shed.py
python3 -B art/skaret.py kiosk
python3 -B art/handel.py
for part in port kiosk handel; do
    cp "target/$part.glb" target/varvet-blender/built/
    scripts/compile-model "target/$part.glb" "art/$part.fmp"
done
scripts/pack-distance --encoder /path/to/astcenc
"$blender" --background --factory-startup --python-exit-code 1 --python art/assembly.py -- handel
open target/varvet-blender/handel.blend
TT_WORLD=skaret cargo fly --gallery sundae
```

## Coastal fleet

The [snipa](fishing.py), [net cutter](fiskare.py) and [sloop](seglare.py) use
one section builder for hull planking, camber, cap rails and tapered contacts.
Set each draft in metres below mean water and keep the deployment height in
[boats.rs](../src/world/blueprint/skaret/harbour/boats.rs) in sync. The first
material controls the hull finish. Trim, spars, rigging and gear stay separate.

The [boat workbench](coast/craft.py) forms the hollow tyre carcasses, padded
helmsman's chair, hooded chart plotter, spoon blades, sheet winch, lockers
and gathered mainsail cover in Blender. Each sling on the cutter meets a
thimble on the real gunwale. The [pier workbench](coast/blender.py) includes the iron
cleat, bent ash lobster pot, floating marker and rescue ring. Its final row
contains their inexpensive horizon profiles. Keep the rescue ring's centre
at the surveyed hook, 430.9 mm above the low point of its grab rope. All
three fittings replace brush-through trims on the [landing](../src/world/blueprint/skaret/harbour.rs).

Use Blender 5.3.1 to check both sources and inspect the complete game
assemblies. The first pair of commands verifies the indexed exports on disk.
Omit `-- --check` to recreate a Blender workbench under
`target/varvet-blender/coast/`. After editing the generators and reviewing
the tool meshes, copy the new `fittings.obj` and `craft.obj` into `art/coast/`.

```sh
blender=/Applications/Blender.app/Contents/MacOS/Blender
"$blender" --background --factory-startup --python-exit-code 1 --python art/coast/blender.py -- --check
"$blender" --background --factory-startup --python-exit-code 1 --python art/coast/craft.py -- --check
python3 -B art/fishing.py
python3 -B art/fiskare.py
python3 -B art/seglare.py
for part in knap tina krans; do
    python3 -B art/skaret.py "$part"
done
mkdir -p target/varvet-blender/built
for part in fiskare snipa seglare knap tina krans; do
    cp "target/$part.glb" target/varvet-blender/built/
done
for set in skaret brygga; do
    "$blender" --background --factory-startup --python-exit-code 1 --python art/assembly.py -- "$set"
    open "target/varvet-blender/$set.blend"
done
```

Keep the materials in the same order on both workbenches. The distance
build rejects a horizon that changes a finish or leaves the protected
outline. Verify the painter against the cleat at the end of the pier, then
follow it to the brass stem ring. Look across the folds of the sail cover
and through the cutter's cabin on the reciprocal approach.

```sh
for model in snipa fiskare seglare knap tina krans; do
    scripts/compile-model "target/$model.glb" "art/$model.fmp"
done
scripts/pack-distance --encoder /path/to/astcenc
scripts/check-models
for view in knap tina ring cutter snipa foredeck wheelhouse cockpit sail; do
    TT_WORLD=skaret cargo fly --gallery "$view"
done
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

The [bindery](home/bindery.py) and [bookcase](kokbok.py) share a cutting
list for eleven books. The vertical row rests 180 mm above the floor.
Four 42 mm volumes lie on the 522 mm shelf. Each contact follows the
boards of one book. Keep the 3.7 mm inset on the page block, a real
headband on both ends and enough subdivisions on the printed strokes
to follow the curve of the spine. The [placement](../src/world/blueprint/koket/furniture.rs)
uses the middle of the outside cover edges as its anchor.

The [hotplate workbench](home/appliances.py) models the filter folds,
wet grounds, carafe spout and hinge, coffee crema, cast fittings, scooped
wooden spoons, pantry clasps and the pierced handles on the boards. Use
Blender 5.3.1 to check the indexed geometry. Omit `-- --check` to recreate
the workbenches in `target/varvet-blender/home/`. After visual review, copy
the new `books.obj` and `appliances.obj` to `art/home/`.

```sh
blender=/Applications/Blender.app/Contents/MacOS/Blender
for part in bindery appliances; do
    "$blender" --background --factory-startup --python-exit-code 1 --python "art/home/$part.py" -- --check
done
mkdir -p target/varvet-blender/built
python3 -B art/kokbok.py
cp target/kokbok.glb target/varvet-blender/built/
scripts/compile-model target/kokbok.glb art/kokbok.fmp
"$blender" --background --factory-startup --python-exit-code 1 --python art/assembly.py -- books
open target/varvet-blender/books.blend
for part in brador redskap fika gryta kopp bryggare; do
    python3 -B art/kitchenware.py "$part"
    cp "target/$part.glb" target/varvet-blender/built/
done
"$blender" --background --factory-startup --python-exit-code 1 --python art/assembly.py -- kitchen
open target/varvet-blender/kitchen.blend
```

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
scripts/pack-distance --encoder /path/to/astcenc
scripts/check-models
TT_WORLD=koket cargo fly --gallery shelf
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
and Arm astcenc (verified with 5.7.1). The game reads the checked-in output.
Add `--verify` to rebuild both the profiles and the relief atlas in scratch
space and compare all four files without changing them.

```sh
scripts/pack-distance --encoder /path/to/astcenc
scripts/check-models
```

The two existing profiles remain in each FMP. The distance compiler clusters
the detailed mesh at 1/16 of its longest axis, refines the outline, then
stores an extra profile only when it removes more than 20% of the previous
coarse triangles. The model check verifies the input order and derived bytes.
The first 75 models fill the projection slots. The round bale uses
procedural straw and baked vertex visibility at all distances, preserving
the existing atlas. Update the layout and the matching offsets in
`mesh/distance.rs` and the shaders before adding more projections.

Two 1024² ASTC 8×8 layers contain 512 tiles. Six projections per mapped model store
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
