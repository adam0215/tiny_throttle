# Tiny Throttle

Tiny Throttle targets macOS on Apple Silicon. Start with the relevant entry point and its focused check. Keep technical notes beside the code. Never create a directory named `docs`. Keep `references/` local and out of builds.

Use `frottle-` for engine packages and `frottle_` for their Rust imports. Keep the game title Tiny Throttle and the package and binary name `tiny_throttle`.

| Change | Entry point | Fast check |
| --- | --- | --- |
| Tick pacing or body motion | `crates/flight/src/lib.rs` or `motion.rs` | `cargo test -p frottle-flight` and `cargo lab check` |
| Visibility or swept contacts | `crates/frame/src/lib.rs` or `sweep.rs` | `cargo test -p frottle-frame` and `cargo lab check` |
| Flight tuning or contacts | [Flight guide](crates/flight/AGENTS.md) | `cargo lab check` |
| Controller reports, audio or SQLite | `crates/workers/src/devices.rs` or `storage.rs` | `cargo test -p frottle-workers --features native` |
| Bindings and arming | `src/controls.rs` and `src/session.rs` | `cargo test --features native --bin tiny_throttle` |
| Camera, HUD and diagnostics | `src/camera.rs`, `src/hud.rs`, `src/metrics.rs` | `cargo fly --capture` |
| World design and flight lines | [Environment principles](environments.md) and [scenery guide](src/world/AGENTS.md) | `cargo test --features native --lib world::` |
| Scenery meshes and LODs | [Model pipeline](art/README.md) and `src/world/mesh/asset.rs` | `scripts/check-models` |
| Geometry and shaders | [Scenery guide](src/world/AGENTS.md) | `cargo fly --capture` |
| Rune menu | `src/menu.rs` and `crates/overlay/src/panel.rs` | `cargo test -p frottle-overlay --features native` |
| Mac host, SDL3 or wgpu | `src/host.rs` | `cargo fly --window-test` |
| Regression scenario | `scenarios/README.md` and the nearest JSON example | `cargo lab check` |
| Frame budget | `tests/frame_budget.rs` or `crates/lab/src/budget.rs` | `cargo test --release --test frame_budget -- --ignored --nocapture` |

## Linux and Codex Cloud

Follow the [headless setup](README.md#headless-development-on-linux) on a fresh machine. Use `cargo lab check` for fast iteration and `cargo test --locked --features world --lib world::` for CPU scenery tests. Use `scripts/check-models --portable` for cross-platform pack comparisons. `scripts/check` selects the headless suite on Linux. Reserve native checks, Studio and Metal performance claims for an Apple Silicon Mac.

## Contracts

- Keep per-tick logic in flight and CPU drawing decisions in frame. Both link without std or an allocator. Accept values, immutable slices and caller-owned scratch. Report overflow explicitly.
- Run the same `Quad::step`, `Body::step` and spatial queries in the game and lab. Keep validation at input boundaries. Add a replay with an independently derived expectation when behavior changes.
- Read devices and decode assets in workers. Sample the latest whole input without waiting. After disconnect, handle arming separately from centered sticks.
- The host owns the window and GPU submission. Keep Rune on its own transparent layer and skip it while hidden. Keep graphics, I/O and Rapier objects out of the kernels.
- Menu pages use plain typography and one active highlight. Keep controls on the Controls page. Omit breadcrumbs, status strips and instructional copy. Draw only the selected in-flight instruments.
- Keep GPU waits and readbacks in `src/rehearsal.rs`. Check the 70 FPS budget with `cargo fly --bench && cargo lab budget target/frames.json`.
- Run `scripts/check` before handoff. Preserve failures and add a reproducer before fixing them. Report measured scope, including anything that needs a live device or playtest.

The dependency allowlist lives in `scripts/check-boundaries`. Update policy and its negative tests together when an architecture change is intentional.

## Graphics checks

The Finder launcher and `cargo fly` both use the release profile. For a faster edit loop, use `cargo run --locked --features native -- --gallery` or Studio. Keep release builds for timing.

The game uses the window’s native pixel density. The offscreen benchmark renders at 2560 × 1440 with 4× MSAA. Each lap discards 60 warmup frames and measures 600 frames, including simulation, rendering, HUD and GPU completion. The mean and p95 must each fit 14.29 ms. The frame budget excludes physical input and display latency.

| Check | Command |
| --- | --- |
| Render a named world view | `TT_WORLD=varvet cargo fly --gallery hall` |
| Record a fixed flight and independent timing laps for each world | `scripts/check-environments baseline` or add `--laps 3` for 1,800 measured frames per world |
| Compare the same camera tracks after a change | `scripts/check-environments revision --against baseline` (optionally `--world skaret`) |
| Compare a powered climb, prop wash and hard braking | `cargo fly --listen airflow` writes `target/airflow.wav` and reports the peak wake and braking signals from each manoeuvre. |
| Check vegetation, dust, leaves and rewind at a fixed instant | `cargo test --locked --features native --bin tiny_throttle rotor_wake -- --ignored --nocapture --test-threads=1` |
| Check all aircraft on the bench, the crane and the picker | `cargo fly --workshop` or [record a preview](src/world/workshop/README.md) |
| Check the fitted island, pendants and garden | `TT_WORLD=koket cargo fly --gallery joinery` |
| Compare the plate shop and open quay over one doorway pass | `cargo fly --listen doorway` |
| Compare sliding and impact on hard ground, wood and metal | `cargo fly --listen contacts` |
| Hear the scene from a named camera | `TT_WORLD=appelbacken cargo fly --listen stream` |
| Prepare and verify lighting caches | `cargo fly --bake final` or `cargo fly --bake quick 32 16` (azimuth and elevation in degrees) |
| Capture FPV, chase, menu and crash views | `cargo fly --capture` |
| Watch the full 70 Hz kitchen test flight with instruments | `TT_WORLD=koket cargo fly --capture motion \| ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1080 -framerate 70 -i - -c:v libx264 -crf 16 -pix_fmt yuv420p -movflags +faststart target/koket.mp4` |
| Fly the same orbit with Scout instead of the sport build | Append `scout` after `--capture motion`. The timing run always uses its original aircraft. |
| Check Scout at quarter stick and through a roll over the dining table | `cargo test --locked --features native --bin tiny_throttle scout_tap_and_roll` or replace `--capture motion` with `--capture sticks` in the video command above. |
| Isolate downwash on a fixed test stand, from stopped motors to spin-down | `TT_WORLD=appelbacken cargo fly --capture wake \| ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1080 -framerate 60 -i - -c:v libx264 -crf 16 -pix_fmt yuv420p target/leaves.mp4` |
| Reproject a fixed eye through subpixel shifts, yaw and roll | `TT_WORLD=skaret cargo fly --stability tide` or any gallery shot. JSON lines report 8-bit luma error and the share beyond all four neighbouring taps by more than 8 levels. The residual PNG marks these excursions in red and resampling error in green. |
| Profile CPU encoding, visible mesh counts and GPU stages | `TT_WORLD=varvet cargo fly --profile` |
| Pair water costs at a gallery camera | `TT_WORLD=skaret cargo fly --profile-water piles` rotates flat colour, optics and planar reflections at 600 identical banking poses per mode. Compare `tide`, Varvet's `splash` and Äppelbacken's `stream`. These scenery timings exclude the pilot, aircraft and HUD. |
| Compare runway light sampling over six runs | `scripts/check-lighting` |
| Repeat ten laps on one device | `TT_LAPS=10 cargo fly --bench && cargo lab budget target/frames.json` |
| Test world selection, presentation and audio | `TT_WORLD=varvet cargo fly --window-test` |
| Exercise every world switch, including a pause during loading, on Metal without a window | `cargo test --locked --features native --bin tiny_throttle menu_changes_worlds -- --ignored` |

The window test uses fresh in-memory settings and selects the requested world through the menu. It advances the script at 60 simulation frames per second and reports 120 real submission intervals after warmup. The compositor may accept frames faster than it displays them. Use `--bench` to measure through GPU completion. Set `TT_GROUNDED=1` for a stationary chase view or `TT_LOW_LATENCY=1` to compare two Metal drawables against three.

Use fresh run names for comparisons. Inspect `target/flights/<run>/<world>/` for the track, contact sheet, measurements and budget verdict. The script keeps failed budgets available for diagnosis. Run `cargo lab budget` on each `frames.json` for a blocking check.

Repeat the flight budget separately with `TT_WORLD=blueprint`, `varvet`, `appelbacken`, `skaret` and `koket`. The rehearsal uses the Tiny Whoop on the kitchen lap and the five-inch quad on the outdoor laps. Keep the foreground game and other GPU work closed during timing. Omit the camera name after `--gallery` to render all [named views](src/world/places.rs) in that location.

Offscreen options include `TT_BLOOM=0`, `TT_REFLECTION=0/1/2` (off, single, local), `TT_TONE=0/1/2/3` (Khronos Neutral, analytic AgX, Tony McMapface, Film), and `TT_STOCHASTIC=0/1` (filtered sum, fixed importance sample). Compare `TT_WATER=0/1/2` (flat, optical, planar) and `TT_OCCLUSION=0/1` (frustum alone or with opaque panels). `TT_DEBUG=1` through `8` shows albedo, normals, roughness, indirect lighting, sunlight, probes, collision shapes or LOD.
