# Limit elbow and knee motion without stretching

Use joint limits to keep a fixed-length two-link limb in a chosen angle range. Limits are opt-in: old graphs and elastic arms need no changes. A graph that uses limits needs a native validator and renderer that support `arm.joint_limits`.

## Start with a character profile

```python
from trazempo.body import body_template
from trazempo.graph import SceneGraph

rig = body_template(
    profile="human",
    leg_lengths=(25, 20),
    elbow_limits=(40, 170),  # Override the elbow range; keep the knee default.
)
scene = SceneGraph(160, 120, duration=1, fps=24)
actor = scene.instantiate(rig, "lead")
```

| Joint | `profile="human"` default | Override (applies on both sides) |
| --- | --- | --- |
| Elbow | `(30, 175)` | `elbow_limits=(min, max)` |
| Knee | `(25, 178)` | `knee_limits=(min, max)` |

These are artistic starting points, **not medical or anatomical limits**. Adjust them for the character and shot. An explicit `knee_limits` pair requires `leg_lengths`; without legs, `profile="human"` limits only the elbows. Leave the profile off to apply only explicitly supplied limits, or leave all three arguments off for the historical rig. The profile writes ordinary limits into each controller, not a profile name into the graph.

For one limb, pass a pair to `SceneGraph.arm(...)`, `SceneGraph.leg(...)`, or the corresponding `Template` method. For example, `rig.leg("lead_leg", parent="hip", hip_offset=(2, 3), lengths=(25, 20), bend="clockwise", joint_limits=(20, 175))`. Author wrist targets through X/Y keyframes and ankle targets with `set_leg_targets` as before.

## Version-3 graph contract

Put the pair **inside** the JSON `arm` object, whether the controller drives an arm or a parent-space leg. In Rust, read the pair with `Node::joint_limits()`.

```json
{
  "id": "arm",
  "parent": null,
  "order": 0,
  "arm": {
    "shoulder": [0, 0],
    "lengths": [22, 18],
    "bend": "clockwise",
    "joint_limits": [30, 175]
  },
  "motion": {"x": [[0, 25, "hold"]], "y": [[0, 0, "hold"]]}
}
```

- Use exactly two finite numbers with `0 <= min < max <= 180`. They are inclusive bounds on the **interior** angle in degrees: `0°` is folded back, `180°` is straight. This is the opposite convention to `deform.bend.angles`, which starts at `0°` when straight.
- Omit the field for historical reach. Python `joint_limits=None` omits it; raw JSON `null`, strings, and booleans are not valid pairs or bounds.
- Keep `max_stretch` absent or `1` on an arm with limits. A cap above `1` is incompatible with limits. A [parent-space leg](body-controls.md#plant-a-two-link-leg-in-a-v3-graph) still uses `"parent_space_target": true` beside `arm` and does not allow `max_stretch` at all.

## Check a pose at and beyond the limits

The native solver restricts fixed-length reach: a target closer than the minimum angle permits clamps outward; one farther than the maximum angle permits clamps inward. The configured `bend` still chooses the side. The requested target stays where authored; wrist and ankle sockets follow the **solved** endpoint.

To check a pose, keep the target on one ray and move it toward and away from the base. The solved endpoint should track the request between the boundaries and stop at the nearest boundary outside them. Check `ArmSample::is_reachable()` on the sample returned by `Graph::sample_arm(...)` to flag an unreachable target rather than treating the clamped socket as a successful contact.

See [arm controls](arm-controls.md) for sockets and [body controls](body-controls.md) for the hip and foot layout.
