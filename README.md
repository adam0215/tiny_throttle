# Tiny Throttle

An Acro freestyle simulator for Apple Silicon. Fly Blueprint with **[Tiny Throttle.command](Tiny%20Throttle.command)** or run `cargo fly`. The start screen uses the flight model's geometry. The game freezes on focus loss or controller disconnect.

## Controls

| Action | Xbox One USB | Keyboard |
| --- | --- | --- |
| Navigate, select, back | Either stick or D-pad, A, B | Arrows, Enter, Backspace |
| Throttle | Left stick, upper half | W / S to adjust, Shift to cut |
| Yaw | Left stick horizontal | A / D |
| Pitch and roll | Right stick | I / K and J / L |
| Camera | Y | Y |
| Camera tilt, chase arm length | D-pad up/down, left/right | Arrows |
| Toggle HUD | View | V |
| Respawn | X | X |
| Save launch position and heading | Hold A for one second | Hold Space |
| Pause | Menu | Esc |
| Fullscreen | Settings → Display & sound | F |

The USB worker targets the wired Xbox One controller with ID `045e:02dd`. Leave the sticks at rest when connecting. The first neutral report provides a center estimate. Settings → Controller also saves manual centers. Keyboard flight takes over when disconnected. Restore defaults resets the launch position as well as all settings. SQLite stores them in `~/Library/Application Support/Tiny Throttle/pilot.sqlite`.

If another app holds the Xbox USB interface, the home menu names it. Leave the game running while the other app releases the controller. Tiny Throttle retries automatically. You can reopen Chrome once the game has the controller.

The 5-inch quad weighs an estimated **694 g** in flight. Its 620 g base includes the 6S pack and 1850 KV motors. The top-mounted GoPro HERO5 Session is modelled as a 74 g cube, 38 mm on each side. Its forward mount shifts the centre of mass, changes rotational inertia and makes the front motors spin faster in level flight. The model assumes constant pack voltage, unlimited capacity and still air. Aerodynamic coefficients are estimates.

The control loop runs at 500 Hz. The default roll, pitch and yaw limits are 850, 850 and 650 °/s. Settings → Controller adjusts **Throttle mid** (level hover at 30% of upward travel after the deadzone) and **Throttle expo** (25% by default, higher values give finer control near hover). The initial FPV tilt is 25°. Contact speed along the surface normal determines whether a collision triggers a three-second respawn. The picture dims with signal interference until respawn. X skips the wait.

## Precision Lab

Blueprint keeps the original flight lines and 74 collision shapes. The scenery uses coated steel, epoxy, glass, illuminated gates and a layered mountain skyline. A spatial index selects one parallax-corrected reflection where possible and blends overlapping volumes. Six static captures include the lit terrain and sky. Adaptive irradiance bricks refine the volume near geometry, while stationary surfaces use directional charts and a separate contact bake. The aircraft casts its silhouette on the floor and structures. Fast rotors use time-averaged coverage.

The renderer resolves the 4× multisampled scene in linear RGBA16F. Three downsampled bloom levels feed the display transform before the HUD. Material controls and the selected tone curve are shared between the game and Studio’s Blueprint preview.

The simulator builds lighting locally on startup. It keeps independent quick and final caches in `~/Library/Caches/Tiny Throttle/Lighting`. Sun edits reuse the visibility field and floor contacts. Surface mipmaps have their own cache. Metal regenerates the captures on launch. In Studio, geometry edits reuse the sky when lighting and quality match. [Studio controls](crates/studio/README.md) include material previews, placement, lighting and A/B comparisons.

## Development

Inspect the freestyle model with `cargo studio`. [Frottle Studio](crates/studio/README.md) supports live model reload, CLI control and Metal captures.

Use rustup, Xcode command line tools, Python 3.11+ and Homebrew. Rustup reads the toolchain and components from `rust-toolchain.toml`. Install SDL3 with `brew install sdl3 pkgconf` and enable the local hooks with `git config --local core.hooksPath .githooks`. Cargo uses three build jobs by default.

| Check | Command |
| --- | --- |
| Full local suite without a graphics device | `scripts/check` |
| Flight recordings and expected outcomes | `cargo lab check` |
| Tick-level actuator and pose trace | `cargo lab trace scenarios/freestyle.json` |
| Prepare and verify CPU lighting and surface caches | `cargo fly --bake final` or `cargo fly --bake quick 32 16` (azimuth and elevation in degrees) |
| Metal screenshots under target/ | `cargo fly --capture` |
| Temporary 180-frame SDL3 window with sound and camera switch | `cargo fly --window-test` |
| GPU timestamps and paired stage costs | `cargo fly --profile` |
| Alternating runway light measurements, three runs each | `scripts/check-lighting` |
| Unpaced Metal benchmark | `cargo fly --bench && cargo lab budget target/frames.json` |

For offscreen runs, use `TT_BLOOM=0` to skip the halo passes. Prefix the command with `TT_REFLECTION=0` (off), `1` (single) or `2` (local). `TT_TONE=0/1/2` selects Khronos Neutral, an analytic AgX variant or [Tony McMapface](https://github.com/h3r2tic/tony-mc-mapface). `TT_STOCHASTIC=1` selects a fixed importance sample per runway tile (the flight default). Use `0` for the filtered sum. `TT_DEBUG=1` through `8` shows albedo, normals, roughness, indirect lighting, sunlight, probes, collision shapes or LOD. Example command `TT_TONE=2 cargo fly --capture`.

The game renders at the window’s native pixel density. The offscreen benchmark flies through four gates, turns and returns. It discards 60 warmup frames and records 600 consecutive completions at 2560 × 1440 with 4× MSAA, waiting for the GPU after each submission. It covers physics, view, HUD and rendering. `TT_LAPS=10 cargo fly --bench` replays ten laps on the same renderer, with the same warmup per lap and 6,000 measured frames. The allowed range is 1–120. The window test measures 120 paced intervals after warmup. It detects connected devices but flies scripted inputs. Use `TT_GROUNDED=1 cargo fly --window-test` to hold the chase view at the pad. The game allows three Metal drawables by default for consistent presentation. To compare the shorter queue with a higher risk of missed refreshes, run `TT_LOW_LATENCY=1 cargo fly`. These measurements exclude physical input-to-photon delay.

The internal target requires mean and p95 below 14.29 ms (70 FPS). The public goal is 60 FPS. Compare optimized builds on the same display and thermal conditions. The in-game diagnostics show the last 120 frame intervals, simulation and CPU submission times, sampled queue completion including callback delay, latest USB report age and discarded simulation time. A stationary controller can go a long time without a new report.

[Agent guide](AGENTS.md) · [Headless scenarios](scenarios/README.md)
