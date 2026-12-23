# Tiny Throttle

A freestyle FPV drone simulator for Apple Silicon Macs, written in Rust.

Fly a five-inch quad in Acro mode. Pick a launch point, find a gap and save the line you want to practise. Battery life is unlimited.

![The assembly hall, orchard and coast in Tiny Throttle](media/worlds.jpg)

## Worlds

Open **Worlds** in the main menu. Each location has three launches and a separate slot for a saved position.

| Location | Try this line |
| --- | --- |
| **Varvet** | Leave the assembly hall through the light shafts, follow the crane rails and dive into the dry dock. |
| **Äppelbacken** | Skim the orchard, thread the barn and carry speed onto the disused circuit. |
| **Skäret** | Follow the timber promenade, drop below the boathouses and emerge over open water. |
| **Solgapet** | Dive through the sandstone arch, skim the spring under the pumping station and return through its open deck. |
| **[Blueprint](media/blueprint.png)** | Use the illuminated gates, open decks and tower to tune rates and repeat manoeuvres. |

## Drone and flight controller

- **6S freestyle quad** — Motor current, back EMF and propeller inertia govern how fast the four 1,850 KV motors spin up. The 74 g action camera shifts the centre of mass forward and changes rotational inertia.
- **Voltage sag** — Motor load draws current from a simulated 6S pack. Voltage dips during a punch-out and recovers when the motors unload. Charge stays constant.
- **Betaflight-style Actual Rates** — Tune centre sensitivity, maximum rotation speed and expo for roll, pitch and yaw.
- **500 Hz PID loop with feedforward** — Feedforward responds to stick changes while gyro feedback corrects errors in angular velocity.
- **Air Mode** — The motor mixer preserves roll, pitch and yaw control even at zero throttle.

## Flight physics

- **Prop wash** — The quad can re-enter its own wake on recovery from a dive. Rotor load, descent speed and crossflow determine how strongly the wake disturbs lift.
- **Rotor interaction** — In forward or sideways flight, a loaded rotor can disturb another disk downstream. The delay depends on airspeed and disk spacing.
- **Surface effects** — Each rotor samples its own clearance. Lift can change near the ground, a wall or a ceiling.
- **Wind and shelter** — Set wind speed and the direction it blows from in **Settings → Time & wind**. Gusts travel across the map. Buildings and terrain provide shelter. Wind also slows as it passes through foliage. Wind starts off.
- **Directional drag** — Air resistance varies with speed and the quad’s orientation, so a dive feels different from a sideways slide.
- **Impact velocity** — You can skim a wall during a fast dive. Only the speed into the wall counts towards a crash.
- **Moving water** — The renderer, collision sweeps and spatial audio share the same wave spectrum and shoreline. An incoming crest can reach a low propeller even with the sticks centred.

## Sound

- **Rotor load** — Each motor drives a stereo voice. RPM sets the blade passage frequency and load changes its overtones.
- **Airflow** — Hard braking and strong prop wash produce separate pressure sounds. **Display & sound → Airflow** controls their volume independently of the physical wind.
- **Room acoustics** — Nearby surfaces return early reflections. Enclosed spaces add a fading stereo tail, and obstacles damp sounds from the other side.

## Graphics

- **Time of day** — Open **Settings → Time & wind**. Drag the slider or use the arrow keys or D-pad to set the local time in 15-minute steps. The clock stays at your chosen time across flights and worlds. Lamps fade in around sunset and a nearly full moon casts shadows at night.
- **Adaptive probe volumes** — Local grids refine indirect light near structures. Directional lightmaps and bent normals retain the colour of nearby surfaces and the direction of incoming light.
- **Parallax-corrected reflection probes** — Up to twelve local captures combine six editable probes with positions chosen from scene geometry. A spatial index limits the set sampled at each pixel.
- **Coastal water** — Shared planar reflections, depth-dependent absorption, shallow-water refraction and moving caustics carry light between the shore and water.
- **Surface detail** — Compressed scans supply relief, roughness and normal variation. Transparent windows reveal modelled interiors.
- **Dynamic rotor shadows** — Slow blades cast individual shadows. At high RPM, the renderer estimates how much sunlight the spinning blades block.

## Run

Install the Xcode Command Line Tools, [rustup](https://rustup.rs/) and [Homebrew](https://brew.sh/). Allow a few minutes for the first launch to build the optimised game from source.

```sh
brew install sdl3 pkgconf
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
| Save launch point | Hold A for one second | Hold Space for one second |
| Toggle HUD | View | V |
| Pause | Menu | Esc |
| Fullscreen | Display & sound | F |

If another app has exclusive access to the controller, the home menu names it. Close that app to let the game reconnect automatically.

## Explore the project

- **[Frottle Studio](crates/studio/README.md)** — Run `cargo studio` to inspect the quad, place objects and edit materials, lighting and reflection probes.
- **[Building environments](environments.md)** — Read the design principles or [build a model](art/README.md). Run `scripts/check-models` to reproduce the compiled scenery.
- **[Flight lab](scenarios/README.md)** — Run `cargo lab check` to replay flight and collision scenarios without opening a window. The lab and game share a 500 Hz simulation.
- **[Development checks](AGENTS.md)** — Run `scripts/check` with Python 3.11 or newer. To enable the local Git hooks, run `git config --local core.hooksPath .githooks`.

The renderer includes [CC0 surface scans](src/world/scans/README.md) and the [Tony McMapface](https://github.com/h3r2tic/tony-mc-mapface) colour lookup table by Tomasz Stachowiak, distributed under the [MIT licence](src/world/color/LICENSE-MIT).
