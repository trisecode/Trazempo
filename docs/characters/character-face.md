# Animate a profile face without changing its body motion

The courier blinks, glances forward, strains during the run, and looks surprised during braking. Both takes use the same [T6 retarget](character-retarget.md). The expressive painter reuses the [T3 outfit and rig](character-rigs.md) but draws its own portrait and a single set of features. The original T3 painter is still available separately.

## Try the courier

From the repository root, with the cached validator and renderer and FFmpeg on `PATH`, choose a **new** proof directory:

```sh
PYTHONPATH=sdk/python:examples python3 -B examples/character_face.py \
  target/v07/face/recheck --proof \
  --validator target/debug/examples/validate_graph \
  --renderer apps/viewer/target/debug/graph-frames
```

Open `closeups.png`: neutral on top, animated below; blink, gaze, effort, and surprise from left to right. Each column compares the same frame of the same body action. `metrics.txt` records the track comparison against T6 and the visible pixel differences. The proof checks all 206 frames, including the untouched witness in the right panel. Both graphs are retained in `neutral/` and `moving/`.

| Option | Use it for |
|---|---|
| `--body short`, `tall`, or `broad` | Choose a T3 profile; defaults to `short`. |
| `--validator PATH` | Validate `graph.json` with the cached executable. Required. |
| `--proof --renderer PATH` | Compare and render both takes. Omit both to save just the moving graph. |

Proof runs offline without opening a window. The two RGBA streams use about 2.1 GB of temporary disk space outside the repository; the proof removes them and retains only the graphs, PNG, and metrics. The image is native render evidence at matched sample times, not a 1080p playback or acting review.

## Key one instance

With `sdk/python` and `examples` on `PYTHONPATH`:

```python
from functools import partial

from character_face import paint_courier
from trazempo.face import FaceStyle, apply_face
from trazempo.graph import SceneGraph
from trazempo.rig import profile_character

scene = SceneGraph(1440, 720, duration=2, fps=24)
style = FaceStyle(iris=(44, 79, 65, 255))
portrait = profile_character(paint=partial(paint_courier, style=style))
lead = portrait.instantiate(scene, 'lead')
apply_face(lead, eye=[(0, 1), (0.5, 0), (0.65, 1)],
           gaze=[(0, (0, 0)), (0.8, (1, -0.5))])
```

Use `apply_face` before or after applying a body score. It replaces only the tracks you supply, on the instance you pass. Each track accepts **1–256 `(seconds, value)` pairs** with strictly increasing times from 0 to the scene duration, inclusive. Keys interpolate linearly and hold the nearest endpoint outside the keyed interval. Invalid input or a missing feature binding rejects the whole call before any track changes.

| Control | Range | What it moves |
|---|---|---|
| `eye` | 0 closed, 1 open | Crossfades one profile eye and its closed lid; the iris disappears with the open eye. |
| `brow` | −1 effort, 0 rest, +1 raised | Shifts and tilts the pitched brow. |
| `mouth` | 0 closed, 1 fully open | Scales the aperture and tongue about the lip center. |
| `gaze` | `(x, y)` in [−1, 1] per axis | Offsets the iris inside the eye; +X forward, +Y down. |

For your own portrait, draw a blank silhouette under `roles['head']`, call `paint_profile_features(art, roles['face'], style=...)`, and return its role bindings from the painter. `FaceStyle` provides independent RGBA colors for `sclera`, `iris`, `lid`, `brow`, `mouth`, and `tongue`; changing a palette does not change expression or body timing. The supplied geometry fits the example's +X profile only. It does not add a second eye, turn the head, animate speech, or infer expressions from motion.
