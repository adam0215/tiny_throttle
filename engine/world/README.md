# Build a location

Start with the [environment principles](../../environments.md). Choose an approach, a flight line and a way out. Fly it in both directions. Check what the pilot can see on approach before adding fine detail.

| Location | Authoring entry | Useful cameras |
| --- | --- | --- |
| Blueprint | [Training course](design.blood) | `launch` |
| Varvet | [Shipyard](shipyard.blood) | `hall`, `quay`, `splash` |
| Äppelbacken | [Farmstead](farmstead.blood) | `orchard`, `canopy`, `stream` |
| Skäret | [Archipelago](archipelago.blood) | `street`, `boardwalk`, `tide` |
| Köket | [Kitchen](kitchen.blood) | `joinery`, `island`, `book` |

[Place](places.blood) holds stable IDs, lighting, grid spacing and launch points. [Gallery](gallery.blood) holds camera poses and [probes](probes.blood) supplies the six authored local reflection probes per location. [Place.scene](scene.blood) builds the same scene for the game, [Studio](../studio/README.md) and CPU tests.

## Dimensions and contacts

Use metres and full extents. Local +X points forward, +Y left and +Z up. [Scene.solid, obb, pillar and limb](primitives_contact.blood) create physical obstacles alongside their surfaces. `Scene.group` moves and rotates an entire assembly around its pivot. Use `trim` for details that a propeller can brush through. Check the collision view with `TT_DEBUG=7`.

Author height in [ground](ground.blood) and use `Place.footing` at the final XY coordinates. It samples the same triangles that support a landing. Keep `Place.pitch` in metres across the terrain, shoreline and physics. The [terrain mesh](land.blood), [soil](soil.blood), [grass](meadow.blood), [tree planting](planting.blood) and [horizon](horizon.blood) build from this survey. Keep roots and fallen fruit on the local surface.

Use the [model workbench](../../art/README.md) for imported assemblies. Append new pack IDs to the [catalogue](../workers/fmp_catalog.blood) to preserve existing saved IDs. A new primitive also needs its [surface](mesh_surface.blood), [mesh profiles](mesh_profiles.blood) and [scene packet](scene_packet.blood) to agree. Check near and far silhouettes against the contact geometry.

## Paint and light

`Surface.paint` stores three sRGB channels and a finish tag. The [mesh builder](mesh_build.blood) classifies dry, shore, caustic and level surfaces. The [finish table](mesh_finish.blood) supplies the Metal entry points for those layers. The [regional shader](../../shaders/flight/regional.metal) shares its material response with the editor.

- Finish 2 marks a luminous strip or bulb. Finish 16 marks an opal diffuser. Give each bulb a separate connected component. [Lamp placement](../lighting/lamps.blood) uses the emitting bounds, so keep the housing separate. A broad, thin horizontal diffuser can light the floor below.
- Finish 15 makes a reflective window on a sealed building. Finish 29 draws a transparent pane after opaque geometry. Model the interior and frame. Supply a separate contact for closed glass.
- [Daylight](daylight.blood) controls the sun, sky and twilight. Changes to static geometry and lightmap receivers require a new bake. Compare the same camera at noon and dusk, then inspect the lamps at night. Keep source captures local and outside the build.

## Water and moving scenery

[Site](site.blood) owns the playable survey, fixtures and moorings. The [flight spectrum](../flight/water.blood) supplies displacement and timing constants to [Metal](../render/shaders.blood). The [seabed](bathymetry.blood), [harbour](harbour.blood) and [shore](shore.blood) determine depth, reflections and run-up. The [gauge](water_gauge.blood) checks the CPU model against the [Metal surface](../../shaders/flight/water.metal). Recheck low passes, impacts, reflected waves and rewind together.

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
