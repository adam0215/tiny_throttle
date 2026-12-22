# Reproduce a flight

```sh
cargo lab check
cargo lab check scenarios/gap.json
cargo lab trace scenarios/gap.json > /tmp/gap.jsonl
```

The runner uses the production fixed step and geometry queries. Each command writes JSON Lines. A failure returns a nonzero exit code. Trace emits the state after each tick and a final check result. The order of `first_contact_ticks` follows `boxes`.

Copy the closest JSON file here. The suite discovers every top-level JSON file in name order. Use a short recording, a descriptive name and an expected result derived from the behavior you want.

- [Hover](hover.json) and [free fall](free-fall.json) check motion in SI units. World Z points up. The body starts level, facing +X. Velocity defaults to zero.
- [Roll](roll.json) and [yaw](yaw.json) drive local X, Y, Z angular rates in degrees per second, up to 2,000 per axis. Each segment holds its inputs for an integer number of 2 ms ticks. Throttle is linear from 0 to 1. The reference model hovers at 0.25 with gravity 9.80665 m/s². It assumes ideal rates and omits drag, motors and PID dynamics.
- [Gap](gap.json) checks the first tick in which the drone's center touches each closed, axis-aligned box. Omit `first_contact_tick` to require a clear path. Contact is a measurement and does not change the trajectory.
- [View](view.json) checks IDs in scene order inside a camera-centered cube. Its half-width is `radius_m`. This is a conservative spatial query before projection.

Each `expect` applies at the end of its segment. Compare any combination of `position_m`, `velocity_mps`, `forward`, `up` and `view`. Absolute tolerance applies per numeric component and defaults to zero. Add segments for intermediate checks. Unknown fields, duplicate IDs, invalid controls and missing assertions fail the run.
