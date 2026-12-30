# Recorded layers

These are edited excerpts of [CC0](https://creativecommons.org/publicdomain/zero/1.0/) recordings, embedded as mono signed 16-bit little-endian PCM at 24 kHz. Only the prepared cuts ship. The mix, timing and room response are computed during playback.

| Cuts | Original | Recordist |
| --- | --- | --- |
| hard, wood, soft | [Toolbox drops](https://freesound.org/people/Nox_Sound/sounds/556648/) | Nox_Sound |
| alloy, rail | [Aluminium plate](https://freesound.org/people/Olichite/sounds/238897/) | Olichite |
| sheet | [Metal sheet hit](https://freesound.org/people/Stereo%20Surgeon/sounds/262516/) | Stereo Surgeon |
| crack | [Parrot AR drone](https://freesound.org/people/timsc/sounds/332036/) | timsc |
| cement | [Metal scraping on cement](https://freesound.org/people/BehanSean/sounds/422431/) | BehanSean |
| plank | [Close-miked plank](https://freesound.org/people/RutgerMuller/sounds/104013/) | RutgerMuller |

To recut, run `scripts/bake-audio /path/to/masters` with FFmpeg on the path.
Keep one original Freesound file per ID outside the repository. The
[cutter](../../../../examples/bake-audio/main.rs) reads each master once up
to the final cut. All thirteen clips must pass before any PCM file is
replaced. Normal builds use the checked-in clips.

Run `cargo test --locked -p frottle-workers --example bake-audio` to check
the filter, onset and crossfades against the original PCM checksums on
synthetic noise. This needs neither the master recordings nor FFmpeg.
