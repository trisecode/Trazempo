# Door interaction · v0.11

`trazempo.doors.open_door` opens the reference door on its hinge while one
hand follows the handle. It pairs with [the reference stage](../objects-v011.md),
which paints `door` hinged at (300, 980) with the handle 130 px from the
hinge and 420 px up.

## How the arc is authored

The door root already carries its world position in `x/y` hold keys, so the
group origin *is* the hinge. `open_door` keys one extra `rotation` track on
that same node and nothing else on the door:

```python
from trazempo.doors import open_door

plan = open_door(scene, actor, door, proportions,
                 times={'reach': 0.4, 'contact': 0.8, 'open': 1.0,
                        'release': 2.2, 'end': 2.8},
                 angle=-12.0)
```

- `angle` is signed: negative swings the leaf away from a body standing on
  the handle side (the reference take), positive swings it toward and past.
  Zero and a half turn are rejected.
- Between `open` and `release` the rotation ramps linearly through every
  frame of the scene, so the handle traces the exact circle
  `hinge + R(angle) * (radius, -height)` with no chord shortcuts.
- Before `open` and after `release` the rotation holds, and the release key
  holds again: seeking anywhere in the take leaves the leaf resting at the
  final angle, and the wrist path is piecewise linear over the same
  frame-aligned keys, so reverse seeks are stateless and contact stays exact.

The wrist target (`arm.<side>.target`) is keyed to that handle path converted
to shoulder-local instance units through the actor root placement and scale,
the same conversion `pick_and_place` uses; targets passed to the native arm
solver stay shoulder-local. The hand poses come from the shared presets in
`trazempo.props`: open before contact, grip at `contact`, release at
`release`. The returned `{'wrist': ..., 'door': ...}` plan holds the world
path and rotation keys for tests and review.

## Timing rules

`times` must contain exactly `reach, contact, open, release, end`, strictly
increasing and within the scene; `open_door` raises `ValueError` otherwise.
The door does not move before `open`, and the wrist holds at the neutral
target before `reach` and again from `end`, mirroring the pick-carry-place
phase structure.

## Reach and clearance

`open_door` keys whatever arc it is given; it is the caller's job to stage a
reachable opening. `sdk/python/tests/test_doors.py` proves the contract for
all three bodies (Pip, Vela, Oro): every sampled wrist key stays inside the
arm reach `sum(arm_lengths)` (world) and outside the elbow-fold radius, with
the contact frame exactly on the handle rest point.

For clearance, `actor_bbox(scene, actor, proportions)` returns a standing
silhouette envelope (authoring proxy, not a render measure) and
`leaf_margin(door, angle, box)` returns the smallest signed distance in
pixels between the fully opened leaf and that box — negative means overlap.
The reference take keeps about 15 px of margin for Vela at −12°.

## Rendering the reference take

```bash
umask 077
source target/v08/env.sh
python3 -B examples/objects_door.py target/v011/door
```

The bundle refuses to overwrite an existing directory. It writes one
editable project plus a six-moment contact sheet (rest, contact, grip,
swing, full open, released) and prints the worst reach usage, the contact
error over the sampled swing frames (0.000 px — the wrist is keyed on the
same keys as the rotation) and the leaf margin at the final angle.
