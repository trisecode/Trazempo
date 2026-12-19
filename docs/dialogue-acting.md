# Smooth dialogue acting (S6)

```python
from trazempo.articulation import apply_articulation

# Author T2 expression edits first, then save with those same edits.
apply_articulation(actor, dialogue, audio, profile='pip')
```

The opt-in API uses the actor's T4 visible marks on the 48 kHz timeline.
Clips must fit the scene and not overlap **for one actor**. Unmarked starts,
clip ends and gaps return to expression; trimmed-out marks are not inferred.
Feed it T5's `rest` marks for silence. `rest` and `MBP` hold exactly, including
sub-frame marks; a sub-frame hold is not guaranteed a visible exposure.
Between open T3 shapes, eased opacity blending starts up to 62.5 ms before a
vowel (31.25 ms for F/L), capped at half the preceding span. It never starts
inside a closure or rest. Repeated shapes merge; an open-mouth `X → Y → X`
reversal shorter than one 24 fps frame (2,000 samples) is suppressed, but a
new target is not. This blends painted shapes rather than morphing geometry.
T3's 256-key limit applies to the expanded score. Audio and dialogue records,
expression edits, blink and gaze are unchanged; discrete `apply_visemes`
remains available.

## Local proof and T9 reuse

```sh
umask 077; source target/v08/env.sh
PYTHONPATH=sdk/python python3 -B -m examples.dialogue_acting target/v010/acting/proof
```

Choose a fresh output name. `examples.dialogue_acting.build_take` returns the
scene, T2 edits, audio timeline and T4 score for either `eager` (joy) or
`determined` (effort), using the **same line and voice clip** per performer.
Correction is opt-in (`corrected=True`): `human-corrections.json` records the
three separately authored `empieza` start/release pairs by T4 ID and expected
proposal sample. It neither retimes audio nor rewrites T5. The proof stores
nine editable projects with voice audio and a detached `dialogue.json` each.
The 5×6 contact sheet shows the first visible hold of each closure, then the
inter-sentence pause; rows are both intentions for Pip, Vela and Oro in order.

`metrics.txt` compares every marker to the same hand-marked sample. Source
uses the T5 midpoint of the same word's unique MBP hold. Native uses the
midpoint of the first and last full MBP exposures at 24 fps. Every exposure
is checked against separate native T3-closure and T2-rest mouth controls,
including all declared silent frames. Both corrected intentions agree:

| Measurement | Automatic within ±1 frame / max error | Corrected within ±1 frame / max error |
| --- | ---: | ---: |
| Source hold midpoint | 9/12 / 2.040 frames | 12/12 / 0.480 frames |
| Visible hold midpoint | 9/12 / 2.060 frames | 12/12 / 0.640 frames |

These fixture checks measure rendered closures against acoustic estimates,
not general aligner accuracy or the final audiovisual exports of T9.
