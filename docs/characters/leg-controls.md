# Plant a foot while the hip moves

Pass `leg_lengths=(thigh, shin)` to `body_template()` to add two fixed-length legs. Key each leg's ankle target in the hip parent's coordinates. A held target keeps that foot planted while the hip shifts, so long as the target stays in reach.

## Try a step at 1080p24

Run this from the repository root with `PYTHONPATH=sdk/python` and a prebuilt [`validate_graph`](../graph.md#author-from-python). It writes a new `leg-step` project; change the output path to use another directory.

```python
from trazempo.body import body_template
from trazempo.graph import SceneGraph, line, rect, stroke

lengths = (65, 60)
rig = body_template(leg_lengths=lengths, left_leg_offset=(-14, 0), right_leg_offset=(14, 0))
pen = stroke((40, 55, 70, 255), 7)
rig.shape("pelvis", rect((-19, -7), (38, 14), fill=(37, 157, 85, 255)), parent="hip")
for side, color in [("left", (26, 130, 210, 255)), ("right", (222, 64, 81, 255))]:
    leg = f"{side}_leg"
    for socket, length in zip(("upper", "forearm"), lengths):
        segment = rig.shape(f"{side}_{socket}", line((0, 0), (length, 0), stroke=pen),
                            parent=leg, order=-1)
        rig.set_socket(segment, socket)
    rig.shape(f"{side}_foot", rect((-8, -4), (16, 8), fill=color), parent=f"{side}_ankle")

scene = SceneGraph(1920, 1080, duration=1, fps=24)
lead = scene.instantiate(rig, "lead")
scene.set_keyframes("lead", "x", [(0, 960, "hold")])
scene.set_keyframes("lead", "y", [(0, 540, "hold")])
scene.set_keyframes(lead["hip"], "x", [(0, -12, "linear"), (18 / 24, 20, "hold")])
scene.set_keyframes(lead["hip"], "rotation", [(0, -8, "linear"), (18 / 24, 12, "hold")])

# Left foot supports the weight; right foot lifts, travels, and plants again.
scene.set_leg_targets(lead["left_leg"], [(0, (-35, 105), "hold")])
scene.set_leg_targets(lead["right_leg"], [
    (0, (34, 105), "hold"),
    (5 / 24, (34, 105), "linear"),
    (11 / 24, (58, 75), "linear"),
    (17 / 24, (80, 105), "hold"),
])
scene.save("leg-step", validator="target/debug/examples/validate_graph")
```

The left ankle stays at `(925, 645)` on screen. The right ankle leaves `(994, 645)`, lifts to `(1018, 615)` at frame 11, and stays at `(1040, 645)` from frame 17. To render without a window, run `apps/viewer/target/debug/graph-frames leg-step > leg-step.rgba` with the prebuilt viewer utility. It writes 24 tightly packed RGBA8 frames, not a video container.

## Place, key, and edit legs

| Use | API and coordinate space |
| --- | --- |
| Add both legs | `body_template(leg_lengths=(thigh, shin), left_leg_offset=(-8, 0), right_leg_offset=(8, 0))`. Offsets are hip-local. The left knee bends counterclockwise; the right bends clockwise. The neutral rest target is below each offset by the longer link length. Omit `leg_lengths` for the original arm-only rig. |
| Add one custom leg | `scene.leg("leg", parent=hip_id, hip_offset=(x, y), lengths=(thigh, shin), bend="clockwise", order=0)` also works on a `Template`. Place its ankle with `set_leg_targets`; a custom leg starts with both target coordinates at zero. |
| Key the requested ankle | `scene.set_leg_targets(leg_id, [(seconds, (x, y), outgoing_curve), ...])` replaces both tracks together and uses one curve per key. Use `set_keyframes(leg_id, "x", ...)` or `"y"` for different timing. X/Y are absolute in **plant space**: the hip parent's frame, or the scene if the hip is a root. In a body instance this is the instance wrapper (`lead` above). |
| Attach art | On direct controller children, `set_socket` uses `upper` for thigh and `forearm` for shin (local +X along each link). `wrist` sits at the **solved ankle**, level in plant space. The built-in `left_ankle` and `right_ankle` groups already use that socket. |
| Carry a correction | Use `instantiate`'s returned IDs for [manual edits](../graph.md#graph-editsjson-manual-corrections). Hip motion and edits move the leg origin at the hip without moving the target. Leg X/Y deltas use plant space, and their sidecar times are normalized. Pass `edits_from=old_project` to keep the sidecar when regenerating. |

Plant space is not necessarily screen space. Move or rotate the instance wrapper and both feet follow it. To plant against the stage, keep that wrapper still during contact or convert stage targets through its inverse world transform. Apply rotation and scale to the hip, not the leg controller. Hip scale affects the offset position but not link lengths; zero hip scale prevents sampling.

## Recognize an out-of-reach target

The hip joint-to-target distance must lie between `abs(thigh - shin)` and `thigh + shin` for a fixed-length leg. Outside that range Rust clamps the solved ankle to the nearest reachable point without stretching, so the foot can drift even with a held request. The controller origin stays at the request; attach feet to the `wrist` socket, not the unsocketed controller origin.

`validate_graph` checks the project format and constraints, not reach at each frame. To flag reach in a native sampler, call `Graph::sample_arm(leg_id, seconds)` and test `ArmSample::is_reachable()`; its target and solved joints are both in plant space. The Python SDK authors tracks but does not sample or report reach itself. See [the v3 plant-space rules](body-controls.md#plant-a-two-link-leg-in-a-v3-graph) for native constraints.
