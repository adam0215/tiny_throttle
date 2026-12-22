# Tiny Throttle

An FPV simulator in development for Apple Silicon. The current executable runs a synthetic frame. Flight, input and geometry can be tested without a window or controller.

## Local setup

Use rustup, Xcode command line tools, Python 3.11+ and Homebrew. Rustup reads the stable channel and components from `rust-toolchain.toml`.

```sh
brew install sdl3 pkgconf
git config --local core.hooksPath .githooks
cargo lab check
cargo run --features native
scripts/check
```

[Agent guide](AGENTS.md) · [Headless scenarios](scenarios/README.md)

The native feature builds SDL3, wgpu with Metal and WGSL, Rune, RuneKit, libusb, glTF, Rapier and Kira. The lab runs without that feature. The native startup probe checks library integration without opening devices. There is no playable renderer yet.

## Performance on the M1 MacBook Air

Target **70 FPS internally** (14.29 ms) for margin above the **60 FPS public goal** (16.67 ms). Use an optimized build and record resolution, scene, thermal state and frame pacing. Measure uncapped completed frames for headroom. Separately test presentation at display refresh. A 60 Hz presentation cap cannot demonstrate 70 FPS.

`cargo lab budget frames.json` reads a JSON array of at least 600 positive intervals in nanoseconds after warmup. Use end-to-end frame completions including GPU work. Both mean and p95 must meet the internal budget. The report also gives the public result. The command evaluates supplied measurements and does not capture them.

`scripts/check` separately requires zero measured allocations on the test thread after warmup and a CPU p95 below 500 µs for 10,000 candidate objects. This test excludes GPU work, presentation, hardware reads and visible menus.
