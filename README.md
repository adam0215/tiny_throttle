![A freestyle quad at Varvet](media/cover.png)

# Tiny Throttle

Fly an FPV quad through a shipyard, over an orchard, between stilt houses or under a kitchen table. Tiny Throttle runs on Apple Silicon Macs. The simulator, editor, replay lab and asset tools are written in [Blood](https://github.com/anomalyco/blood). The renderer uses Metal.

[Portens status och mätningar på svenska](FORTSATT.md) · [Flight lab](scenarios/README.md) · [Frottle Studio](engine/studio/README.md) · [Model workshop](art/README.md)

## Fly

For the tested local build, open **target/Tiny Throttle.app** in Finder. To build from source, install the Xcode Command Line Tools, Homebrew under `/opt/homebrew` and Blood 0.0.25. The Finder launchers look for `blood` in `~/.blood/bin`, `/opt/homebrew/bin` and the inherited `PATH`. Run these commands in the project root.

```sh
brew install sdl3 libusb opus
export PATH="$HOME/.blood/bin:$PATH"
blood --frozen pkg fetch
scripts/fly
```

You can also open **Tiny Throttle.command** in Finder. The launcher builds a native release, then starts the game in the directory containing its assets. The first build fetches the locked SQLite package if needed. No Rust toolchain is required. Run `./target/tiny_throttle` from the project root to start an existing build. Use `./target/tiny_throttle --help` to list captures and checks without opening a window.

Run `scripts/bundle` to make a local Apple Silicon application. It contains the game, packed assets, Metal sources, SDL3, libusb and Opus. The [Finder icon](engine/tools/icon.blood) shows Scout from above. The packager draws it in Blood and uses macOS `iconutil` to assemble all ten sizes and scales. The [build tool](engine/tools/bundle.blood) verifies the new ad hoc signature and exchanges the finished app with an earlier signed build. It refuses to overwrite a modified app. The bundle is intended for local use. It has not been notarized.

`./target/tiny_throttle --check-assets` decodes the runtime files and prints their SHA-256 checksums. The packager reads this list from the game, copies only those files and runs the same check from inside the signed app. A missing file, a decoder error or a changed checksum leaves the previous app in place. You can run this check without opening a window.

The [asset layer](game/bundle.blood) uses [SDL_GetBasePath](https://wiki.libsdl.org/SDL3/SDL_GetBasePath) to find packaged files. The app stores [compressed lighting and terrain](engine/render/README.md#lighting-and-disk-usage) in `~/Library/Caches/Tiny Throttle Blood/lighting`. Opening a location for the first time after a cache format change rebuilds its entries. The command-line game uses `target/lighting`. Set `TT_CACHE=0` for a run without persistent caches.

Start with the throttle at idle. Use the keyboard, an Xbox controller over USB or a gamepad recognised by SDL3. After reconnecting a controller, bring the throttle back to idle before flying. Open **Drones** to look around the workbench with the right stick. Choose an aircraft to fly, or move right to adjust its throttle curve, rates and camera. Each aircraft remembers its own settings. The game saves settings and flight time in `~/Library/Application Support/Tiny Throttle Blood/pilot.sqlite`. On first launch it can read an existing Tiny Throttle profile. Both simulators keep their own saves after that.

| Action | Xbox | Keyboard |
| --- | --- | --- |
| Navigate, select, back | Stick or D-pad, A, B | Arrows, Return, Backspace |
| Throttle | Left stick up | W / S, Shift to cut |
| Yaw | Left stick left / right | A / D |
| Pitch and roll | Right stick | I / K and J / L |
| Switch FPV and chase views | Y | Y |
| Adjust camera tilt | D-pad up / down | Up / down |
| Adjust chase distance | D-pad left / right | Left / right |
| Respawn | X | X |
| Rewind up to eight seconds | Hold LB | Hold R |
| Instant replay | RB | P |
| Save launch point | Hold A for one second | Hold Space for one second |
| Toggle instruments | View | V |
| Pause | Menu | Esc |
| Full screen | Display & sound | F |

## Choose a flight

![The assembly hall, orchard and coast](media/worlds.jpg)

| Location | Try this | Gallery |
| --- | --- | --- |
| [Blueprint](media/blueprint.png) | Learn the illuminated gates, decks and tower. | `launch` |
| Varvet | Carry speed through the assembly hall and out over the dry dock. | `hall` |
| Äppelbacken | Follow the stream under the mill bridge and through the orchard. | `stream` |
| Skäret | Slip under the boardwalk beside the moored boats. | `tide` |
| Köket | Thread the gap between a pendant and the stone island. | `joinery` |
| Bergrummet | Dive through a dismantled turbine or bank through the old cooling galleries of an abandoned Swedish defence facility. | `turbine` |

Watch the cranes travel through Varvet or follow the tractor to the edge of
Äppelbacken. In Skäret, two fishing boats leave the harbour. The empty
skiffs stay on their moorings and rock with the swell. The scene keeps
moving while the drone is parked. Replays preserve positions, sounds and
wakes.

Start at **Turbine hall** to fly underneath unit 04, climb through its open
centre or skim through the guide vanes. The blue lights lead to the high
gallery and the suspended cage in **Lift shaft**. From the cage, follow
the wall lamps up into the rock and dive back to the main tunnel.
The amber passage takes you low between two cooling mains. Every route
works in both directions.

In **Time & weather**, adjust **Fog** and **Wetness** separately. Zero fog
keeps the normal visibility. Wetness starts at 50%, preserving each
surface's original finish. Try 80% to see timber and soil darken.
At 100%, look for droplets on paint and reflections on the asphalt
between puddles. [Wet finishes](engine/render/README.md#inspect-wet-finishes)
change the lighting on contact surfaces. Grip stays the same.

For a misty morning in the shipyard, try
`TT_WORLD=varvet TT_HOUR=6.6 TT_FOG=0.68 TT_WETNESS=0.93` before the
gallery command.

The [aircraft](engine/flight/drone.blood) have different power, mass and camera positions. The Freestyle 5″ uses a six-cell pack and carries a 74 g action camera. The Tiny Whoop 65 turns 31 mm ducted propellers for indoor flight. The Scout 65 shares the wheelbase and uses 16,000 KV motors and a 3° tilt for slower practice.

The [flight loop](engine/flight/README.md) advances every 2 ms. Actual Rates shape the stick response. The controller mixes feedforward and gyro feedback, then computes each rotor's load, battery sag, local wind and wake. Try braking hard after a dive or pulling away from a wall. Lift changes with clearance, disturbed air and crossflow. In a glancing impact, only the speed into the surface counts towards a crash.

Rotor load changes the sound of each motor. Nearby surfaces return early echoes, obstacles muffle distant sources and enclosed rooms add a stereo tail. Water, contact sweeps and the acoustic field share the same wave model. See the [water and smoke experiments](engine/review/README.md).

### Check playback timing

Run `scripts/fly --audio-test` to exercise the default output for ten seconds.
The game mixes the four rotors at 18,000 RPM and submits silence with the
same block size. The check leaves system volume alone and opens no microphone.
It returns a failure if the device requested more input than was queued, if
the mix stayed silent, or if the worker delivered no audio.

```sh
scripts/fly --audio-test 30
TT_AUDIO_STALL_MS=15 scripts/fly --audio-test 20
SDL_AUDIO_DEVICE_SAMPLE_FRAMES=1024 scripts/fly --audio-test 20
```

The second run delays the producer every half second. The last requests a
larger device buffer. Read the actual period and the number of shortfalls
in the output. Zero frames remaining after a pull can be normal when that
pull received exactly enough data. Test how the motors sound in flight too.

[Playback](game/speaker.blood) uses the device period, converted to 48 kHz
input frames, to size its queue. Each [SDL pull](engine/platform/audio.blood)
wakes the mixer. The callback never synthesizes samples, waits for the worker,
or allocates memory. If the device runs short, the worker ramps in from
silence and adds a temporary reserve, then shortens the queue again.

To check the signal itself on a 48 kHz stereo output, run the scripted
shipyard flight with the first-person camera and a 1,024-frame period.

```sh
TT_CACHE=0 TT_WORLD=varvet TT_AUDIO_FPV=1 TT_AUDIO_CHECK=1 \
    SDL_AUDIO_DEVICE_SAMPLE_FRAMES=1024 scripts/fly --window-test
```

This plays the game audio. The [postmix check](engine/platform/audio_trace.blood)
compares both channels frame by frame through the last buffer SDL passes to
the device. It reports the active frames, differences, longest callback interval,
shortfalls and device faults. A route change, a truncated comparison, silence
throughout or any difference fails the check. It uses two bounded memory
buffers and writes no audio files. Only the scripted window test enables it.
`TT_AUDIO_FPV=1` keeps the pilot view, sets motor volume to 33% and starts
at 06:15. `TT_WINDOW_FULLSCREEN=1` exercises the full-screen transition.
Both use temporary settings.

## Instant replay

Press **P** or **RB** in flight, or choose **Instant replay** in the pause menu.
The game keeps the last 30 seconds in memory. Playback opens eight seconds
from the end, with the live aircraft on hold. At the end, press Play to watch
the whole flight segment. Close the replay to return to the same instant.

| During replay | Xbox | Keyboard |
| --- | --- | --- |
| Play or pause | A | Space |
| Jump one second and pause | D-pad left / right | Left / right |
| Speed from ¼× to 2× | D-pad up / down | Up / down |
| Cycle Track, Chase, Orbit, FPV and Free | Y | Y |
| Move and look in Free | Left and right sticks | WASD and IJKL |
| Rise or descend in Free | LB + left stick | R + W / S |
| Show or hide the timeline | View | V |
| Export the full clip | X | X |
| Cancel export or close replay | B | Esc |

Export uses the selected camera and speed for the entire buffered clip.
It saves a 1080p60 MP4 with stereo game audio, without overlays or microphone
audio, to `~/Movies/Tiny Throttle`. Set `TT_EXPORT_DIR` to choose another folder.
The game uses AVFoundation on macOS.

To check a full replay in the game window, run the first command below. It cycles
through all five cameras, saves a half-speed clip and checks that the live flight
resumes at the same instant. The second command checks the granite up close
under small camera movements.

```sh
TT_WORLD=bergrummet TT_REPLAY=1 TT_EXPORT_DIR="$PWD/target/replays-test" scripts/fly --window-test
TT_WORLD=bergrummet scripts/fly --stability fracture
```

## Record and review

Move left on the home page to open the developer menu and start a recording. The microphone stays muted until you opt in from the menu or press **M** while recording. Press **M** again to mute. The recording folder contains the timeline, motion data and any voice notes in Ogg Opus segments.

```sh
scripts/review-recording --at 7.5 --render
scripts/review-recording --notes
TT_RECORD=1 TT_PICKER=1 TT_WORLD=koket scripts/fly --window-test
```

The last command uses in-memory settings and writes to `target/recordings-test/`. The [review guide](engine/review/README.md) covers older recordings, voice notes and video output. Media processing uses FFmpeg and ffprobe.

## Explore the project

- Open **Frottle Studio.command** or run `scripts/studio` to inspect an airframe, change a finish, place scenery and compare lighting from one viewpoint. The [Studio guide](engine/studio/README.md) includes local commands and live editing.
- Start with [environment principles](environments.md) and [scene construction](engine/world/README.md). [Model recipes](art/README.md) generate the scenery packs. The game and Studio share the same meshes.
- Use the [flight lab](scenarios/README.md) to replay a scenario without a GPU. `scripts/lab parity` checks the observations at every tick against the migration baseline.
- See [rendering and performance](engine/render/README.md) for proof images, camera tracks, profiling and the 70 FPS budget. [Development checks](AGENTS.md) cover the project boundaries and test suites.

```sh
scripts/check
scripts/fly --workshop
scripts/fly --listen contacts
TT_WORLD=varvet scripts/fly --gallery hall
TT_WORLD=skaret scripts/fly --capture
TT_WORLD=appelbacken scripts/fly --bench && scripts/lab budget target/frames.json
```

For a Git checkout, `git config --local core.hooksPath .githooks` enables the optional [commit](.githooks/pre-commit) and [push](.githooks/pre-push) checks. The commit hook checks paths, package boundaries, real-time code and lint. The push hook checks outgoing paths and runs `scripts/check`.

## Headless development on Linux

Install a native linker (`cc`), `curl` and `sha256sum`. Run these commands from the workspace root. If Blood is missing, `scripts/setup-cloud` checks a pinned installer against its SHA-256 digest and installs Blood 0.0.25 under `~/.blood`.

```sh
export PATH="$HOME/.blood/bin:$PATH"
scripts/setup-cloud
blood --frozen test engine/flight engine/frame
scripts/lab trace scenarios/gap.json
blood --frozen test --skip-tag profile --skip-tag cpu_budget engine/world
scripts/check-models --portable
scripts/check
```

`scripts/setup-cloud` fetches the locked package, checks dependencies and runs a synthetic frame, a menu and arming check and one flight. `scripts/check` selects the headless suite on Linux. Use `scripts/check --portable` on macOS to run the same package selection. Window, device, Studio and Metal checks need an Apple Silicon Mac.

The renderer includes [CC0 surface scans](art/scans/README.md), [sky photographs](art/skies/README.md) and the [Tony McMapface](https://github.com/h3r2tic/tony-mc-mapface) colour lookup table by Tomasz Stachowiak, distributed under the [MIT licence](art/color/LICENSE-MIT).
