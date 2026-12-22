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

## Freestyle simulation

```sh
cargo lab check scenarios/freestyle.json scenarios/scrape.json
cargo lab trace scenarios/freestyle.json > /tmp/roll.jsonl
```

Add `"quad": {}` at the scenario root for the playable quad, including motor response, PID, drag and solid collisions. Set `rates_dps`, `center_dps` or `expo` inside `quad` to override the defaults. Each triple is in roll, pitch, yaw order. Segment `axes` are normalized sticks from −1 to +1. Positive means right roll, nose down and left yaw. Omitted axes are centred. Throttle is the positive half of the calibrated stick. The optional scalars `throttle_mid` and `throttle_expo` default to 0.30 and 0.25. Mid is the level hover point once the motors spin up.

- [Powerloop](powerloop.json) enters the Blueprint decks at 23 m/s, punches past the far edge, reverses direction, clears the 13.5 m roof and returns under the first floor. The replay uses the three slabs along the open centre aisle.
- [Half throttle](half-throttle.json) starts at rest. About 29.4% of full thrust at half stick and 24 ms of effective spin-up loss give `(0.294 × 7.99 × 0.226 − 0.25) × g ≈ 2.75 m/s` upward before drag.
- [Coast](coast.json) cuts power from 20 m/s. Integrating `dv/dt = −0.28588v − 0.015886v²` along the level nose gives 24.85 m of travel in two seconds. Vertical motion follows free fall with quadratic drag.
- [Freestyle](freestyle.json) asks for 720°/s at zero throttle for 250 ticks. Half a second gives one complete roll. Check the up vector after the controller settles.
- [Scrape](scrape.json) dives at 35 m/s but approaches a vertical wall at only 1 m/s. Only the normal component should count towards a crash.
- [Rising crest](crest.json) starts 21.04 mm above mean level. At X = 3.6 m the wave and projected rotor support reach 20.94 mm after 2 ms and 21.22 mm after 4 ms. Gravity drops the centre by 0.02 and 0.08 mm. Contact therefore occurs on tick two at about 0.112 + 0.039 = 0.151 m/s along the surface normal.
- [Camera clearance](camera-clearance.json) checks the top corner at 47 + 19 × (sin 25° + cos 25°) ≈ 72.25 mm. At 2 m/s upward the remaining 5.75 mm gap closes on the second 2 ms tick.
- [Crash](crash.json) hits the same wall head on at 10 m/s. A full throttle command after impact must still yield a half-second free fall of 1.2145 m with quadratic drag.
- [Ground effect](ground-effect.json) starts on a raised deck at hover power. After spin-up, roughly 1 m/s² of extra acceleration for 0.44 s should lift the quad about 10 cm above its resting position. The 74 g camera shifts the centre of mass 4.37 mm forward. The front pair supplies `(75 + 4.37) / 150` of the lift, giving 11,063 RPM in front and 10,436 RPM at the rear.
- [Propwash](propwash.json) descends into the wake at 8 m/s. Estimated average lift is 90% of weight at hover power. With an initial spin-up loss of 0.22 m/s, solving `dv/dt = 0.1g − 0.02295v²` for downward speed gives about 7.96 m/s at 0.5 s. Undisturbed lift would give about 7.51 m/s.

Quad segments can also assert `body_rates_dps`, `rpm`, `crashed` and `peak_impact_mps`. The peak is the highest normal approach speed within the segment. Motor order is front-left, front-right, rear-left, rear-right. The trace also reports `height_agl_m` and last-tick `impact_mps`. Use `first_contact_tick` only with the ideal centre-point model.

The two `quad.airflow` values describe rotor wake exposure weighted by propeller load and braking power from thrust opposing motion. Both range from zero to one. The second reaches one at a thrust of one aircraft weight opposing 30 m/s.

The optional `water` block gives the quad a uniform patch of moving water. Specify `level_m`, `depth_m` and `amplitude` from zero to one. Supply `current_mps` in X and Y or `reflected` from zero to one to change the current or reflected wave strength. Assert `water_impact_mps` on the contact tick to distinguish a water entry from a solid impact.
