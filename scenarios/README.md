# Reproduce a flight

```sh
scripts/lab check
scripts/lab check scenarios/gap.json
scripts/lab trace scenarios/gap.json > /tmp/gap.jsonl
```

The runner uses the production fixed step and geometry queries. `check`, `trace` and `budget` write JSON Lines to stdout. `check` emits one result per successful scenario in argument order. `trace` emits the state after each tick and a final check result. The order of `first_contact_ticks` follows `boxes`.

The first failure stops the command with exit status 1. Earlier results and completed trace samples stay in the stream. Invalid arguments, unreadable files and rejected scenarios all end with one error record, for example `{"ok":false,"error":"gap.json: no assertions: supply an expectation"}`.

Run `scripts/lab budget target/frames.json` on a JSON array of at least 600 positive frame intervals in nanoseconds. Both the exact mean and the nearest-rank 95th percentile must fit 1/70 second. The measurement also reports the 60 FPS public goal. A missed 70 FPS budget prints the measurement with `"ok":false` first, then the error record. Malformed input prints only the error record.

`scripts/lab smoke` exercises the flight and visibility kernels. `scripts/lab parity` compares each tick with the [Apple Silicon reference](../engine/lab/reference.json). Both print a short summary on success.

Copy the closest JSON file here. The suite discovers every top-level JSON file in name order. Use a short recording, a descriptive name and an expected result derived from the behavior you want.

- [Hover](hover.json) and [free fall](free-fall.json) check motion in SI units. World Z points up. The body starts level, facing +X. Velocity defaults to zero.
- [Roll](roll.json) and [yaw](yaw.json) drive local X, Y, Z angular rates in degrees per second, up to 2,000 per axis. Each segment holds its inputs for an integer number of 2 ms ticks. Throttle is linear from 0 to 1. The reference model hovers at 0.25 with gravity 9.80665 m/s². It assumes ideal rates and omits drag, motors and PID dynamics.
- [Gap](gap.json) checks the first tick in which the drone's center touches each closed, axis-aligned box. Omit `first_contact_tick` to require a clear path. Contact is a measurement and does not change the trajectory.
- [View](view.json) checks IDs in scene order inside a camera-centered cube. Its half-width is `radius_m`. This is a conservative spatial query before projection.

Each `expect` applies at the end of its segment. Compare any combination of `position_m`, `velocity_mps`, `forward`, `up` and `view`. Absolute tolerance applies per numeric component and defaults to zero. Expected RPM and impact speeds must be nonnegative even with a wide tolerance. Airflow, motor load and rotor loss are fractions from 0 to 1. Add segments for intermediate checks. Unknown fields, duplicate IDs, invalid controls and missing assertions fail the run.

## Flight simulation

```sh
scripts/lab check scenarios/freestyle.json scenarios/scrape.json
scripts/lab trace scenarios/freestyle.json > /tmp/roll.jsonl
```

Add `"quad": {}` at the scenario root for the five-inch quad, `"quad": {"drone": "whoop"}` for Tiny Whoop 65 or `"quad": {"drone": "scout"}` for Scout 65. The lab and game use the same [aircraft catalogue](../engine/flight/drone.blood), controller gains and collision envelopes. Traces record the stable aircraft ID. An unknown ID fails the run.

Set `rates_dps`, `center_dps` or `expo` inside `quad` to override the defaults. Each triple is in roll, pitch, yaw order. Segment `axes` are normalized sticks from −1 to +1. Positive means right roll, nose down and left yaw. Omitted axes are centred. Throttle is the positive half of the calibrated stick. The optional scalars `throttle_mid` and `throttle_expo` default to 0.30 and 0.25 on the five-inch quad, 0.44 and 0.80 on the Whoop and 0.45 and 0.77 on the Scout. Mid is the level hover point once the motors spin up. These inputs are already calibrated, before the flight controller applies rates and throttle expo.

### Tiny Whoop 65

The [Air65 Champion](https://betafpv.com/products/air65-brushless-whoop-quadcopter) weighs 17.4 g. The [260 mAh LAVA cell](https://betafpv.com/products/lava-1s-260mah-80c-battery-5pcs) adds 7.11 g beneath the frame. The simulated mass distribution uses four 1.48 g motors with short leads, [0.74 g of propellers](https://betafpv.com/products/gemfan-1219s-3-blade-propellers-1-0mm-shaft), a 2.67 g frame and a [1.45 g C03 camera](https://betafpv.com/products/c03-fpv-micro-camera). The remaining mass sits around the central board. The 54 × 11 × 6.5 mm cell lies along X. A parallel-axis estimate puts the centre 5.21 mm below the rotor plane and 0.177 mm forward. See the [build](../engine/flight/drone.blood) for the resulting tensor and contact dimensions.

The [0702 II motor sheet](https://betafpv.com/products/0702-ii-brushless-motors) gives 37.2 g of static thrust per 30,000 KV motor with GF1219S three-blade props. The [bench table](https://fpv-db.com/motors/betafpv-0702-ii/) gives 5.15 A at 4 V. Four motors lifting 24.51 g give a bench thrust-to-weight ratio of 6.07. The simulation budgets for all four motors on one cell, giving about 5.4 after voltage sag. BETAFPV advertises a ratio of 6.4 for the complete aircraft.

The sheet omits loaded RPM. Assuming 80,000 RPM at 4 V gives a thrust coefficient of 5.70 × 10⁻¹¹ N/RPM² and effective series resistance of (4 − 80,000/30,000) / 5.15 = 0.259 Ω. The [drive](../engine/flight/drive.blood) interpolates shaft torque at 18.75, 28.6 and 37.2 g and checks current independently at 24 and 32.4 g. Below the fitted span, torque scales linearly with lift. Low-load current, transient response, drag, cell resistance and gains are estimates.

- [Spool and trim](whoop.json) uses the assumed 6 A phase limit, shaft inertia 1.8 × 10⁻⁸ kg·m² and 30,000 KV to predict a 2,026 RPM first step at the front. Weight balance gives 80,000 × √(24.51 / (4 × 37.2)) ≈ 32,468 RPM before the small front/rear trim.
- [Indoor sticks](whoop-indoor.json) starts at hover thrust. Allow 20 ms of effective lost lift during spool-up, giving roughly −0.20 m/s. At 54% and 34% stick the requested static lifts are 1.076 and 0.945 times the weight. Over 0.30 s each, the expected changes in vertical speed are +0.22 and −0.16 m/s. The tolerance covers spool and inflow transients. At 15% roll input the centre term is 45 × 0.15 and the bent term adds 2.79°/s.
- [Duct clearance](whoop-gap.json) passes through an 81 mm slot and crashes at an 80 mm one. The half-width is 65 / (2√2) + 17.25 = 40.231 mm. A face at 180 mm and 0.1 mm skin stop the centre at 139.669 mm. Integrating forward drag with `dv/dt = −0.5v − 0.03873v²` from 5 m/s predicts 4.82 m/s at impact.
- [Wall and corner](whoop-wall.json) brushes one wall at 1 m/s while moving along it at 5 m/s. Drag and sliding friction leave about 5 − (0.5 × 5 + 0.03873 × 5²) × 0.002 − 0.24 = 4.753 m/s along the wall. One tick later the perpendicular wall takes the full 4.747 m/s and cuts the motors.
- [Indoor roll](whoop-roll.json) commands 870°/s for 414 ms, just over one turn. At hover power the ideal rotating thrust averages to zero over the turn, giving a drop of ½gT² ≈ 0.84 m and a lateral displacement of gT²/(2π) ≈ 0.267 m. Allow for spin-up and control delay. The quad must recover over a 45 cm chair seat under a 3.05 m ceiling.

Crash thresholds are training choices. Only the velocity into the solid face counts, so the ducts can skim walls at speed. For a level, unpowered drop, quadratic drag gives `v² = g(1 − exp(−2kh))/k` with `k = 0.5 × 1.225 × 0.00225 / 0.02451`. The five-inch threshold of 6 m/s would take a 2.06 m drop on the Whoop. Its own 3.8 m/s threshold corresponds to 77 cm. A fall from a chair seat (45 cm, 2.93 m/s) allows recovery. A fall from a kitchen counter (90 cm, 4.10 m/s) cuts power. Water still cuts power on contact.

### Scout 65

An original low-KV variant shares the Whoop frame, props, battery, drag and crash threshold. The motor winding is a design estimate. At 4 V and 48,500 loaded RPM, each prop supplies 37.2 × (48,500 / 80,000)² = 13.67 g of lift. Four motors give 2.23 times flight weight. The low-load prop fit gives 0.915 mN·m of torque. At 16,000 KV that takes 1.53 A, giving an effective resistance of (4 − 48,500/16,000) / 1.53 ≈ 0.63 Ω.

- [Fine control](scout.json) keeps the shared prop's hover speed. At 50% stick the estimated 1.028 times weight adds 0.055 m/s in 0.2 s after about 24 ms of effective spool loss. At quarter roll input the Actual Rates target is 30/4 + (850 − 30) × (0.09 + 0.91/256)/16 ≈ 12.30°/s. Inputs here are downstream of controller calibration.
- [Coast](scout-coast.json) uses the same forward drag as the Whoop. Integrating `dv/dt = −0.5v − 0.03873v²` from 3 m/s gives 2.26 m of travel and 1.67 m/s remaining after one second. There is no speed clamp.
- [Indoor roll](scout-roll.json) gets a 200 ms burst before the roll. At 2.23 times weight the ideal climb speed change is 2.41 m/s. Allow for spin-up and drag. Entering a 424 ms roll at 2 m/s almost offsets the free-fall drop of 0.88 m. The expected lateral movement is 0.28 m. Recover above a 90 cm counter under a 3.05 m ceiling.

### Five-inch freestyle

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
- [Wind chop](wind-chop.json) enables the short open-sea waves with `"chop": true`. At the origin the refraction offsets vanish. After 2 ms the sum of −A sin(√(9.81 k) × (0.002 + delay)) gives −6.503 mm of swell and −10.117 mm of chop. Gravity lowers the quad by 0.0196 mm. Both its height and a one-metre vertical sweep should therefore find the surface 516.60 mm below it.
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

The optional `water` block gives the quad a uniform patch of moving water. Specify `level_m`, `depth_m` and `amplitude` from zero to one. Supply `current_mps` in X and Y or `reflected` from zero to one to change the current or reflected wave strength. The optional `response` gives two pairs of cosine and sine coefficients within the central metre, encoded at 0.125 mm per count about 128. In [returning swell](returning-swell.json), two 5 mm cosines lift the surface by 10 mm at the origin. A level quad 1 mm clear of this crest enters in the first 2 ms tick at about 1.02 m/s. Without the return it would still be 9 mm clear. In [floating deck](floating-deck.json) the same 10 mm return raises the half-metre deck. The quad meets the deck at 1.02 m/s while its skids are still above the static deck. The `floating` fixture uses a horizontal waterplane aligned with the world axes and no phase lag.

In [rising wake](rising-wake.json), a local `wake` has 12 mm of height and rises at 0.25 m/s over a still sea. A descending quad with 0.8 mm clearance travels about 0.54 mm in 2 ms while the crest rises another 0.50 mm. The closing speed at entry is 0.25 + 9.81 × 0.002 + 0.25 ≈ 0.5196 m/s. The patch represents one 60 Hz update centred on the start of the replay.

In [skimming](skimming.json) the skids already touch a still, level surface at the beginning of a tick. The full 2 ms of tangential water drag give an impulse of 0.694 × (3 − 3 / (1 + 1.8 × 3 × 0.002)) ≈ 0.022245 N·s along X. Allow 0.00006 N·s for the preceding aerodynamic step. `water_drag_ns` accumulates this impulse from launch and excludes normal impact.

In [submergence](submergence.json), the first slam cuts power. The flooded model displaces 63% of its mass and has an estimated broadside drag area of 0.24 × 4 × 0.1385 × 0.1475 m². Balancing the remaining weight against ½ ρ A v² gives √(0.37 × 0.694 × 9.81 / (500 × 0.24 × 4 × 0.1385 × 0.1475)) ≈ 0.50684 m/s. The added mass changes the time to terminal speed. The 5 mm/s tolerance allows for aerodynamic drag and the split 2 ms integration.

In [rising deck](rising-deck.json) two 10 mm sine terms start at zero. The initial rise is 0.01 × (√(9.81 × 1.31) + √(9.81 × 2.93)) ≈ 0.08946 m/s. In 2 ms the deck covers 0.179 mm. Gravity alone cannot close the 0.15 mm gap. The relative approach is 0.08946 + 0.01961 ≈ 0.109 m/s and the skids leave the tick moving with the deck. Assert `water_impact_mps` on the contact tick to distinguish a water entry from a solid impact.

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

The inflow and pack coefficients are simulation estimates. Use `blood --frozen test engine/flight` for the controlled rotor, slope, shelter, electrical and repeated-flight comparisons.
