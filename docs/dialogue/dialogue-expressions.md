# Act a profile close-up without editing the speech keys

With `sdk/python` and `examples` on `PYTHONPATH`:

```python
from dialogue_reference import build
from trazempo.expressions import expression_edits
from trazempo.face import apply_face

scene, pip = build('short', 2)
apply_face(pip, mouth=[(0, 0), (.5, .8), (.8, .6), (1.2, 0)],
           eye=[(0, 1), (.55, 1), (.65, 0), (.75, 1)],
           gaze=[(0, (0, 0)), (1, (.8, -.2))])
edits = expression_edits(pip, [(0, 'neutral'), (.3, 'neutral'), (.8, 'joy'), (2, 'effort')])
# Save to a new project directory with the native validator:
# scene.save(directory, validator=validator, edits=edits)
```

`trazempo.expressions.EXPRESSIONS` lists `neutral`, `joy`, `sadness`, `anger`,
`surprise`, and `effort`. Supply 1–256 `(seconds, name)` pairs in strictly
increasing order, from zero through the scene duration. Keys ease into the
next pose and hold outside the keyed interval. Repeat a pose at two times
for a flat beat. The presets use `paint_profile_features` artwork. Sadness drops
the back lip corner, anger presses the lip flat, surprise draws an open ring,
and effort lowers and pitches the brow without shrinking the eye to a dot.
The rest lip crossfades independently of the speech aperture, blink opacity,
and iris gaze. Neutral adds no offset or visible artwork.

The API returns the `nodes` list for the existing v3 `graph-edits.json` save
path. For scores that use alternate lips, the API installs one hidden art layer
under the selected profile's features. It doesn't rewrite any existing nodes
or motion. A neutral-only score adds neither artwork nor sidecar entries.
Optionally pass an existing valid `edits=` list to carry those edits forward;
collisions on the same node and channel are rejected rather than overriding a
correction. Recompute a revised expression
from the original edits, not from a sidecar already containing that expression.

## Inspect the local proof

From the repository root, with the cached validator, `graph-frames`, and
FFmpeg installed, choose a fresh output directory:

```sh
umask 077
source target/v08/env.sh
python3 -B examples/dialogue_expressions.py target/v010/expressions/refined-recheck
```

`contact-sheet.png` has Pip, Vela and Oro from top to bottom, and neutral, joy,
sadness, anger, surprise and effort from left to right. Each tile is a crop of
a native 1080p24 frame. The saved `blink/` and `no-blink/` projects run through
all six poses with eased transitions and a separate iris glance. The proof
checks that each neutral exposure is pixel-identical to the reference and
that intermediate transition frames differ from their endpoints.

`metrics.txt` records the back lip drop in sadness, the lip height in anger,
the surprise lip bounds, and effort's visible eye area against neutral.
The proof also compares the paired takes at every frame. Only the upper face
changes during the blink. At fully closed-eye frames 7–9 the two mouths match
pixel for pixel, and the tongue area changes on every frame as the authored
aperture closes. This is a visual articulation check using a hand-keyed
aperture score, not audio or phoneme-sync evidence.
