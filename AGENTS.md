# Tiny Throttle

Build an original FPV simulator for this Apple Silicon Mac. Start with one row and its closest test. Local instructions live next to their code. Never create a directory named `docs`. Keep `references/` local and out of builds.

Frottle Engine packages use `frottle-` in Cargo and `frottle_` in Rust. Keep the engine name internal. The game is Tiny Throttle and its package and binary are `tiny_throttle`.

| Change | Entry point | Fast check |
| --- | --- | --- |
| Tick pacing or body motion | `crates/flight/src/lib.rs` or `motion.rs` | `cargo test -p frottle-flight` and `cargo lab check` |
| Visibility or swept contacts | `crates/frame/src/lib.rs` or `sweep.rs` | `cargo test -p frottle-frame` and `cargo lab check` |
| Flight tuning or contacts | [Flight guide](crates/flight/AGENTS.md) | `cargo lab check` |
| Controller reports, audio or SQLite | `crates/workers/src/devices.rs` or `storage.rs` | `cargo test -p frottle-workers --features native` |
| Bindings and arming | `src/controls.rs` and `src/session.rs` | `cargo test --features native --bin tiny_throttle` |
| Camera, HUD and diagnostics | `src/camera.rs`, `src/hud.rs`, `src/metrics.rs` | `cargo fly --capture` |
| Geometry and shaders | [Scenery guide](src/world/AGENTS.md) | `cargo fly --capture` |
| Rune menu | `src/menu.rs` and `crates/overlay/src/panel.rs` | `cargo test -p frottle-overlay --features native` |
| Mac host, SDL3 or wgpu | `src/host.rs` | `cargo fly --window-test` |
| Regression scenario | `scenarios/README.md` and the nearest JSON example | `cargo lab check` |
| Frame budget | `tests/frame_budget.rs` or `crates/lab/src/budget.rs` | `cargo test --release --test frame_budget -- --ignored --nocapture` |

## Contracts

- Keep per-tick logic in flight and CPU drawing decisions in frame. Both link without std or an allocator. Accept values, immutable slices and caller-owned scratch. Report overflow explicitly.
- Run the same `Quad::step`, `Body::step` and spatial queries in the game and lab. Keep validation at input boundaries. Add a replay with an independently derived expectation when behavior changes.
- Read devices and decode assets in workers. Sample the latest whole input without waiting. After disconnect, handle arming separately from centered sticks.
- The host owns the window and GPU submission. Keep Rune on its own transparent layer and skip it while hidden. Keep graphics, I/O and Rapier objects out of the kernels.
- Menu pages use plain typography and one active highlight. Keep controls on the Controls page. Omit breadcrumbs, status strips and instructional copy. Draw only the selected in-flight instruments.
- Keep GPU waits and readbacks in `src/rehearsal.rs`. Check the 70 FPS budget with `cargo fly --bench && cargo lab budget target/frames.json`.
- Run `scripts/check` before handoff. Preserve failures and add a reproducer before fixing them. Report measured scope, including anything that needs a live device or playtest.

The dependency allowlist lives in `scripts/check-boundaries`. Update policy and its negative tests together when an architecture change is intentional.
