# Tiny Throttle

Target macOS on Apple Silicon. Keep the executable named `tiny_throttle` and use the `frottle-` prefix for engine packages. Keep technical notes beside the code. Keep references local, outside the build. Do not create a directory named `docs`.

Read the [Blood skill](https://github.com/anomalyco/blood/blob/dev/skills/blood/SKILL.md) and use `blood guide`, `blood map --sig` and `blood show` with the pinned compiler. Build the game with `scripts/fly`. Run `scripts/check` before handoff.

* `engine/flight` owns the 500 Hz simulation and spatial queries. `engine/frame` owns CPU visibility. Keep these kernels free of I/O, host services and allocations. Pass immutable slices and caller-owned scratch. Preserve explicit capacity errors.
* `scripts/lab check` checks the scenario contracts. `scripts/lab parity` compares the numeric observations of every tick against the migration baseline. Preserve failures and add a reproducer before fixing them. Use independent expectations for behavior changes.
* Decode assets in workers. Keep GPU submission on the host. Confine explicit GPU waits and readbacks to `game/rehearsal.blood`. Keep device state separate from arming. Disconnecting disarms even when the last sample was centered.
* Keep Rune on its own transparent layer with plain type and one active highlight. Skip it when hidden. Keep the Controls page self-contained. Only draw enabled instruments.
* Validate frame pacing on Apple Silicon. Measure 600 frames after 60 warmup frames at 2560 × 1440, 4× MSAA, including GPU completion. Both mean and p95 must fit 1/70 second. Report results per world, and state what still needs hardware or a playtest.
