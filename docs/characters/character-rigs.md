# Pose the same profile at different proportions

`trazempo.rig` builds a bent, +X-facing profile as a regular [character definition](character-instances.md). Change dimensions when you build the definition; place it, resolve a role, and key it with the existing [graph SDK](../graph.md). A painter receives the final proportions and attaches art to the solved rig rather than scaling the whole actor.

## Try the courier

With the existing graph validator built, choose a project directory that does not exist:

```sh
PYTHONPATH=sdk/python:examples python3 -B examples/character_rigs.py courier --validator target/debug/examples/validate_graph
```

Short, tall and broad share a coat pattern and a flat floor. Use `--pose guard` with a new directory for a lower hip and raised arms; the feet stay planted. The art reuses the cubic deformation pattern from `anatomy_contours` at the actual link lengths, and the wrist/boot socket convention and boot drawing from `anatomy_contacts`.

## Author a pose

```python
from trazempo.rig import ProfileProportions, profile_character

p = ProfileProportions(torso_length=144, torso_width=119,
                       arm_lengths=(100, 99), leg_lengths=(119, 115))
a = profile_character(p).instantiate(scene, 'courier')  # bare rig; pass paint= for art
scene.set_keyframes(a.root_id, 'y', [(0, floor_y - p.neutral_floor_y, 'hold')])
role = 'arm.near.target'
x, y = p.neutral_targets()[role]
scene.set_keyframes(a.node_id(role), 'x', [(0, x, 'linear'), (0.5, x+15, 'hold')])
# For an ankle, set both tracks with scene.set_leg_targets(node_id, keys).
```

All lengths and targets are unscaled pixels. +Y is down and positive rotation is clockwise. `near`/`far` describes drawing depth, not anatomical right/left. Resolve names with `a.node_id(role)` (missing names raise `ValueError`); do not depend on local graph IDs.

| Roles (`side` = `near` or `far`) | Frame and intent |
| --- | --- |
| `hip`, `torso`, `head`, `face` | `hip` moves inside the instance; `torso` pitches about the hip by default. `head` pivots at the neck, one torso length above the torso origin. `face` is a head-local attachment 32 px above the neck pivot. |
| `arm.{side}.shoulder`, `arm.{side}.target` | Translate the shoulder in torso space. Target X/Y is a **shoulder-local** wrist request, not the palm or the solved result. |
| `arm.{side}.elbow`, `arm.{side}.hand`, `arm.{side}.palm` | The elbow frame follows the lower link. The hand starts at the solved wrist and can rotate independently in shoulder space; the palm marker is `(27, 0)` in hand space. |
| `leg.{side}.target`, `leg.{side}.root`, `leg.{side}.knee` | The ankle request is **instance-local** (relative to the instance root, not the hip). Moving the hip changes the leg solve without changing this request. The root and knee frames follow the upper and lower links respectively. |
| `leg.{side}.boot`, `leg.{side}.heel`, `leg.{side}.toe` | The boot starts at the solved ankle and rotates independently in instance space. Heel and toe are `(-22, 24)` and `(47, 24)` in boot space. |

Treat the elbow, leg root, knee and contact landmarks as read/attach roles. Drive the two IK controllers with translation tracks, not `CharacterInstance.override(pose=...)` rotations. `neutral_targets()` returns a fresh target map. Defaults: torso **152 × 84** (length × width), arms **104/96** (upper/forearm), legs **139/132** (thigh/shin). Neutral has **151°/162°** near/far elbows, **154°** knees and flat soles. Width also sets depth spacing at the shoulders and leg roots. A different proportion set requires a fresh definition; it never stretches a placed instance's entire drawing.

### Attach art and expressions

Pass `paint(template, roles, proportions)` to `profile_character`. Use `parent=roles['head']` for the portrait silhouette and `parent=roles['face']` for feature groups. Return extra role bindings such as `{'face.eye': eye_id, 'face.mouth': mouth_id}` to expose them through `node_id`. For limbs, paint one deformable path under each controller, with upper and forearm coordinates cut to its two lengths. Parent glove and boot art to `hand`/`boot` (both positions follow the native solve, even when the request clamps). See [`examples/character_rigs.py`](../../examples/character_rigs.py) for a complete painter with eye, gaze, brow and mouth roles.

### Limits and proof

The default fixed-length solver clamps elbows to **30–175°** and knees to **25–178°** interior (0° folded, 180° straight). `profile_character(p, arm_stretch=1.25)` deliberately removes elbow limits and permits up to 25% extension beyond straight reach, scaling both links equally; it does not compress them. Knees stay fixed-length and human-limited: native parent-space ankle targets cannot combine with stretch. Always check a requested contact against its solved landmark. This rig does not choose balance, collision avoidance, hand/boot pitch for custom poses, or how to retarget an action. Extreme proportions or folds may require a new garment cut.

Regenerate both PNGs and native metrics in a fresh directory under ignored `target/v07/rig/` (uses the cached Rust library, validator, `graph-frames` and FFmpeg; no viewer window):

```sh
PYTHONPATH=sdk/python:examples timeout 120 python3 -B examples/character_rigs/prove.py target/v07/rig/recheck
```
