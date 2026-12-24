# Weight and two-hand carry · v0.11

`trazempo.weight` shows effort: the same box carried by both hands with a
light or heavy profile. It pairs with [the reference stage](../objects-v011.md)
and reuses the shared-path discipline of
[`pick_and_place`](../objects-v011.md): both wrists are keyed to the two box
grips over one world path, so contact is continuous at every phase boundary
by construction.

## Profiles

`carry_profile(weight)` returns a `CarryProfile` for `'light'` or `'heavy'`:

| field | light | heavy | meaning |
|---|---|---|---|
| `anticipation` | 0.04 s | 0.22 s | grips hold while the torso coils toward the load |
| `lift_scale` | 1.0 | 1.6 | stretches the authored lift window: heavy reaches the apex later |
| `lean` | 4° | 14° | torso pitch toward the load during the carry |
| `knee_bend` | 0.08 | 0.18 | hip sink as a fraction of the summed leg lengths |
| `brake` | 0.10 | 0.30 | fraction of the final descent that decelerates through an eased settle |

Heavy differs measurably in every field: slower lift, more lean, deeper
knees, earlier and longer braking.

## Authoring a carry

```python
from trazempo.weight import apply_two_hand_carry

plan = apply_two_hand_carry(scene, actor, box, proportions,
                            times={'reach': 0.4, 'grip': 0.8, 'lift': 1.2,
                                   'place': 2.0, 'release': 2.4, 'end': 3.0},
                            rest=(1270.0, 600.0), place=(1280.0, 600.0),
                            lift=60.0, weight='heavy')
```

- The near arm takes the `right` grip, the far arm the `left` grip; both
  targets key the same beats as the prop root, so the box never tears away
  from either hand and reverse seeks stay stateless.
- `rest` and `place` are box-root world positions; `lift` is the apex height
  in pixels. Both targets must stay inside the elbow envelope (limits
  30..175°) for the whole take — stage the box centre inside both arms'
  reach and the validator rejects nothing; the tests pin three bodies.
- The torso leans and the head counter-pitches on the same beats; the hips
  sink with `knee_bend` only during the braked descent, so both leg targets
  hold their neutral ankles and the feet stay planted while the knees flex.
- Hand poses come from the shared presets in `trazempo.props`: open before
  the grip, grip at `grip`, release at `release`.
- The returned plan holds `profile`, derived `beats` (grip, anticipation,
  apex, place, settle, release, end) and the shared `root_path` for tests.

`times` must strictly increase and leave room for the derived beats: the
profile needs `grip < anticipation < apex < place` and
`place < settle < release`, otherwise `apply_two_hand_carry` raises
`ValueError`, as do an unknown weight, a prop without both grips and a
non-positive lift.

## Rendering the comparison

`examples/objects_weight.py target/v011/weight` writes two editable projects
(one per weight) and a side-by-side contact sheet: rows read light | heavy
at the same moment, so the later lift, the lower mid-carry box and the
deeper lean of the heavy take are directly comparable. The bundle refuses to
overwrite an existing directory. Run with
`source target/v08/env.sh` then `python3 -B examples/objects_weight.py <new-dir>`.

`sdk/python/tests/test_weight.py` checks contact continuity at every beat
for both grips and both weights, planted feet with a sinking hips track,
light-vs-heavy parameter and key differences, the elbow envelope for three
bodies, reverse seeks and the rejection of bad plans.
