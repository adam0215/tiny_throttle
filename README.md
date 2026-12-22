# Tiny Throttle

A freestyle FPV drone simulator for Apple Silicon Macs, written in Rust.

Fly a five-inch quad through the gates, towers and open decks of Blueprint. Practice a power loop, save a launch point and retry a line without worrying about battery life.

![First-person flight through the illuminated gates of Blueprint](media/blueprint.png)

## Drone and flight controller

- **6S freestyle quad** — Four 1,850 KV motors spin up independently. The 74 g action camera shifts the centre of mass forward and changes rotational inertia.
- **Betaflight-style Actual Rates** — Tune centre sensitivity, maximum rotation speed and expo for roll, pitch and yaw.
- **500 Hz PID loop with feedforward** — Feedforward responds to stick changes while gyro feedback corrects errors in angular velocity.
- **Air Mode** — The motor mixer preserves roll, pitch and yaw control even at zero throttle.

## Flight physics

- **Prop wash** — Descending into the quad’s own wake disrupts lift unevenly across the four rotors. Flying sideways reduces the effect.
- **Ground effect** — An upright quad gains lift within two propeller diameters of the surface below it.
- **Directional drag** — Air resistance varies with speed and the quad’s orientation, so a dive feels different from a sideways slide.
- **Impact velocity** — You can skim a wall during a fast dive. Only the speed into the wall counts towards a crash.

## Graphics

- **Adaptive probe volumes** — The final lighting bake refines a coarse grid with probes spaced 50 cm apart near structures.
- **Parallax-corrected reflection probes** — A spatial index selects which of six local cubemaps to sample. The renderer skips blending when a single probe fully covers a pixel.
- **Directional lightmaps and bent normals** — Static surfaces store bounced light and the directions from which ambient light can reach them.
- **Dynamic rotor shadows** — Slow blades cast individual shadows. At high RPM, the renderer estimates how much sunlight the spinning blades block.

## Run

Install the Xcode Command Line Tools, [rustup](https://rustup.rs/) and [Homebrew](https://brew.sh/). The first launch builds the game from source.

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
- **[Flight lab](scenarios/README.md)** — Run `cargo lab check` to replay flight and collision scenarios without opening a window. The lab and game share a 500 Hz simulation.
- **[Development checks](AGENTS.md)** — Run `scripts/check` with Python 3.11 or newer. To enable the local Git hooks, run `git config --local core.hooksPath .githooks`.

The renderer includes the [Tony McMapface](https://github.com/h3r2tic/tony-mc-mapface) colour lookup table by Tomasz Stachowiak, distributed under the [MIT licence](src/world/color/LICENSE-MIT).
