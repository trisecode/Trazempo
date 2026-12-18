# Animate a hip-led turn with reusable body controls

Build a blank rig with `trazempo.body.body_template()`, add your art, then instantiate it for each character. Rust evaluates the ordinary v3 graph, including the two-link arms. Existing projects need no migration.

## Try a staggered turn

Run from the repository root with `PYTHONPATH=sdk/python` and a built [`validate_graph`](graph.md#author-from-python). This writes a new `body-turn` directory; the second character holds the rest pose.

```python
from trazempo.body import body_template
from trazempo.graph import SceneGraph, ellipse, line, stroke

rig = body_template()
ink = (28, 40, 62, 255)
pen = stroke(ink, 3)
rig.shape("spine", line((0, 24), (0, -18), stroke=pen), parent="torso")
rig.shape("collar", line((-14, -18), (14, -18), stroke=pen), parent="torso")
for side, x in [("left", -8), ("right", 8)]:
    rig.shape(f"{side}_leg", line((0, 0), (x, 18), stroke=pen), parent="hip")
    arm = f"{side}_arm"
    for socket, length in [("upper", 22), ("forearm", 18)]:
        segment = rig.shape(f"{side}_{socket}", line((0, 0), (length, 0), stroke=pen),
                            parent=arm)
        rig.set_socket(segment, socket)
    rig.shape(f"{side}_hand", ellipse((-3, -3), (6, 6), fill=ink), parent=f"{side}_wrist")

scene = SceneGraph(240, 144, duration=1, fps=24)
lead = scene.instantiate(rig, "lead")
scene.instantiate(rig, "echo")
for namespace, x in [("lead", 75), ("echo", 175)]:
    scene.set_keyframes(namespace, "x", [(0, x, "hold")])
    scene.set_keyframes(namespace, "y", [(0, 90, "hold")])

scene.set_keyframes(lead["hip"], "rotation", [(0, 0, "linear"), (.25, 18, "hold")])
scene.set_keyframes(lead["torso"], "rotation", [(.25, 0, "linear"), (.5, 22, "hold")])
scene.set_keyframes(lead["right_shoulder"], "rotation", [(.375, 0, "linear"), (.625, 12, "hold")])
scene.set_keyframes(lead["right_arm"], "x", [(.625, 0, "linear"), (.875, 24, "hold")])
scene.save("body-turn", validator="target/debug/examples/validate_graph")
```

The hip starts the turn and carries the legs; the torso and shoulder follow. After they settle, the right arm finishes by moving its wrist target. These legs follow the hip; they are not planted with IK.

## Where to attach or edit

| Local ID | Use |
| --- | --- |
| `hip` | Root body motion and lower-body attachments. Use the instance wrapper (`lead`) for stage placement. |
| `torso`, `left_shoulder`, `right_shoulder` | Parent-local upper-body motion. Set rest locations with `torso_offset`, `left_shoulder_offset`, and `right_shoulder_offset` in pixels; each group rotates about its own origin. |
| `left_arm`, `right_arm` | Animate absolute X/Y wrist targets in the corresponding shoulder frame. `arm_lengths=(upper, forearm)` sets both fixed-length arms; at rest the target is below the shoulder by the longer length. |
| `left_wrist`, `right_wrist` | Attach hands or held props to the **solved** wrist. For sleeves or segments, use the [arm sockets](arm-controls.md). |

`instantiate` returns the stable IDs (`lead["hip"]` is `lead--hip`). Use those IDs for per-character keys or additive [manual corrections](graph.md#graph-editsjson-manual-corrections), and retain the same namespace and local IDs when regenerating with `save(..., edits_from=...)`.
