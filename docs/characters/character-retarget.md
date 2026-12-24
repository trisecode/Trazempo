# Retarget one motion score to three profiles

Pass the same [`MotionScore`](character-motion.md) to every character. Retargeting uses the existing compiler to resize step travel, hip height and squat depth for the legs, and wrist reach for the arms and shoulder frame. It keeps the beat, support, flight and punch-contact times. The painted short, tall and broad profiles reuse **one score and seven action definitions, with zero per-character curve overrides** (21 action uses).

## Apply to an instance

```python
from trazempo.graph import SceneGraph
from trazempo.motions import MotionScore
from trazempo.retarget import retarget_motion
from trazempo.rig import ProfileProportions, profile_character

score = MotionScore().repeat('walk', 2).retime('run', 36/24)
p = ProfileProportions(111, 78, (76, 71), (96, 92))
scene = SceneGraph(1440, 720, duration=score.duration, fps=24)
actor = profile_character(p).instantiate(scene, 'courier')
result = retarget_motion(score, p, origin_x=180, floor_y=625)
result.apply(actor)  # Raises before changing the scene if the pose needs adjustment.
```

Supply `profile_character(p, paint=my_painter)` for artwork. Retargeting only replaces body channels; painter-defined face roles, instance overrides on other channels, and other instances stay independent. The result contains editable v3 tracks. Apply with `start=` when moving the score later in the scene.

| If you need… | Use… |
|---|---|
| Proportional reach | Omit `fist_target`. Each body's native wrist aim follows its own proportions. |
| A fixed contact | Pass `fist_target=(x, y)` in unscaled **instance** pixels. This offset only edits the existing near wrist X/Y curves during punch and recovery; it does not move the feet or change timing. The contact is at the wrist socket, not the painted knuckles. |
| A pose diagnostic | Inspect `result.issues` for the controller, time, requested distance and allowed range. `result.apply()` rejects any issue; the target is neither clamped nor silently replaced. Revise the target or staging and rebake. |
| Reuse accounting | Inspect `result.reused_actions` and `result.overrides` (changed `(action, role, channel)` triples). Proportional compilation alone is not a curve override. Use `result.apply()`, not `result.motion.apply()`, to enforce the pose check. |

The preflight tests the fixed-length human joint envelope along the authored linear target segments. It does not solve center of mass, collisions or painter geometry. When checking `result.motion.contacts`, transform the points through any parent and add the `start` offset to the times; the example leaves the instance untransformed so instance points equal world points.

## Build and verify headlessly

From the repository root with the Python SDK, prebuilt validator and renderer, a cached `trazempo_pose` library and FFmpeg:

```sh
PYTHONPATH=sdk/python:examples python3 -B examples/character_retarget.py \
  target/v07/retarget/short --body short --validator target/debug/examples/validate_graph
PYTHONPATH=sdk/python:examples python3 -B examples/character_retarget/prove.py \
  target/v07/retarget/recheck
```

Choose a new output directory; omit it from `prove.py` to run native checks without rendering. Use `--rlib PATH` if the newest cached library does not match the local Rust compiler. The proof does not fetch dependencies or open a window.

Read `contacts.png` top to bottom (short, tall, broad) and left to right (walk, run, brake, squat, rise, punch, recover). All rows use the same 206 frames at 24 fps, with two walk cycles and a lengthened run. `metrics.txt` records native heel/toe/wrist error, clamps, reverse seeks, joins and separate wrist excursions for extension and return. The saved graphs and contact manifests can be checked independently. The 1 px criterion is a sampled world-contact check, not continuous collision detection or approval of acting. Normal/slow 1080p24 playback and artistic review belong to the [final comparison](../characters-v07.md).
