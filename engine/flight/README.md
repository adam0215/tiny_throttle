# Flight kernel

`Quad.step` advances the game and the lab by 2 ms. `Body.step` also accepts an ideal rate and thrust command via `Control.ideal`. Use the ideal path to isolate integration errors from controller and motor response.

Call `Clock.advance` or `Clock.rewind` with elapsed nanoseconds. Read `dropped_ns` before consuming the linear batch with `count()`. A frame can issue at most 16 ticks. Use `Clock.alpha()` for the display pose and `Quad.elapsed()` for weather and waves.

Local +X is forward, +Y left and +Z up. Positive rotation banks right, pitches nose down or yaws left respectively. Dynamics use SI units and radians. Pilot settings and telemetry use degrees per second. Every four-lane rotor value follows the same order as the mesh and audio.

| Lane | Motor |
| --- | --- |
| 0 | Front left |
| 1 | Front right |
| 2 | Rear left |
| 3 | Rear right |

## Editing a build

Keep the saved ID stable in `drone.blood`. Use the same build for `Quad.launch`, `Drone.profile` and `Drone.tune`. Select the propeller load curve independently of the ESC duty limit. Keep the payload, FPV mount, rim and motor positions aligned with [the aircraft mesh](../models/README.md).

Supply a validated `Field` and `Water` when a course uses sampled terrain or waves. Attach hull contacts before `partition`, with exactly `cells_needed(parts.len())` slots of caller-owned scratch. Validate saved poses with `Course.at(seconds)` and `Course.can_launch`. Contact and camera queries need the same water phase as the aircraft.

For excavated spaces, `Course.shell` borrows [triangles](facets.blood) and a depth-first cell tree from the [site](../world/excavation.blood). Use the same point and face arrays for rendering, clearance and acoustic paths. Body contacts sweep the aircraft envelope against each candidate triangle in body coordinates. The [edge tests](facet_tests.blood) cover both halves of a shared edge and the empty part of a triangle’s bounding box.

## Checks

Run `blood test engine/flight` from the project root. `blood test engine/flight --release --guard --skip-tag vm` checks the optimized native path. The default run also exercises the reversible clock property with Blood's shrinking test inputs. The batch tests enforce zero heap allocations and zero buffer copies for catch-up frames with 128 solids or 4,096 tree crowns.

Use `scripts/lab check` for scenario contracts and `scripts/lab parity` for every recorded observation. Add a fixed-input replay with an independently calculated expectation for any change a pilot can feel.
