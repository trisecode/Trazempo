# Bake an angular swing into a fixed contact

Use `trazempo.pose_blend.FixedArm` to author an arm by angles in free motion, steer it to a target, then release it. The bake returns editable v3 `x` and `y` tracks. It does not add a runtime switch, a new project format, or a Python inverse solver: Rust still places the elbow, wrist, and sockets on every sample.

## Quick path

Configure the authoring arm exactly like its existing graph controller: same shoulder, link lengths, bend, and limits, no stretch. For a `body_template(profile="human")` arm, use `(30, 175)` and the corresponding side's bend. Times are seconds in the scene; wrist coordinates are arm-parent-local pixels (Y down).

```python
from trazempo.pose_blend import FixedArm

arm = FixedArm(lengths=(64, 52), bend="clockwise", joint_limits=(30, 175))
# (seconds, upper heading clockwise from +X, interior elbow angle)
fk = [(0, 105, 142), (1, 18, 125), (2, 18, 125), (3, 97, 150)]
anchor = arm.fk_wrist(18, 125)  # choose it from the matched contact pose
tracks = arm.bake(fk, [(1, anchor)], engage=(0.7, 1), release=(2, 2.3))
for axis, keys in tracks.items():
    scene.set_keyframes(arm_id, axis, keys)
```

`scene` here is a `SceneGraph` at least 3 seconds long; `arm_id` is the matching controller. For a runnable scene and its linear comparison, see [`examples/anatomy_swing.py`](../../examples/anatomy_swing.py). From the repo root, with a built native validator and a new destination:

```sh
PYTHONPATH=sdk/python:examples python3 -B examples/anatomy_swing.py /tmp/my-swing \
  --validator target/debug/examples/validate_graph
```

Add `--direct` to author the same key poses with straight wrist chords instead.

## Timing and limits

| Phase | What the bake does |
|---|---|
| Free swing | Eases the authored angles, wrapping the upper heading along the shortest turn (an exact 180° tie takes the negative turn). Forward projection uses the fixed links and chosen elbow side. |
| Engage / release | Smoothly raises / lowers the contact weight between 0 and 1 and mixes the wrist targets in the common coordinate frame. Match FK to the contact target at the two full-contact boundaries; the fixed bend then also fixes the matching elbow pose. |
| Full contact | One key holds a fixed target. Multiple keys inside the full-contact interval ease between parent-local targets and hold the ends. |

The bake places keys at all source beats and ramp boundaries, with intervening samples no farther apart than `max_step` (default 1/48 s, at most 256 keys per track). Ordinary cubic curves share velocities at their keys; axis extrema and holds use zero axis velocity. Acceleration need not be continuous. Between samples this approximates the angle-defined arc and the ideal weighted trajectory, not an exact FK track. Smaller steps cost more keys; visibly moving or near-limit contacts should be checked at subframes in the native graph. The study's maximum sampled free-FK pose error was 0.032 px, not a general error bound.

Impossible contacts, unmatched switches, and curves that cannot be certified inside the reach annulus raise `ValueError`; targets are never projected onto the limits. The check includes the emitted cubic between keys, with a small inward floating-point guard at both radius limits, so poses exactly on a limit can be rejected. Move the pose inward or change the path/placement rather than assuming a clamp. Editing generated tracks or changing rig geometry invalidates the bake's checks; validate and sample again.

## Integration for T5 and T7

- **T5 — body compensation:** Solve placement/lean/step first. For a stationary world anchor with a moving shoulder parent, express that anchor in the animated parent frame at each authored contact time, then pass those local targets to `bake`. Their interpolation only approximates world locking; measure drift and add beats where needed. If reach fails, adjust the body or end contact sooner. `FixedArm` neither infers a step nor compensates the torso.
- **T7 — isolated studies:** Use matching arm configs for each side, keep the same target at pose-matched boundaries, and bake one contact interval per arm per clip. Attach artwork to native `upper`, `forearm`, and `wrist` sockets as before. Wrist roll, grasp orientation, and feet are separate from these wrist position tracks. Preserve the input beats if you need to rebake after edits.
