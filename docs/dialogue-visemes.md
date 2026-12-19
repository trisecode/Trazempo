# Key Spanish mouth shapes on a profile actor

`trazempo.visemes.VISEMES` gives the stable, case-sensitive keys in sheet order:

| Key | Drawing |
| --- | --- |
| `rest` | Original expression lip; no speech artwork |
| `MBP` | Sealed lips for /m/, /b/, /p/ |
| `F` | Upper incisors touching the lower lip |
| `A` | Open cavity with a top tooth shelf and low tongue |
| `EI` | Wide, shallow opening with a visible tooth strip |
| `O` | Rounded opening with a low glimpse of tongue |
| `U` | Smaller, more forward rounded lips |
| `L` | Tongue tip raised toward the upper teeth |

```python
from dialogue_reference import build
from trazempo.expressions import expression_edits
from trazempo.visemes import apply_visemes

scene, actor = build('tall', 2)  # Vela; actor ID and viseme profile are independent.
edits = expression_edits(actor, [(0, 'joy'), (1, 'surprise')])
apply_visemes(actor, [(0, 'rest'), (.25, 'MBP'), (.4, 'A'), (1, 'rest')],
              profile='vela')
# scene.save(directory, validator=validator, edits=edits)
```

Choose `pip`, `vela`, or `oro` to match the cast's profile painter. Supply 1–256
`(seconds, name)` pairs with finite, strictly increasing times between zero
and the scene duration, inclusive. Each shape holds until the next key; the
nearest key holds outside the keyed interval. Add `rest` at the start and end
if the first or last speech shape should not extend to the scene boundary.
The API does not map text to keys, infer timing, or move the jaw silhouette.

Prepare [expression edits](dialogue-expressions.md) **before** applying visemes
and pass the same sidecar entries unchanged when saving. Speech hides the
resting lip layer and supersedes the old aperture track, without removing
its authored motion. `rest` restores the T2 lip while the old aperture stays
hidden on viseme-scored takes. Blink, brow and gaze stay independent.
A rest-only score on an untouched graph changes nothing. Reapplying the
same profile replaces its score without adding nodes; a rest-only replacement
restores the old aperture as well. To change the expression score, regenerate
from the original portrait, then apply its new expression edits and visemes.

## Local proof

From the repository root with the cached validator, `graph-frames`, and FFmpeg:

```sh
umask 077
source target/v08/env.sh
python3 -B target/v010/visemes/prove.py target/v010/visemes/recheck
```

Use a fresh child directory name for each run. The ignored output contains
editable 1080p24 Pip, Vela and Oro projects, a 3×8 `contact-sheet.png` (one actor
per row), and `slow-motion.mp4` (actors side by side, quarter-speed, with a
blink during speech and a return to the surprise expression). `metrics.txt`
checks the mouth exposures against native neutral, expression, and blank-skin
renders, including tooth and tongue visibility and clearance from the jaw and
beard. The silent study demonstrates shape and isolation, not audio sync.
