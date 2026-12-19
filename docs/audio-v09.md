# Rebuild the offline v0.9 audio reference

The generator checks all 618 native RGBA exposures of the three v0.8.1 effects takes, then builds a separate three-minute, 24 fps sync plate. It does not change the takes, attach sound to them, or use an audio device.

## Reproduce

From the repository root, use the cached validator and `graph-frames` from `target/v08/env.sh`, the existing effects projects and export metrics under `exports/trazempo-v081/`, and the prior material and contact audits under `target/v081/`.

```sh
umask 077; source target/v08/env.sh
python3 -B -m unittest discover -s examples -p test_audio_reference.py
scratch=$(mktemp -d)
python3 -B examples/audio_reference.py "$scratch/bundle"
```

The destination must be new. Open `bundle/flash-project` as a native project to edit the three flash nodes. `bundle/clicks.wav` is a separate 48 kHz stereo PCM16 file. `bundle/cues-and-locks.json` records the source graph and full RGBA hashes, per-take cues and support intervals, and the sync fixture's hashes and marker positions. Generated files and historical references are local, not part of a clean checkout.

## Read the cue table

All three takes share these zero-based exposures. A touchdown is the first interval after a gap in that **foot's** support; heel and toe on the same foot are not separate steps. Both feet are already supported at f000. A toe rolling down onto an already planted foot, and heel/toe intervals split at new action beats, are not touchdowns. The independent v0.8.1 contact report matches all 108 scored heel/toe intervals across the effects takes.

| Cue | Frames |
| --- | --- |
| Touchdowns | f018 far, f036 near, f054 far, f072 near, f090 far, f108 near, f118 far |
| Brake | f108, also the near heel touchdown |
| Punch | f185 hand contact; f179 is the anticipation cut, not a cue |

The far foot lands flat at f117.5 in the score; f118 is the first exposure at or after contact. The cue table retains both the scored seconds and the exposed frame.

## Check the sync plate without playback

| Marker | Flash frame | Click onset (sample frame) |
| --- | ---: | ---: |
| Start | 0 | 0 |
| Middle | 2160 | 4,320,000 |
| End | 4319 | 8,638,000 |

Each click is 240 sample frames (5 ms, peak −30.1 dBFS). Tests check the full native frame stream and WAV payload, including black frames and digital silence between markers. The local independent proof also checks FFmpeg-decoded lossless video and PCM, and `ffprobe` verifies the full video timestamp grid and WAV format:

```sh
python3 -B target/v09/reference/verify.py "$scratch/bundle"
```

The local proof found zero sample offset at all three markers. This is an offline fixture check, not playback latency or drift measurement.
