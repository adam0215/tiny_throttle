![Tiny Throttle – freestyle quad at Varvet](media/cover.png)

# Tiny Throttle

A freestyle FPV drone simulator for Apple Silicon Macs, written in Rust.

![The assembly hall, orchard and coast in Tiny Throttle](media/worlds.jpg)

## Worlds and drones

- **Varvet** is a shipyard with open assembly halls, cargo containers and a gantry crane spanning the dry dock.
- **Äppelbacken** follows a stream through farmland, past an orchard and under a mill bridge.
- **Skäret** is a coastal village with stilted boathouses, narrow channels and a lighthouse.
- **Köket** is a furnished kitchen with tight gaps between stools, pendant lights and a stone island.
- **[Blueprint](media/blueprint.png)** is a practice course with illuminated gates, open decks and a tower.

* **Freestyle 5″** pairs a 6S pack with four 1,850 KV motors and a 74 g action camera that shifts the centre of mass forward.
* **Tiny Whoop 65** is a 24.51 g indoor quad with 30,000 KV motors and ducted 31 mm propellers.
* **Scout 65** shares the Whoop’s 65 mm wheelbase, with 16,000 KV motors and a 3° camera tilt for slower indoor flight.

## Flight physics

- **Betaflight-style Actual Rates** — Centre sensitivity, expo and maximum rotation speed define the response curve for each axis.
- **500 Hz PID loop** — Feedforward responds to changes in stick input while gyro feedback corrects angular velocity errors.
- **Voltage sag** — Battery voltage dips under heavy motor load and recovers as the load eases.
- **Air Mode** — The motor mixer preserves roll, pitch and yaw control at zero throttle.
- **Prop wash** — The quad can re-enter its own wake on recovery from a dive. Rotor load, descent speed and crossflow determine how strongly the wake disturbs lift.
- **Rotor interaction** — In forward or sideways flight, a loaded rotor can disturb another disk downstream. The delay depends on airspeed and disk spacing.
- **Surface effects** — Each rotor samples its own clearance. Lift can change near the ground, a wall or a ceiling.
- **Wind and shelter** — Gusts travel across the map, slowing through foliage and behind buildings and terrain.
- **Directional drag** — Air resistance varies with speed and the quad’s orientation, so a dive feels different from a sideways slide.
- **Impact velocity** — Only the component of velocity perpendicular to the surface counts towards a crash.
- **Moving water** — The renderer, collision sweeps and spatial audio share the same wave spectrum and shoreline. In Skäret, waves reflect from the piers, rock the moored boats and leave foam. Try the [water and smoke experiments](src/world/water/README.md).
- **Downwash** — Rotor wash lifts dust and leaves, bends grass and sends ripples across water.

## Sound

- **Rotor load** — Each motor drives a stereo voice. RPM sets the blade passage frequency and load changes its overtones.
- **Airflow** — Hard braking and strong prop wash produce distinct pressure sounds.
- **Room acoustics** — Nearby surfaces return early reflections. Enclosed spaces add a fading stereo tail, and obstacles damp sounds from the other side.

## Graphics

- **Chase camera** — The camera trails turns, keeps the horizon level through rolls and pulls in near walls.
- **Reflections** — Water, puddles and glass reflect the surroundings and the aircraft.
- **Time of day** — Lighting changes in 15-minute steps, with lamps fading in at sunset and moonlight casting shadows at night.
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

For a standalone Mac app, run `scripts/bundle` and open **target/Tiny Throttle.app**.
The shortcut in `target/release` points to the same build. The script draws
[Scout's Finder icon](crates/workers/examples/icon.rs) for standard and Retina displays, signs
the app locally and includes a private copy of SDL3. It checks
the embedded resources against both the compiler's input list and the SHA-256
hashes of the source files. It also checks the three embedded Inter faces
and their license against the pinned Rune revision. A failed check leaves
the previous app in place.
Use `scripts/bundle --verify` to check the app again in this checkout.

`cargo fly --help` lists the flight and inspection commands.
`cargo fly --check-assets` checks the resources without opening a window or
accessing your pilot profile.

For a quick look at a scene, try
`TT_PREVIEW=1 TT_WORLD=skaret cargo fly --gallery harbour`.
Gallery and stability previews use 960 × 540. Flight and workshop stills
use 1280 × 720 in preview mode. Videos, camera tracks and timing laps keep
their normal dimensions. Set `TT_GALLERY_DIR` to choose a gallery folder.

### Check playback

On Apple Silicon, `scripts/test-listen` checks the release build against ten
recorded WAV checksums. It renders all five flight paths, the stream in
Äppelbacken, a Whoop climb, surface contacts, airflow and a doorway crossing
in a temporary folder. Pass a different game executable to check that build.

`cargo fly --audio-test` runs the mixer for ten seconds and sends silence to
the default output. It reports the device period, queue depth, shortfalls and
driver overloads. To check recovery under load, the first command below delays
the producer by 15 ms twice a second. The second plays the actual flight audio
and compares the stereo device buffer with the mix frame by frame.

```sh
TT_AUDIO_STALL_MS=15 cargo fly --audio-test 20
TT_AUDIO_CHECK=1 TT_AUDIO_FPV=1 TT_WORLD=varvet cargo fly --window-test
```

`TT_AUDIO_FPV=1` keeps the pilot view, sets motor volume to 33% and starts
at 06:15. Add `TT_WINDOW_FULLSCREEN=1` to exercise fullscreen. Window tests
use temporary settings and leave your pilot profile untouched.

### Record and review

Press left on the home page and select **Debug recording**. To add a voice
note during a recording, press **M** or select **Microphone**. Press **M**
again to mute. The microphone starts muted.

To inspect an existing recording, run `scripts/review-recording` or pass a
specific session folder. By default it selects the most recent session from
Tiny Throttle and Tiny Throttle Blood under `~/Library/Application Support`.
Use `--at 30` for the pose at 30 seconds, add `--render` for the recorded view
or use `--notes` to locate audible intervals locally with FFmpeg. New flight
samples preserve all four propeller angles. The reader also accepts older
40-channel flight samples without angles.

```sh
scripts/review-recording --at 7.5 --render
scripts/review-recording --notes
TT_RECORD=1 TT_PICKER=1 TT_WORLD=koket cargo fly --window-test
```

The last command records the workshop, menu and flight in
`target/recordings-test/`. Pass the resulting session folder to the review
script to inspect this test separately from your saved flights.

## Controls

The wired Xbox driver takes priority. Other gamepads use SDL's mapping
with the button positions shown below. After a disconnect, a controller
change or loss of window focus, release the throttle before flying again.

| Action | Xbox | Keyboard |
| --- | --- | --- |
| Navigate, select, back | Stick or D-pad, A, B | Arrows, Enter, Backspace |
| Throttle | Left stick up | W / S, Shift to cut |
| Yaw | Left stick left / right | A / D |
| Pitch and roll | Right stick | I / K and J / L |
| Switch FPV and chase views | Y | Y |
| Camera tilt, chase distance | D-pad up / down, left / right | Arrow keys |
| Respawn | X | X |
| Rewind (up to 8 s) | Hold LB | Hold R |
| Save launch point | Hold A for one second | Hold Space for one second |
| Toggle HUD | View | V |
| Pause | Menu | Esc |
| Fullscreen | Display & sound | F |

Preferences and playtime live in `~/Library/Application Support/Tiny Throttle/pilot.sqlite`.
On first launch, if this file is missing, the game can read an existing Tiny Throttle
Blood pilot. Each window adds only its own elapsed time when saving settings or
quitting. Closing an unchanged window preserves edits made in another window.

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
| Run the headless checks on either host | `scripts/check --portable` |
| Include Metal resize, five gallery frames and the view comparisons | `scripts/check --metal` |

Use `cargo fly --check-views all` for the image comparisons alone.
To repeat a single pose, run
`TT_MAP_REPEATS=120 cargo fly --check-views maps koket island`.
`TT_CHECK_IMAGES=0` skips diagnostic PNGs while retaining every comparison.
`TT_CACHE=0` bypasses on-disk lighting and material caches. To prepare them
before a flight, run `TT_WORLD=skaret cargo fly --bake final` with caching
enabled. The second pass reads the published fields and material atlas
back from disk. `scripts/test-bake` exercises both passes in a temporary
home directory using the release binary.

Linux checks include the simulation, CPU world tests, asset tools, allocation and timing tests, and dependency guards. Use the Mac for the native game, Studio, Metal rendering, controller and audio checks. Run `scripts/check` on the Mac for full native coverage and measure frame times there with [the release benchmark](AGENTS.md#graphics-checks).

## Explore the project

- **[Frottle Studio](crates/studio/README.md)** — Run `cargo studio` to inspect the quad, place objects and edit materials, lighting and reflection probes.
- **[Building environments](environments.md)** — Read the design principles or [build a model](art/README.md). Run `scripts/check-models` to reproduce the compiled scenery.
- **[Flight lab](scenarios/README.md)** — Run `cargo lab check` to replay flight and collision scenarios without opening a window. The lab and game share a 500 Hz simulation.
- **[M1 frame times](src/world/m1.md)** — Run `scripts/check-environments baseline --laps 3` to measure each world and save camera tracks for comparisons.
- **[Development checks](AGENTS.md)** — Run `scripts/check` with Python 3.11 or newer. To enable the local Git hooks, run `git config --local core.hooksPath .githooks`.

The renderer includes [CC0 surface scans](src/world/scans/README.md) and the [Tony McMapface](https://github.com/h3r2tic/tony-mc-mapface) colour lookup table by Tomasz Stachowiak, distributed under the [MIT licence](src/world/color/LICENSE-MIT).
