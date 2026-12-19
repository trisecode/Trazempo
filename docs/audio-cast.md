# Author the v0.9 cast soundtracks offline

`audio_cast_v09.build_cast(root: pathlib.Path) -> pathlib.Path` writes six editable projects and returns the resolved output directory. Give it an existing, empty, private scratch directory outside the source exports and audio library. From the repository root, with the local `audios/`, `exports/trazempo-v081/`, and FFmpeg on `PATH`:

```sh
umask 077; source target/v08/env.sh
scratch=$(mktemp -d)
python3 -B - "$scratch" <<'PY'
from pathlib import Path
import sys
from audio_cast_v09 import build_cast

print(build_cast(Path(sys.argv[1])))
PY
```

Open `<scratch>/<short|tall|broad>/<full|effects>/project` in the editor. The SDK copies each v0.8.1 effects graph byte for byte and embeds validated 48 kHz stereo PCM in the new projects. The source projects and WAVs are read-only; intermediate SDK bundles live in a separate temporary directory and are cleaned up on exit. This example does not export video, write to the historical exports, or publish a delivery. If a later project write fails, use a fresh scratch directory to retry; earlier projects can remain in the first one.

## Sound choices

| Body | Footwear | Narration from source start, placed at f6 |
| --- | --- | --- |
| `short` | Sneakers (`zapatilla`) | `narrador`: 6.05 s |
| `tall` | Leather boots (`bota_cuero`) | `mujer`: 5.90 s |
| `broad` | Reinforced boots (`bota_pesada`) | `varon_grave`: 6.83 s |

Each body cycles four recordings of its footwear at the seven touchdowns. The skid is bound to f108, independently of the simultaneous touchdown. The punch is bound to the hand contact at f185, not the f179 camera cut. Bindings use scored time, so the last step is at f117.5 (first shown at f118). Breathing and effort are independent effects clips, alongside a continuous exterior ambience bed. The `full` projects add music and narration, with the narration trimmed at measured silence. In `effects`, only the music and voice tracks are muted; unmute them to edit or restore the full mix. Gains and fades are non-destructive.

## Verify before export

With `target/v08/env.sh` sourced and a prebuilt `mix_pcm` next to `TRAZEMPO_GRAPH`:

```sh
umask 077; source target/v08/env.sh
python3 -B -m unittest discover -s examples -p test_audio_cast_v09.py
```

The check authors all six projects in private scratch, checks their unchanged 206-frame 1080p24 graphs, verifies canonical PCM and motion-bound onsets, and renders 412,000 stereo sample frames per variant with the native mixer. The offline check found a latest event transient 397 samples (8.27 ms) after its event at the test threshold, and a maximum mix peak of about −4.6 dBFS without automatic attenuation. This measures the authored audio, not device playback or decoded video sync.

For S9 delivery, [export with audio](export-audio.md) from both variants for each character. Check the decoded videos for picture/sound alignment and listen for narration clarity and the three footwear materials; measure playback performance at 1080p24. Those video and listening checks are not part of the authoring example.
