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
- [Pile seam](rail-seam.json) dives vertically along a pair of cylinders. The pile radius plus the horizontal rotor reach is exactly 250 mm. A tangential path cannot enter either end cap. The only change in 40 m/s descent speed is `(g − 0.022947 × 40²) × 0.002 = −0.0538 m/s`.
- [Diagonal rail](rail-slide.json) skims a round rail at 45°. The 1 mm vertical gap closes in the first tick. Drag and gravity give 1.01957 m/s normal speed. Subtracting `0.24 × 1.01957 / √2` from each horizontal component after drag leaves 19.803 and 19.799 m/s. Integrating planar drag and sliding friction of `0.24g` over the next 100 ms gives about 2.70 m of travel.
- [Pile to water](pile-water.json) reaches the pile after 0.5 ms, then the stream after another 1.06 ms. The side contact removes `0.24 × 0.9994 m/s` from 4.0189 m/s downward, leaving 3.779 m/s at entry. Quadratic drag from a 0.6 m/s current adds about 0.28 mm/s along Y in the last 0.44 ms.
- [Ridge](ridge.json) casts a 25 m sight line across a 1 m high bank. After a 19.6 μm drop the probe's lower edge is at 0.92498 m. The 1:1 grade first reaches this height 11.92498 m along the ray, or 47.6999% of its length.
- [Crest pass](crest-pass.json) crosses a 1 m peak at 20 m/s. The landing gear starts at 1.035 m and falls only 0.18 mm in 6 ms. Both faces therefore stay below the entire quad. Planar drag reduces forward speed by about 0.072 m/s.
- [Rising crest](crest.json) starts 80.06 mm above mean level. At X = 5.85 m, summing the five incident waves and projecting the motor rectangle and propeller discs onto their normal puts the support at 79.919 mm after 2 ms and 80.047 mm after 4 ms. Gravity drops the centre by 0.020 and 0.078 mm. The first crest height of 28.330 mm gives 51.711 mm of vertical clearance. Contact occurs on tick two at about 0.120 + 0.039 = 0.159 m/s along the normal.
- [Camera clearance](camera-clearance.json) checks the top corner at 47 + 19 × (sin 25° + cos 25°) ≈ 72.25 mm. At 2 m/s upward the remaining 5.75 mm gap closes on the second 2 ms tick.
- [Crash](crash.json) hits the same wall head on at 10 m/s. A full throttle command after impact must still yield a half-second free fall of 1.2145 m with quadratic drag.
- [Ground effect](ground-effect.json) starts on a raised deck at hover power. After spin-up, roughly 1 m/s² of extra acceleration for 0.44 s should lift the quad about 10 cm above its resting position. The 74 g camera shifts the centre of mass 4.37 mm forward. The front pair supplies `(75 + 4.37) / 150` of the lift, giving 11,063 RPM in front and 10,436 RPM at the rear.
- [Sloping bank](slope-cushion.json) starts level 150 mm above a 1:2 grade. Front and rear hubs are 112.5 and 187.5 mm above their local terrain, or 100.6 and 167.7 mm along its normal. The existing quadratic cushion gives gains of 6.52% and 2.06%. At the first step's current limit the resulting −0.000360 N·m over 2 ms and 0.002975 kg·m² gives −0.01387°/s of pitch. Each rotor now samples the surface below it, allowing [partial ground effect](https://doi.org/10.1155/2017/1823056) over banks and narrow decks.
- [Propwash](propwash.json) descends into the wake at 8 m/s. Estimated average lift is 90% of weight at hover power. With an initial spin-up loss of 0.22 m/s, solving `dv/dt = 0.1g − 0.02295v²` for downward speed gives about 7.96 m/s at 0.5 s. Undisturbed lift would give about 7.51 m/s.
- [Dive recovery](dive-recovery.json) drops from 100 m for four seconds. With quadratic drag coefficient per mass `k = 0.022947/m`, terminal speed is `V = √(g/k)`. The fall covers `ln(cosh(4g/V))/k = 53.45 m` and reaches `V tanh(4g/V) = 19.76 m/s`. At hover power the speed after another 350 ms is about 17.23 m/s including 24 ms of spool loss. The induced-speed scale `√(T / (2ρA))` across four discs is 7.40 m/s in hover and 20.34 m/s fully loaded. The first state outruns the wake, the second crosses it. A vertical integration with 16 ms spool time and a 10% mean wake loss reaches roughly 37.3 m after 300 ms of full power and 6.3 m/s upwards after 400 ms. The speed tolerance allows for motor mixing during attitude corrections.

Quad segments can also assert `body_rates_dps`, `rpm`, `crashed` and `peak_impact_mps`. The peak is the highest normal approach speed within the segment. Motor order is front-left, front-right, rear-left, rear-right. The trace also reports `height_agl_m` and last-tick `impact_mps`. Use `first_contact_tick` only with the ideal centre-point model.

Assert `airflow` against the two `quad.airflow` values for rotor wake exposure weighted by propeller load and braking power from thrust opposing motion. Both range from zero to one. The second reaches one at a thrust of one aircraft weight opposing 30 m/s. Following the [rotor-flow velocity scale](https://ntrs.nasa.gov/citations/20060024029), the game fades recirculation from 1.5 to 2 induced speeds. This smooth transition is a modelling choice. Motor thrust still uses the static bench curve.

Use `terrain` to supply a square row-major grid of `heights_m`, centred on the world origin, with `width` samples along each side and spacing `pitch_m`. Use `fixtures` to supply solid oriented shapes. Each entry takes `shape` (`box` or `cylinder`), `center_m`, full `size_m` and an optional unit quaternion `rotation_xyzw`. Cylinders run along local Z. Both features require a quad setup and use the game's contact solver. Visibility assertions still track the IDs in `boxes`.

Assert `height_agl_m` from the aircraft centre or `clearance` for the camera and sound queries. The latter takes a world-space `offset_m` from that centre, an optional `radius_m` and the expected `free_fraction` of the line before contact. Both queries sample waves at the end of the segment.

The optional `water` block gives the quad a uniform patch of moving water. Specify `level_m`, `depth_m` and `amplitude` from zero to one. Supply `current_mps` in X and Y or `reflected` from zero to one to change the current or reflected wave strength. Assert `water_impact_mps` on the contact tick to distinguish a water entry from a solid impact.

## Wind, rotor inflow and power

With `quad`, set a top-level `wind_mps` vector in world axes, up to 40 m/s in magnitude. Zero is calm. The mean is specified at 10 m above ground. Trace and assert `wind_mps` for the actual local flow and `airspeed_mps` for speed relative to it. `velocity_mps` stays in the ground frame. The gust pattern travels with the mean wind on the same clock as the waves.

- [Open wind](crosswind.json) starts at 10 m in 8 m/s flow. At rest the +X drag force is 0.5 × 1.225 × 0.018 × 8² + 0.32 × 0.62 × 8 = 2.2928 N, giving 0.00661 m/s after 2 ms.
- [Shelter](shelter.json) puts the same aircraft 1 m downwind of a wide wall. Each upstream ray reaches the wall at 1/16 of its length. Smoothstep at that fraction transfers 1.03906 m/s including 12% residual wind.
- [Canopy](canopy.json) uses porous ellipsoids with `center_m`, full `size_m`, optional `rotation_xyzw` and `drag_per_m`. Only the central ray crosses the crown. Its 4 m chord, 0.25/m drag and 75% wake retention give optical depth 0.75. The transmitted central fraction is 1/(1 + 0.75 + 0.75²/2). Combining the half-weighted ray with two clear sides and residual flow gives 6.213 m/s. Crowns do not block the flight path.
- [Ceiling](ceiling.json) puts all hubs two radii from the soffit. The model adds 0.231 × 0.5² of the 0.21618 N first-tick thrust. At [the wall](wall-flow.json) only the left pair sees the surface. Its 1.5-radius clearance gives (5/6)² exposure and lateral pull toward +Y before contact.
- [Punch and recovery](sag.json) exercises `voltage_v`, `current_a` and `motor_load` in front-left, front-right, rear-left, rear-right order. Charge is unlimited. At rest the six cells supply 23.7 V. Around 91 A, the estimated 17 mΩ pack resistance costs 1.55 V after settling. The speed controller compensates until voltage limits RPM.

- [Rotor wake](rotor-wake.json) measures `rotor_loss` per disk. At 30 m/s, 150 mm of separation takes 5 ms, or 2.5 ticks. The first loaded front disks emit on tick two. No wake should arrive before tick four. The first 0.0572 N donor contributes about 0.036 × 0.0572/(1.5 + 0.0572) × 0.5 ≈ 0.00066 to the rear disk, with small corrections for falling airspeed, vertical transport and seeded eddies.
- [Spool](spool.json) starts at rest. The assumed 60 A phase limit, torque constant 60/(2π × 1850) N·m/A and 3 × 10⁻⁶ kg·m² rotor inertia yield 1971.66 RPM after 2 ms. Payload trim scales rear speed by √((75 − 4.372)/(75 + 4.372)), giving 1859.89 RPM. Phase current differs from battery current.

### Motor calibration

Use the [XING2 2207 1855 KV, GF51466, 24 V bench sheet](https://www.rotorama.com/assets/docs/a7096414bfd47dcb0cecd5ae9a9d2967/46280-1/iflight-xing2-2207-1855kv-manual-en.pdf#page=8) as a nearby reference for the 1850 KV five-inch build. The fit uses measured thrust and bus current. Test stand throttle percentages do not correspond to stick positions.

1. Infer speed from static thrust using the simulator's squared-RPM coefficient. At 1685 g and 35.08 A, assuming full duty, (24 − RPM/1850)/35.08 gives 0.16776 Ω of effective drive resistance.
2. Solve (RPM/1850 + RI)I = 24 × measured bus current for positive motor current I. Convert to torque using the SI torque constant. Interpolate torque per newton at 864, 1339 and 1685 g and check the other three rows independently.
3. At runtime the ESC requests acceleration against propeller torque. The common pack voltage, back EMF and current limit bound delivered torque. Active braking dissipates power. The pack retains charge between punches.

The full-duty bench fit precedes the simulated ESC's modulation reserve. The transient limits, inertia and static curve below 864 g are estimates. This test does not validate flight transients.

The inflow and pack coefficients are simulation estimates. Use `cargo test -p frottle-flight` for the controlled rotor, slope, shelter, electrical and repeated-flight comparisons.
