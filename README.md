![Tiny Throttle – freestyle quad at Varvet](media/cover.png)

# Tiny Throttle

A freestyle FPV drone simulator for Apple Silicon Macs, written in Rust.

Fly a five-inch freestyle quad or one of two 65 mm ducted quads in Acro mode. Pick a launch point, find a gap and save the line you want to practise. Battery life is unlimited.

![The assembly hall, orchard and coast in Tiny Throttle](media/worlds.jpg)

## Worlds

Open **Worlds** in the main menu. Each location has named launch points and a separate slot for a saved position.

| Location | Try this line |
| --- | --- |
| **Varvet** | Launch at **Container run** and hold a metre above the quay through the three open containers. Bank right towards the assembly hall or follow the crane rails to the dry dock. |
| **Äppelbacken** | Launch from **Woodland**. Follow the wheel tracks to the orchard or take the narrower fork through the birches. From **Mill bridge**, dive under the span and follow the stream between the willows. |
| **Skäret** | Follow the timber promenade, drop below the boathouses and emerge over open water. |
| **Köket** | Slip under the oak dining table, weave through the stools and turn over the stone island between the pendant lights. The garden windows are closed. |
| **[Blueprint](media/blueprint.png)** | Use the illuminated gates, open decks and tower to tune rates and repeat manoeuvres. |

## Drone and flight controller

Open **Drones** to visit the workshop. Browse with the D-pad or left stick. Use the right stick or J and L to orbit the bench. Press **A** or **Enter** on a name to move the checkmark. Browsing preserves your flight. Changing aircraft takes you back to the launch point. The game remembers your choice across all worlds. Try Scout 65 first in Köket.

Press **Right** on a drone row and **A** on its sliders icon to tune that aircraft. You can also click the square. Tuning leaves the checkmark and your flight in place. **Throttle & sticks** sets the hover position, throttle expo and Xbox precision. **Actual rates** sets maximum speed, centre sensitivity and expo for each axis. **Camera** remembers the view, lens tilt, FOV and chase arm. **Reset tuning** affects only this aircraft. Dead zone, stick calibration, pitch inversion and vibration are shared under **Settings → Controller**.

- **6S freestyle quad** — Motor current, back EMF and propeller inertia govern how fast the four 1,850 KV motors spin up. The 74 g action camera shifts the centre of mass forward and changes rotational inertia.
- **Tiny Whoop 65** — A 24.51 g indoor build inspired by the [BETAFPV Air65 Champion](https://betafpv.com/products/air65-brushless-whoop-quadcopter). It has a 260 mAh 1S pack, 30,000 KV motors, 31 mm three-blade props and individual duct contacts. See the [flight lab](scenarios/README.md) for the measurements and estimates behind the model.
- **Scout 65** — A simulated 16,000 KV build on the same wheelbase. Its lower thrust, 3° lens tilt and softer centre suit the kitchen. Large stick movements still reach 850°/s for rolls and flips.
- **Voltage sag** — Pack voltage dips during a punch-out and recovers when the motors unload. Charge stays constant.
- **Betaflight-style Actual Rates** — Tune centre sensitivity, maximum rotation speed and expo for roll, pitch and yaw.
- **500 Hz PID loop with feedforward** — Feedforward responds to stick changes while gyro feedback corrects errors in angular velocity.
- **Air Mode** — The motor mixer preserves roll, pitch and yaw control even at zero throttle.

## Flight physics

- **Prop wash** — The quad can re-enter its own wake on recovery from a dive. Rotor load, descent speed and crossflow determine how strongly the wake disturbs lift.
- **Rotor interaction** — In forward or sideways flight, a loaded rotor can disturb another disk downstream. The delay depends on airspeed and disk spacing.
- **Surface effects** — Each rotor samples its own clearance. Lift can change near the ground, a wall or a ceiling.
- **Wind and shelter** — Set wind speed and the direction it blows from in **Time of day** on the main menu. Gusts travel across the map. Buildings and terrain provide shelter. Wind also slows as it passes through foliage. Wind starts off.
- **Directional drag** — Air resistance varies with speed and the quad’s orientation, so a dive feels different from a sideways slide.
- **Impact velocity** — You can skim a wall during a fast dive. Only the speed into the wall counts towards a crash.
- **Moving water** — The renderer, collision sweeps and spatial audio share the same wave spectrum and shoreline. An incoming crest can reach a low propeller even with the sticks centred.
- **Downwash** — Fly low over dry ground to lift dust and loose leaves. Watch the grass bow under the rotors and the ripples spread across open water. The kitchen walls shelter the aircraft from outdoor wind.

## Sound

- **Rotor load** — Each motor drives a stereo voice. RPM sets the blade passage frequency and load changes its overtones.
- **Airflow** — Hard braking and strong prop wash produce separate pressure sounds. **Display & sound → Airflow** controls their volume independently of the physical wind.
- **Room acoustics** — Nearby surfaces return early reflections. Enclosed spaces add a fading stereo tail, and obstacles damp sounds from the other side.

## Graphics

- **Chase camera** — Press **Y** to switch views. The chase camera trails a turn, keeps the horizon level through rolls and pulls in near walls. Switching back to FPV returns immediately to the camera mount.
- **Reflections** — Skim the water in Skäret or the puddles by Varvet’s crane rails. In FPV, approach a kitchen window or the oven glass to see the front of the quad.
- **Time of day** — Open **Time of day** on the main menu. Drag the slider or use the arrow keys or D-pad to set the local time in 15-minute steps. The clock stays at your chosen time across flights and worlds. Lamps fade in around sunset and a nearly full moon casts shadows at night.
- **Film** — A soft highlight shoulder, cool skylight, warm sun and two scales of bloom preserve detail across the transition from shade to open sky. The grade leaves instruments and menus untouched. To compare the same view, run `TT_WORLD=skaret TT_TONE=3 cargo fly --gallery street`. Choose 0 for Khronos Neutral, 1 for AgX, 2 for Tony McMapface or 3 for Film (default).
- **Frame pacing** — If Metal repeatedly follows a short frame with a long wait for a drawable, the window spaces requests before polling the next input. The spacing relaxes as the window recovers. Compare `TT_WORLD=skaret cargo fly --window-test` with `TT_WORLD=skaret TT_PACING=0 cargo fly --window-test`. The offscreen benchmark runs without window pacing.
- **Light shafts** — The hall, barn, woodland and kitchen use a camera-aligned grid. Each ray follows sun visibility into the haze. Opaque surfaces, grass and foliage sample the light up to their own depth.
- **Adaptive probe volumes** — Local grids refine indirect light near structures. Directional lightmaps and bent normals retain the colour of nearby surfaces and the direction of incoming light.
- **Parallax-corrected reflection probes** — Up to twelve local captures combine six editable probes with positions chosen from scene geometry. A spatial index limits the set sampled at each pixel.
- **Coastal water** — Shared planar reflections, depth-dependent absorption, shallow-water refraction and moving caustics carry light between the shore and water.
- **Surface detail** — Compressed scans supply relief, roughness and normal variation. Transparent windows reveal modelled interiors.
- **Dynamic rotor shadows** — Slow blades cast individual shadows. At high RPM, the renderer estimates how much sunlight the spinning blades block.

## Run

For Linux or Codex Cloud, see [headless development](#headless-development-on-linux).

Install the Xcode Command Line Tools, [rustup](https://rustup.rs/) and [Homebrew](https://brew.sh/). Allow a few minutes for the first launch to build the optimised game from source.

```sh
brew install sdl3 pkgconf opus
git clone https://github.com/adam0215/tiny_throttle.git
cd tiny_throttle
cargo fly
```

You can also double-click **Tiny Throttle.command** in Finder.

## Fly

Use a keyboard or a wired Xbox One controller (USB ID `045e:02dd`). Leave the sticks centred when connecting. The left stick gives zero throttle at centre and full throttle at the top. In Acro mode, releasing the right stick stops rotation and holds the current attitude.

| Action | Xbox | Keyboard |
| --- | --- | --- |
| Navigate, select, back | Stick or D-pad, A, B | Arrows, Enter, Backspace |
| Throttle | Left stick up | W / S, Shift to cut |
| Yaw | Left stick left / right | A / D |
| Pitch and roll | Right stick | I / K and J / L |
| Switch FPV and chase views | Y | Y |
| Camera tilt, chase distance | D-pad up / down, left / right | Arrow keys |
| Respawn | X | X |
| Rewind up to eight seconds, release to fly | Hold LB | Hold R |
| Save launch point | Hold A for one second | Hold Space for one second |
| Toggle HUD | View | V |
| Pause | Menu | Esc |
| Fullscreen | Display & sound | F |

If another app has exclusive access to the controller, the home menu names it. Close that app to let the game reconnect automatically.

### First lift in Köket

Select **Scout 65** and let it settle. Move the left stick a little over halfway from centre to the top. As it lifts, dip below halfway to slow the climb, then return to halfway. Try a short push on the right stick. In Acro the quad keeps its tilt when you release the stick. Tilt back briefly to brake, then level out.

| Aircraft | Throttle mid | Throttle expo | Hover on the Xbox stick¹ |
| --- | ---: | ---: | ---: |
| Scout 65 | 45% | 77% | 49% |
| Tiny Whoop 65 | 44% | 80% | 48% |
| Freestyle 5" | 30% | 25% | 35% |

¹ Approximate travel from centre to the top with the default 7% dead zone and a level quad.

**Xbox precision** in **Drones → sliders icon → Throttle & sticks** softens small movements around stick centre and hover. Set it to zero to use the aircraft's curves alone. Full stick travel reaches the configured rates and full power.

## Flight notes

1. Pause and press **D-pad left** or **←** on the main menu to open **Developer**. The **FPS overlay** switch lives here.
2. Select **Debug recording** with **A** or **Enter**. Look directly at the object as you describe it. The recorder tracks the camera, aircraft, controls and focused menu row across pauses, rewinds, workshop visits and world changes.
3. The microphone starts muted on every recording. Toggle **Microphone** or press **M** during a recording. macOS may ask for permission on first use. Check for **Live** before speaking. Motion continues if the microphone is unavailable.
4. Toggle **Debug recording** again and wait for **Saved**. Each session has a private folder under `~/Library/Application Support/Tiny Throttle/Recordings/`. Everything stays on this Mac until you choose to share it.

From the checkout, inspect the latest session or supply its folder as the first argument. Time is in seconds since recording started, including time spent paused.

```sh
scripts/review-recording
scripts/review-recording --at 42.6
scripts/review-recording --at 42.6 --render
```

The first command lists transitions and microphone clips. The second reports the nearest preceding sample and the offset into the corresponding Opus clip. The third renders the recorded view on Metal and reports the scenery under the centre of the lens when available. It uses the current assets. Overlays, moving vegetation and short-lived splashes can differ. The recording contains no screen video. Keep the entire folder together so the timeline, compressed motion and optional audio stay in sync.

For a long session, run `scripts/review-recording --notes` with FFmpeg installed. It skips quiet sections and lists audible intervals with the corresponding world, position, menu and clip offset. Use each `at_s` value with `--at`. This offline scan can pick up room noise. Recording and normal review work without FFmpeg.

The writer compresses up to 256 samples per independent block. Seeking only decompresses the selected block. In two accelerated one-hour tests, 252,000 samples from a repeated flight took 7.34 MB and 8.37 MB including the index. Actual size depends on frame rate, motion and menu changes. The microphone uses mono Opus with a 16 kbit/s target for speech (about 7.2 MB per hour before container overhead). It suppresses silence and writes no audio while muted. The final timeline entry reports dropped motion samples and audio errors. Each microphone take lists any missing audio samples in `voice.jsonl`.

## Headless development on Linux

Use a Linux checkout with Bash, Git, curl, a C compiler and Python 3.11 or newer. From the repository root, run this once per fresh machine or use the first line as the Cloud setup command.

```sh
scripts/setup-cloud
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
cargo lab check
```

Setup installs rustup for the current user if missing, downloads locked dependencies and runs a synthetic frame and a flight scenario. It leaves shell profiles alone. Add the PATH line to new shells if Cargo is missing. The first run needs access to Rust distribution servers, crates.io and GitHub, including the pinned Rune source.

| Task | Command |
| --- | --- |
| Iterate on flight and visibility | `cargo test --locked -p frottle-flight -p frottle-frame` |
| Inspect one flight tick by tick | `cargo lab trace scenarios/gap.json` |
| Run CPU world tests | `cargo test --locked --features world --lib world::` |
| Compare [scenery packs](art/README.md) across platforms | `scripts/check-models --portable` |
| Run the checks for this host | `scripts/check` |

Linux checks include the simulation, CPU world tests, asset tools, allocation and timing tests, and dependency guards. Use the Mac for the native game, Studio, Metal rendering, controller and audio checks. Run `scripts/check` on the Mac for full native coverage and measure frame times there with [the release benchmark](AGENTS.md#graphics-checks).

## Explore the project

- **[Frottle Studio](crates/studio/README.md)** — Run `cargo studio` to inspect the quad, place objects and edit materials, lighting and reflection probes.
- **[Building environments](environments.md)** — Read the design principles or [build a model](art/README.md). Run `scripts/check-models` to reproduce the compiled scenery.
- **[Flight lab](scenarios/README.md)** — Run `cargo lab check` to replay flight and collision scenarios without opening a window. The lab and game share a 500 Hz simulation.
- **[M1 frame times](src/world/m1.md)** — Run `scripts/check-environments baseline --laps 3` to measure each world and save camera tracks for comparisons.
- **[Development checks](AGENTS.md)** — Run `scripts/check` with Python 3.11 or newer. To enable the local Git hooks, run `git config --local core.hooksPath .githooks`.

The renderer includes [CC0 surface scans](src/world/scans/README.md) and the [Tony McMapface](https://github.com/h3r2tic/tony-mc-mapface) colour lookup table by Tomasz Stachowiak, distributed under the [MIT licence](src/world/color/LICENSE-MIT).
