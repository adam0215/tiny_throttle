# Build a location

Start with the [environment principles](../../environments.md). Choose an approach, a flight line and a way out. Fly it in both directions. Check what the pilot can see on approach before adding fine detail.

| Location | Authoring entry | Useful cameras |
| --- | --- | --- |
| Blueprint | [Training course](design.blood) | `launch` |
| Varvet | [Shipyard](shipyard.blood) | `hall`, `shift`, `running`, `fitters`, `quay`, `splash`, `moored`, `waterline` |
| Äppelbacken | [Farmstead](farmstead.blood) | `orchard`, `canopy`, `stream` |
| Skäret | [Archipelago](archipelago.blood) | `street`, `boardwalk`, `tide` |
| Bergrummet | [Mobilisation store](bergrummet.blood) | `portals`, `turbine`, `hoist`, `race`, `bypass`, `fracture` |
| Köket | [Kitchen](kitchen.blood) | `joinery`, `island`, `book` |

[Place](places.blood) holds stable IDs, lighting, grid spacing and launch points. [Gallery](gallery.blood) holds camera poses and [probes](probes.blood) supplies the six authored local reflection probes per location. [Place.scene](scene.blood) builds the same scene for the game, [Studio](../studio/README.md) and CPU tests.

See [West coast rock](ledges.md) for glacial profiles, wave erosion, the soil line and close gallery views.

## Dimensions and contacts

Use metres and full extents. Local +X points forward, +Y left and +Z up. [Scene.solid, obb, pillar and limb](primitives_contact.blood) create physical obstacles alongside their surfaces. `Scene.group` moves and rotates an entire assembly around its pivot. Use `trim` for details that a propeller can brush through. Check the collision view with `TT_DEBUG=7`.

Author height in [ground](ground.blood) and use `Place.footing` at the final XY coordinates. It samples the same triangles that support a landing. Keep `Place.pitch` in metres across the terrain, shoreline and physics. The [terrain mesh](land.blood), [soil](soil.blood), [grass](meadow.blood), [tree planting](planting.blood) and [horizon](horizon.blood) build from this survey. Keep roots and fallen fruit on the local surface.

Use the [model workbench](../../art/README.md) for imported assemblies. Append new pack IDs to the [catalogue](../workers/fmp_catalog.blood) to preserve existing saved IDs. A new primitive also needs its [surface](mesh_surface.blood), [mesh profiles](mesh_profiles.blood) and [scene packet](scene_packet.blood) to agree. Check near and far silhouettes against the contact geometry.

## Paint and light

`Surface.paint` stores three sRGB channels and a finish tag. The [mesh builder](mesh_build.blood) classifies dry, shore, caustic and level surfaces. The [finish table](mesh_finish.blood) supplies the Metal entry points for those layers. The [regional shader](../../shaders/flight/regional.metal) shares its material response with the editor.

- Finish 2 marks a luminous strip or bulb. Finish 16 marks an opal diffuser. Give each bulb a separate connected component. [Lamp placement](../lighting/lamps.blood) uses the emitting bounds, so keep the housing separate. A broad, thin horizontal diffuser can light the floor below.
- Finish 15 makes a reflective window on a sealed building. Finish 29 draws a transparent pane after opaque geometry. Model the interior and frame. Supply a separate contact for closed glass.
- [Daylight](daylight.blood) controls the sun, sky and twilight. Changes to static geometry and lightmap receivers require a new bake. Compare the same camera at noon and dusk, then inspect the lamps at night. Keep source captures local and outside the build.

## Bergrummet

The 192 m vehicle tunnel follows Y = 0. The return tunnel runs along Y = 24. Three crosscuts at X = −72, 0 and 72 m connect the two lanes. The [command gallery](bergrummet_command.blood) has two open window bays at X = 3 and 11 m. The [flight checks](bergrummet_tests.blood) cover the low circuits and the elevated return, the window gaps, the bridge and the sealed ends.

Three [numbered portals](bergrummet_portals.blood) lead south. Follow the amber lights at 04 (X = −52 m) to the [turbine hall](berg_turbine.blood), or the white lights at 05 (X = 52 m) to the [lift shaft](berg_shaft.blood). Both chambers rise 19 m above the slab. Door 06 (X = −14.5 m) opens onto a conveyor in the [high gallery](berg_race.blood).

Launch from the turbine floor and follow Y = −36 m through the high gallery into the shaft. Fly back through the low bypass at Y = −60 m. The upper lane clears the pipe deck at Z = 3.95 m. Below the deck, weave between the supports. When entering from another location the menu highlights the turbine hall. Keep the two machine halls in slots 5 and 6 to preserve saved launch indices.

Each `bore` in [the plan](bergrummet.blood) removes rock from floor to crown on a half-metre lattice. [Excavation](excavation.blood) joins the fifteen floor-level cuts and the spherical cuts along `BERG_DRILL` before rounding and triangulating. The raised bore behind the lift has its own rock floor. Keep both exits at the water mains open. The [curved sweeps](bergrummet_lines_tests.blood) check them in both directions. To widen a passage, move its edges in half-metre steps and follow with the railings, pipes and suspension rods. Check the sides of each junction with `TT_WORLD=bergrummet scripts/fly --gallery crossover`.

The [coastal granite model](geology.blood) supplies the dipping beds and cross joints. The [mesh](mesh_rock.blood) carries their two continuous phases in `bevel.xy`, marker 18 in `bevel.z` and cavity exposure in `bevel.w`. Keep the coordinates unwrapped when crossing a draw boundary. [Metal](../../shaders/flight/regional.metal) maps the two phases back to the signed distances in the [concrete and paving fracture map](../surfaces/finish.blood). Check the vein up close with `TT_WORLD=bergrummet scripts/fly --stability fracture`. The [flight shell](../flight/facets.blood) uses the same point IDs, winding and diagonals as the render mesh. Inspect normals with `TT_DEBUG=2` and collision with `TT_DEBUG=7`.

The [work lights](../../shaders/flight/worklights.metal) use sixteen perspectives in the unused sun atlas. Each beam in the [air volume](../../shaders/flight/haze.metal) samples the same shadows as the floor and the aircraft. Keep the lenses and aims aligned with their housings. Inspect the falloff with `TT_WORLD=bergrummet scripts/fly --gallery runner,hoist,chute`.

Keep the tube positions and two failed service fittings in [the electrical installation](bergrummet_power.blood), [diffuse lighting](../../shaders/flight/transport.metal) and [puddle reflections](../../shaders/flight/regional.metal) in sync. The slab receives contact shadows and seepage at Z = 0. The [listener](../sound/listener.blood) traces longer axial paths to the actual pressure doors. Compare `TT_WORLD=bergrummet scripts/fly --listen` with `TT_WORLD=bergrummet scripts/fly --listen tunnel`.

## Water and moving scenery

[Site](site.blood) owns the playable survey, fixtures and moorings. The [flight spectrum](../flight/water.blood) supplies displacement and timing constants to [Metal](../render/shaders.blood). The [seabed](bathymetry.blood), [harbour](harbour.blood) and [shore](shore.blood) determine depth, reflections and run-up. The [gauge](water_gauge.blood) checks the CPU model against the [Metal surface](../../shaders/flight/water.metal). Recheck low passes, impacts, reflected waves and rewind together.

The two fishing boats leave the harbour in `departure` and `outbound`. Run `TT_WORLD=skaret scripts/fly --gallery stern,rollers,turn` to see their wake from the transom, the waterline and above. Six timed stern positions bend a single [wake profile](ship_profile.blood) around each turn. [Flight](../flight/ship_wake.blood) and [water shading](../../shaders/flight/water.metal) read the same millimetre heights. Compare all 1,024 samples near the hulls and bends with `scripts/fly --check-views alignment skaret`.

`Wake.contact` samples pilot impulses on the simulation clock. `Wake.with_course` lends the disturbed surface to simulation, camera and listening code. Keep the CPU data used by spray, moving boats and the collision queries alive after the GPU buffers have been uploaded. See the [water and smoke experiments](../review/README.md).

## Check a change

```sh
blood --frozen test engine/world
scripts/check-models
scripts/lab check
TT_WORLD=skaret scripts/fly --gallery boardwalk
TT_WORLD=skaret TT_DEBUG=7 scripts/fly --gallery boardwalk
scripts/fly --check-views maps skaret
scripts/fly --check-views alignment skaret
```

Run the [full graphics checks](../render/README.md) after changing shared shaders, lighting, visibility or fluid behavior. Keep the original result, add a reproducer and compare on the same camera path.
