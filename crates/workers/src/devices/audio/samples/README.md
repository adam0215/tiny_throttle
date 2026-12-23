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
| rotor | [Tiny Hawk 2 flight](https://freesound.org/people/Sadiquecat/sounds/677833/) | Sadiquecat |

To recut, run `scripts/bake-audio /path/to/masters` with FFmpeg, Python, NumPy and SciPy installed. Use one original file per ID with the Freesound filename. Keep the masters outside the repository. Normal builds use the checked-in cuts.
