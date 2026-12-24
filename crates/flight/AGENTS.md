# Flight kernel

`Quad::step` in `src/quad.rs` advances the playable aircraft and `cargo lab` by one fixed tick. `Body::step` in `motion.rs` integrates both physical and ideal controls.

| Change | Edit | Focused check |
| --- | --- | --- |
| Stick curve, Actual Rates or PID | `src/acro.rs` | `cargo lab check scenarios/freestyle.json` |
| Aircraft catalogue, dimensions, gains or mass | `src/drone.rs` and `src/drone/` | `cargo lab check scenarios/whoop.json scenarios/whoop-roll.json scenarios/scout.json scenarios/scout-roll.json scenarios/scout-coast.json` |
| Mixer, motors or airflow | `src/propulsion.rs` | `cargo test -p frottle-flight` |
| Wind, gusts or terrain shelter | `src/wind.rs` | `cargo lab check scenarios/crosswind.json scenarios/shelter.json scenarios/canopy.json` |
| Ceiling, wall or downstream rotor | `src/propulsion/inflow.rs` | `cargo lab check scenarios/ceiling.json scenarios/wall-flow.json scenarios/rotor-wake.json` |
| Shaft load, current or battery sag | `src/pack.rs` and `src/propulsion/drive.rs` | `cargo lab check scenarios/spool.json scenarios/sag.json scenarios/powerloop.json` |
| Contact response and surface height | `src/contact.rs` and `src/quad.rs` | `cargo lab check scenarios/scrape.json scenarios/crash.json scenarios/whoop-wall.json scenarios/whoop-gap.json` |
| Fixed clock and interpolation | `src/lib.rs` | `cargo test -p frottle-flight` |

Local +X is forward, +Y left, +Z up. A positive rotation banks right, pitches nose down or yaws left respectively. Dynamics use SI units and radians. Pilot settings and telemetry use degrees per second. Keep motor order front-left, front-right, rear-left, rear-right across graphics and audio.

Add a build to `Drone`, `Drone::ALL` and the profile match. Keep its saved string ID stable. Use `Quad::launch` and `Tune::for_drone` with the same model. Match the collision envelope, FPV mount, motor centres and rim dimensions to the mesh. Validate saved positions with `Course::can_launch` at the current wave time.

Keep the crate free of std, alloc and platform code. Add a fixed-input lab replay with a physical expectation for a change players can feel.
