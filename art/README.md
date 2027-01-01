# Scenery models

The game and Studio share [83 model IDs](../engine/workers/fmp_catalog.blood).
Each has an [editable Blood recipe](../engine/art/catalog.blood) and a checked-in
`.fmp` pack. Run these commands from the workspace root with Blood 0.0.25.

```sh
scripts/model tractor
scripts/compile-model target/tractor.glb target/tractor.fmp target/tractor.obj
scripts/check-models tractor
```

`scripts/model` prints the triangle count and the base offset in metres.
The optional third path to `scripts/compile-model` gets an inspection OBJ
with baked normals and lightmap UVs. Keep work in `target/` until reviewed.

```sh
scripts/fittings --check --recipe
scripts/fittings --check
scripts/check-models
scripts/check-models --portable
```

The full model check rebuilds the GLBs and FMPs in four concurrent batches
in memory, compares every pack byte for byte and validates the distance
resources. It leaves local exports alone. Pass one or more names to check
only those models. For comparisons across platforms, `--portable` reports
exact matches separately and permits one float32 step per RGB channel and
differences below 10⁻¹³ in nominally zero normal components. Positions,
indices, tags, ambient shading and collision proxies must match.

## Build a fitting from its recipe

Start with the [roadster](../engine/art/recipe_cycle.blood). Its six parts
share the wheel positions, crank centre and seat post. To change the rear
mudguard, edit `mudguard` and regenerate the workbench.

```sh
scripts/fittings --recipe farm/cycle
scripts/fittings --check --recipe farm/cycle
```

The first command writes `target/recipes/farm/cycle.glb` for inspection
and `target/recipes/farm/cycle.obj` for the scenery builder. It works even
when `art/farm/cycle.obj` is absent. The second command compares a fresh
export to the checked-in OBJ. Expect a difference while editing. Omit
`farm/cycle` from the check to compare all ten workbenches.

The [recipes](../engine/art/recipes.blood) reconstruct 67 Blender-authored
parts from 33,429 polygons. The generation and tessellation functions are
pure Blood. Inputs are dimensions, profiles and material slots. The 68,459
triangles, including the repeated dots over Ö on the books, reproduce the
original OBJ files byte for byte. Blender is optional.

| Workbench OBJ | Blood recipe | Rebuild after a change |
| --- | --- | --- |
| [`bale`](bale.obj) | [Barrel, bindings and straw](../engine/art/recipe_bale.blood) | `bale` |
| [`farm/machine`](farm/machine.obj) | [Tyres and tractor controls](../engine/art/recipe_machine.blood) | `tractor` |
| [`farm/linen`](farm/linen.obj) | [Cord, clips and sheets](../engine/art/recipe_linen.blood) | `tvatt` |
| [`farm/cycle`](farm/cycle.obj) | [Wheels, frame, controls and fittings](../engine/art/recipe_cycle.blood) | `cykel` |
| [`yard/fittings`](yard/fittings.obj) | [Castings, pressings and hardware](../engine/art/recipe_yard.blood) | `container`, `reel`, `forklift` |
| [`coast/store`](coast/store.obj) | [Shop displays and hardware](../engine/art/recipe_store.blood) | `handel`, `kiosk`, `port`, `vindskiva` |
| [`coast/craft`](coast/craft.obj) | [Marine equipment](../engine/art/recipe_craft.blood) | `snipa`, `fiskare`, `seglare` |
| [`coast/fittings`](coast/fittings.obj) | [Cleats, pots and lifebuoys](../engine/art/recipe_coast.blood) | `knap`, `tina`, `krans` and the three boats |
| [`home/books`](home/books.obj) | [Bindings, foil and illustration](../engine/art/recipe_books.blood) | `kokbok` |
| [`home/appliances`](home/appliances.obj) | [Kitchen fittings](../engine/art/recipe_appliances.blood) | [Countertop models](../engine/art/kitchenware.blood) using the edited part |

### Open a native Blender workbench

```sh
scripts/fittings --recipe --blend farm/cycle
scripts/assembly varvet target/varvet.blend
```

Open `target/recipes/farm/cycle.blend` to edit the six parts. The workbench
retains the original polygons, the order of the material slots and the names
of the parts. Use `--blend` with `--edit` or `--from` to inspect proposed
changes under `target/edited/`. Save your changes under a fresh filename
before rebuilding. To bring an edited model back, export the workbench to
GLB and follow the import steps below.

The assembly exports the complete layout with the camera and lights.
Collision proxies follow their models and start hidden. Use the Outliner
to inspect them. Blood [writes the Blender file](../engine/art/blend.blood)
directly from the [5.3.1 template](workshop/README.md#blender-layout).
For older versions use the GLB alongside the workbench, or choose a
`.glb` path for the assembly.

### Model a part

Each [form](../engine/art/forms.blood) has a local origin, Z up and
integer material slots from its [workbench palette](../engine/art/workbenches.blood).
Use metres. If a cutting list uses millimetres, call `m.scale(0.001)`
once after detailing that part. The following example makes a small axle
with one brass collar and a bent keeper.

```blood
priv fn axle() -> art.Form {
    let m = art.Form { name: "axle" }
    m.turn(art.ZERO, art.Y, [
        [-0.040, 0.006], [0.026, 0.006], [0.026, 0.011], [0.031, 0.011], [0.031, 0.006], [0.040, 0.006],
    ], 12, 0, true, [0, 0, 1, 1, 1, 0, 0])
    m.pipe([[0.0, 0.035, -0.012], [0.0, 0.035, 0.012], [0.004, 0.035, 0.015]], 0.001, 6, 0)
    move m
}
```

Set slot 0 to steel and slot 1 to brass in a two-finish palette.
Choose the construction that matches the part.

| Method | Geometry |
| --- | --- |
| `face` | Keep a polygon's winding. Use `loose` for isolated mounting points. |
| `bridge` | Join two closed rings of equal size in vertex order. |
| `loft` | Join sections. Wind the first section counterclockwise as seen from the last. |
| `turn` | Revolve pairs of axial distance and radius around a spindle. |
| `pipe` | Sweep a tube along a path. Supply `radii` to vary the radius per station. |
| `plate` | Extrude a counterclockwise outline from bottom to top. Positive bevels trim the perimeter and vertical corners. |
| [`sheet`](../engine/art/sheet.blood) | Thicken a folded grid, preserving its front surface and edge joints. |

`turn`, `pipe` and `loft` take a uniform material slot by default.
For a changing finish, pass one slot for the first cap, one per bridge
and one for the final cap. Keep both cap positions in the slot list even
when `caps` is false.

The [mesh builder](../engine/art/form_mesh.blood) stores local coordinates
at single precision before snapping to a 0.1 mm grid. It rotates each loop
to start at its least corner, preserving winding and repeated faces. The
[tessellator](../engine/art/tessellate.blood) checks the diagonals on folded
quads and clips concave outlines in their local plane. A collapsed corner
fails the export. [Wavefront output](../engine/art/wavefront.blood) keeps
isolated mounting points, including the eight welds behind the door pressing.

## Edit a fitting

To start from an existing OBJ, run the commands below.

```sh
scripts/fittings yard/fittings
scripts/fittings --check yard/fittings
```

This creates `target/fittings/yard/fittings.glb` and a round-tripped OBJ.
The check compares the round trip with [the source](yard/fittings.obj)
without writing it. To change the cable drum's wooden cheek, for example,
put the following in `target/cheek.json`.

```json
[
  { "shape": "timber", "scale": [1, 1, 1.05] }
]
```

```sh
scripts/fittings yard/fittings --edit target/cheek.json
```

Inspect `target/edited/yard/fittings.glb`. Its companion OBJ is the proposed
source. [Adjustments](../engine/art/adjust.blood) run in file order on
local vertices. All copies of the same point receive the same displacement.

| Field | Effect |
| --- | --- |
| `shape` | Select the name following `o` in the source OBJ. |
| `min_m`, `max_m` | Restrict the change to a local XYZ box. Omit both to select the whole part. |
| `feather_m` | Fade the displacement smoothly to zero outside the selection. |
| `origin_m` | Place the local pivot. The default is the object origin. |
| `scale` | Supply three positive factors along the local axes. |
| `angles_deg` | Rotate about X, Y and Z in that order. |
| `offset_m` | Translate the result in local metres. |
| `twist_deg_m`, `taper_per_m` | Vary the Z rotation and radial scale with height above the pivot. |

For a topology change, import the workbench GLB into a glTF editor and edit
the vertices of the named parts. Preserve each object's local origin, its
name and the number at the start of each material name. Keep the objects
independent. Their positions on the bench serve only to separate the parts.
Export the entire workbench as a single uncompressed GLB with Y up.

```sh
scripts/fittings yard/fittings --from target/modified.glb
```

Both `--from` and `--edit` write under `target/edited/`. Use `--recipe`
with either option to start from a fresh build. When used together,
the imported geometry receives the adjustments. The importer restores the
original ordering for unchanged triangles, checks winding and multiplicity,
and rejects missing objects or faces that collapse on the source grid.
The ten workbenches have been round-tripped through Blender 5.3.1.

### Publish a change

Before publishing an edit from JSON or a GLB, put the intended change
in the corresponding Blood recipe. Regenerate it with `--recipe` and
check the shape in the preview. The two fitting checks exercise different
paths. `--check` verifies OBJ interchange, and `--check --recipe` detects
a mismatch between a recipe and its checked-in OBJ. If you deliberately
changed the number of parts or triangles, review the [count test](../engine/art/recipes.blood)
in the same change.

For the yard example, the following commands replace the reviewed OBJ and
its affected packs, then rebuild the [distance data](#distance-profiles-for-metal).

```sh
(
    set -e
    scripts/fittings --recipe yard/fittings
    cp target/recipes/yard/fittings.obj art/yard/fittings.obj
    scripts/fittings --check --recipe yard/fittings
    scripts/fittings --check yard/fittings
    for model in container reel forklift
    do
        scripts/model "$model"
        scripts/compile-model "target/$model.glb" "art/$model.fmp"
    done
    scripts/pack-distance --encoder /path/to/astcenc
    scripts/check-models
)
```

## Inspect an assembly

`scripts/assembly varvet` creates `target/varvet-assembly.glb` from the
current recipes and part sources. Use the same command with `skaret`,
`brygga`, `handel`, `books`, `tractor`, `cycle`, `linen` or `kitchen`.
An optional second argument selects the output file.

The [arrangements](../engine/art/assembly.blood) have a calibrated camera,
a neutral floor and an unobstructed default view. Select the `Contacts`
scene where available to inspect proxies separately. The [glTF exporter](../engine/art/inspection.blood)
samples each of the two rectangular lights at four points. Glass, emitting
surfaces and exposed metal use inspection materials. Check wetness, wind,
wood grain, decals and wear in the game with the [gallery](../engine/world/gallery.blood).

```sh
TT_WORLD=varvet scripts/fly --gallery cargo
TT_WORLD=appelbacken scripts/fly --gallery tractor
TT_WORLD=skaret scripts/fly --gallery sundae
TT_WORLD=koket scripts/fly --gallery coffee
scripts/studio render 'workspace world; world appelbacken; fly 2.55 -12.45 25.9 -38 -6; zoom 1.2'
```

## Placement notes

### Äppelbacken

* The [bale](../engine/art/bale.blood) winds around Z with a 120 mm seam
  pitch and two bindings at ±338 mm. Keep its 1.45 m diameter, 1.31 m axial
  length and one round contact on the spindle. Both finishes use tag 27.
  [Local XY coordinates](../engine/world/mesh_units.blood) keep the spiral
  continuous. Inspect `bales` and `straw`.
* The [tractor](../engine/art/tractor.blood) rests on the loaded tyre radius.
  Keep the tread, sprung seat, open steps and four gauges clear of the glass.
  Check the [roadster](../engine/art/orchard.blood) against its central contact
  in [the garden](../engine/world/farmstead_domestic.blood).
* The wash line follows `z = 2.15 + 0.01375 x²`. Keep its six sheet contacts
  and [WASH_LINE](../engine/world/mesh_plants.blood) aligned. Tag 24 carries
  the wind response of the fabric. The clips and wire stay fixed.
* The [joinery](../engine/art/carpentry.blood) uses local Y = 0 for the wall,
  a 112 mm pane recess and a 271 mm sill projection. Update the [placement
  helpers](../engine/world/mesh_carpentry.blood) with the dimensions. Check
  `veranda`, `hayloft` and `timing`. The [pavilion](../engine/art/timing.blood)
  has separate pier, tread, brace and rail contacts so the undercroft stays open.

### Varvet

* Check the [fitting bench](../engine/art/fitters.blood) in `fitters`.
  Keep the pool of light on the drawing and leave the flight line above
  the lamp clear. Inspect the shop from `shift` and the rails in `running`.
  Use `moored` and `waterline` for the tug's fenders and draught marks.
* The [tug](../engine/art/workboat.blood) draws 1.78 m. Adjust its
  half-breadth curve for the waterline and its moulded sections for flare.
  The [launch](../engine/art/launch.blood) draws 740 mm. Keep both offsets
  aligned with the [quays](../engine/world/shipyard_quays.blood).
* The [container](../engine/art/container.blood) is 12.19 m long. The
  [reel](../engine/art/reel.blood) rolls on a 1.922 m diameter about local Y.
  `Scene.variant` can change the first finish on each. The 4.685 m
  [forklift](../engine/art/forklift.blood) has two independent fork contacts
  pointing along +X. The container number comes from [cargo placement](../engine/world/shipyard_cargo.blood).
  Inspect `cargo`, `freight`, `cable`, `truck`, `cabside` and `tunnel`.
* Fly the open boxes along Y = 35 m at Z = 8.3 m. Watch the west door on
  the north approach. Time `TT_WORLD=varvet scripts/fly --bench freight`
  and repeat with `reels` and `tunnel`. These passes isolate scenery costs.
* In the [cranes](../engine/world/shipyard_cranes.blood), the four cables
  meet the grooves 536 mm below the top of the [hook](../engine/art/hoist.blood).
  The [chain](../engine/art/sling.blood) hangs from its own master link.
  Each [plate bundle](../engine/art/plates.blood) has separate bearers.
  The [bogie](../engine/art/bogie.blood) uses rails 1.896 m apart. The
  [girder](../engine/art/girder.blood) repeats four times in the hall and
  six on the gantry with openings through both webs.
* Rebuild `cabin`, `launch` and `workboat` together when changing the
  [operator station](../engine/art/operators.blood). Use the `dock`,
  `threshold`, `cab`, `fanlight` and `machinery` shots to inspect glazing
  and folded sheets. Tyre and bedplate minima set the floor heights of
  the [welder](../engine/art/welder.blood) and [winch](../engine/art/winch.blood).

### Skäret

* The [chapel](../engine/art/chapel.blood) starts at the nave floor.
  Meet the west steps at the sampled hill height. Keep the
  [pavilion](../engine/art/pavilion.blood) deck level with the terrace
  and the aisle open through both doors. The [estate](../engine/art/estate.blood)
  rests on the tread patches. Check `chapel`, `terrace`, `cafe` and `estate`.
* The [chandler](../engine/art/handel.blood) faces +Y. Leave the passage
  under the valance clear at every detail level. The shop workbench shares
  its lantern, sailboat, ice cream pans and forged hardware with the
  [kiosk](../engine/art/pier.blood) and [boathouse](../engine/art/shed.blood).
  Inspect `street`, `handel` and `sundae`.
* The [fleet](../engine/art/fishing.blood) shares a hull section builder.
  Match each draft to the [mooring height](../engine/world/archipelago_boats.blood).
  Keep hull paint first and rigging separate. The net cutter's slings meet
  thimbles on the gunwale. The [pier fittings](../engine/art/coast.blood)
  include cheaper horizon meshes. Keep the ring's centre 430.9 mm above
  the lowest point of its grab rope and aligned with the [landing](../engine/world/archipelago_landing.blood).

### Köket

* The [room fixtures](../engine/art/koket.blood) use metres. Each bend
  in the mixer and chairs has its own contact. Keep the oven opening
  clear to the rack. The runner drops 245 mm on either side.
* [Countertop pieces](../engine/art/kitchenware.blood) start in millimetres
  facing −Y. Include leads and sockets in bounds and place the back of the
  socket against the [wall](../engine/world/kitchen_counter.blood). The linen
  hem drops 178 mm below its support. Keep the shelf brackets open.
* The [bookcase](../engine/art/kokbok.blood) and bindery use one cutting
  list. Seven standing volumes rest 180 mm above the floor. Four 42 mm
  volumes lie on the 522 mm shelf. Preserve the 3.7 mm page inset, headbands,
  curved title strokes and individual contacts. [Placement](../engine/world/kitchen_furniture.blood)
  uses the middle of the outside cover edges.
* For [flowers](../engine/art/blomster.blood), align [`plant_lip`](../engine/world/mesh_units.blood)
  with the rim. Only the free stem bends. Check `shelf`, `joinery`, `sink`,
  `coffee`, `hob` and `shelves`.

## Add a model

1. Author in metres with Z up. The [kit](../engine/art/kit.blood) groups
   faces by finish. Use [`tube` and `bezier`](../engine/art/tube.blood) for bent
   pipes, [`shell`](../engine/art/turning.blood) for turned sections and
   [`plate`](../engine/art/plate.blood) for counterclockwise convex bevels.
   Separate [decals](../engine/art/decal.blood) by at least one near vertex cell.
2. Apply shear before export. A finish ending in `@N` selects a [surface](../engine/world/mesh_finish.blood),
   for example `Pine@17`, `Brick@18` or `Rubber@7`. Use `Glass@15` for
   reflective windows and `Pane@29` to see through to real interior geometry.
   Untagged finishes use emissive, metal and roughness factors.
3. Give closed panes a frame and a contact. Name separate contact meshes
   `COLLIDER_box_01` or `COLLIDER_cylinder_01` and keep cylinder shafts along
   local Z. Leave passable details clear. Split solid supports around openings
   so the aircraft and [baked lighting](../engine/lighting/bake.blood) can pass.
4. Export static triangulated GLB 2.0 with normals. Separate glTF with relative
   `.bin` buffers beneath its directory also works. The [compiler](../engine/forge/import.blood)
   composes node transforms, restores Z up and centres referenced bounds.
   It rejects image maps, sparse accessors, animation, skinning and morphs.
5. Register the recipe and append an ID to the [catalog](../engine/workers/fmp_catalog.blood).
   Existing IDs must retain their order for saved scenes. Use [`Scene.on_base`](../engine/world/mesh_catalog.blood)
   for support point and scale, or `Scene.place_model` for centre and size.
   Inspect placement in Studio with `workspace world; palette Tractor; place 5 4; focus`.

Each pack supports 128 material groups, 512 proxies and 64 MiB. Every detail
level of each finish has a separate 16-bit index space. The [simplifier](../engine/forge/simplify.blood)
checks the silhouette in 26 directions, refines cells where the outline was
lost and retains near geometry if refinement is insufficient. Area-weighted
normals and ambient visibility follow the near surface. The [UV exporter](../engine/forge/atlas.blood)
uses a common texel scale, one-texel gutters and a minimum of two texels per
axis. The [runtime decoder](../engine/workers/fmp.blood) verifies a pack
before the compiler replaces a file.

## Distance profiles for Metal

The game reads the checked-in profiles. Rebuilding them uses Arm `astcenc`
5.7.1. Supply `--encoder` if the binary is outside `PATH`.

```sh
scripts/pack-distance --encoder /path/to/astcenc
scripts/pack-distance --encoder /path/to/astcenc --verify
scripts/check-models
```

The [distance compiler](../engine/forge/distance.blood) clusters the detailed
mesh at 1/16 of its longest axis, refines the silhouette, then stores an
extra profile only where it removes more than 20% of the coarse triangles.
`bale`, `knap`, `tina` and `krans` supply authored replacements. Preview
one with `scripts/model bale target/bale-far.glb --horizon`.

The first 75 models fill 450 projection slots. Each of six projections
stores normal XY, hemisphere visibility and depth. Five intact building
kits have twelve views each. Two masks cover the broadleaf and conifer
crowns. These 512 tiles occupy two 1024² ASTC 8×8 layers. The fallback
uses 32² tiles. Update [the mesh lookup](../engine/world/mesh_distance.blood)
and shaders together before extending the layout. Collision and the
static shadow bake are independent of these resources.

Use `TT_DISTANCE=0` to keep both original mesh levels for comparison.
Run `scripts/check-environments baseline` and then
`scripts/check-environments revision --against baseline --world varvet`
on Apple Silicon. Inspect draw counts and triangle counts together. An
extra level can split an instanced draw. Keep the GPU idle during timing.

```sh
blood test engine/art engine/forge engine/workers
blood test engine/world/mesh_model_tests.blood engine/world/mesh_catalog_tests.blood
```

## Measure procedural materials

Run `scripts/check-astc --encoder /path/to/astcenc` with Arm astcenc 5.7.1.
The [audit](../engine/tools/check_astc.blood) compares all 41 procedural
materials across nine mip levels in linear ASTC 4×4. It records PSNR,
the 95th percentile of each channel's absolute error and the largest
error in `target/astc-test/metrics.json`.

Each worker generates one [material](../engine/surfaces/bake.blood) and
uses a private directory for the encoder. Results stay in atlas order.
The new report replaces the previous one only after every layer succeeds.
Use `BLOOD_THREADS=2 scripts/check-astc` to limit parallel work when
the encoder is on `PATH`.

## Other assets

See the [aircraft builders](../engine/models/README.md), [workshop](workshop/README.md),
[surface scans](scans/README.md), [sky packs](skies/README.md) and
[sound sources](samples/README.md). The renderer uses the [Tony McMapface](https://github.com/h3r2tic/tony-mc-mapface)
[colour lookup table](color/tony.dds) by Tomasz Stachowiak, distributed
under the [MIT licence](color/LICENSE-MIT).
