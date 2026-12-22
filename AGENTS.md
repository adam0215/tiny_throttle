# Tiny Throttle

Build an original FPV simulator for this Apple Silicon Mac. Start with one row and its closest test. Local instructions live next to their code. Never create a directory named `docs`. Keep `references/` local and out of builds.

| Change | Entry point | Fast check |
| --- | --- | --- |
| Tick pacing or body motion | `crates/flight/src/lib.rs` or `motion.rs` | `cargo test -p tt-flight` and `cargo lab check` |
| Visibility or swept contacts | `crates/frame/src/lib.rs` or `sweep.rs` | `cargo test -p tt-frame` and `cargo lab check` |
| Controller reports or device work | `crates/workers/src/lib.rs` | `cargo test -p tt-workers` |
| Rune menu | `crates/overlay/src/lib.rs` | `cargo test -p tt-overlay --features native` |
| Mac host, SDL3 or wgpu | `src/main.rs` | `cargo run --features native` |
| Regression scenario | `scenarios/README.md` and the nearest JSON example | `cargo lab check` |
| Frame budget | `tests/frame_budget.rs` or `crates/lab/src/budget.rs` | `cargo test --release --test frame_budget -- --ignored --nocapture` |

## Contracts

- Keep per-tick logic in flight and CPU drawing decisions in frame. Both link without std or an allocator. Accept values, immutable slices and caller-owned scratch. Report overflow explicitly.
- Run the same `Body::step` and spatial queries in the game and lab. Keep validation at input boundaries. Add a replay with an independently derived expectation when behavior changes.
- Read devices and decode assets in workers. Sample the latest whole input without waiting. After disconnect, handle arming separately from centered sticks.
- The host owns the window and GPU submission. Keep Rune on its own transparent layer and skip it while hidden. Keep graphics, I/O and Rapier objects out of the kernels.
- Run `scripts/check` before handoff. Preserve failures and add a reproducer before fixing them. Report measured scope, including anything that needs a live device or playtest.

The dependency allowlist lives in `scripts/check-boundaries`. Update policy and its negative tests together when an architecture change is intentional.
