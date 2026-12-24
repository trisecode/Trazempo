# Animate a reusable two-link arm from Python

Animate one wrist target instead of keyframing two joint rotations. Both `Template` and `SceneGraph` can create an arm with `arm(...)` and attach its direct children with `set_socket(...)`. Rust solves the pose; Python saves the same version-3 graph without migrating older projects.

## Build and reuse an arm

Run with `PYTHONPATH=sdk/python` from the repository root and a built [`validate_graph`](../graph.md#author-from-python). Save to a directory that does not yet exist.

```python
from trazempo.graph import SceneGraph, Template, ellipse, line, stroke

actor = Template()
arm = actor.arm("arm", shoulder=(24, 40), lengths=(22, 18), bend="clockwise")
ink = stroke((28, 40, 62, 255), 4)
for socket, length in [("upper", 22), ("forearm", 18)]:
    segment = actor.shape(socket, line((0, 0), (length, 0), stroke=ink), parent=arm)
    actor.set_socket(segment, socket)
hand = actor.group("hand", parent=arm)
actor.set_socket(hand, "wrist")
actor.shape("glove", ellipse((-4, -4), (8, 8), fill=(28, 40, 62, 255)), parent=hand)
actor.set_keyframes(arm, "x", [(0, 48, "linear"), (2, 55, "hold")])
actor.set_keyframes(arm, "y", [(0, 36, "hold")])

scene = SceneGraph(160, 96, duration=2, fps=24)
scene.instantiate(actor, "left")
right = scene.instantiate(actor, "right")
scene.set_keyframes("right", "x", [(0, 80, "hold")])  # Move the whole instance.
scene.set_keyframes(right["arm"], "y", [(0, 53, "hold")])  # Aim only this arm.
scene.save("arms", validator="target/debug/examples/validate_graph")
```

- `arm(id, *, shoulder, lengths, bend, parent=None, order=0, max_stretch=None)` returns the ID of a shapeless group with an origin pivot. Use `(upper, forearm)` lengths and `"clockwise"` or `"counterclockwise"` bend. **X/Y are absolute target coordinates in the controller's parent frame**, not offsets from the shoulder. Arm tracks support X, Y, and opacity, not rotation or scale.
- `set_socket(child_id, socket)` accepts `"upper"`, `"forearm"`, or `"wrist"` on a direct child. Draw segments along local +X; the wrist socket stays level in the arm's parent frame. Socketed children follow the solved joints, even if the requested target is out of reach. Regular children follow the requested target instead.
- `save` validates the geometry, socket relationships, and tracks before publishing. For limits and coordinate details, see the [wire format](../graph.md#two-link-arm-controls).

## Bend a continuous sleeve

Use `set_deform` instead of `set_socket` when one path spans several joints. Add this to the template above **before** instantiating it, or use the same methods on a `SceneGraph`:

```python
from trazempo.graph import path

relaxed = [
    {"op": "move_to", "to": [0, -5]},
    {"op": "cubic_to", "control1": [-12, -5], "control2": [12, -5], "to": [0, -4]},
]
folded = [
    {"op": "move_to", "to": [0, -5]},
    {"op": "cubic_to", "control1": [-8, -9], "control2": [8, -3], "to": [0, -4]},
]
sleeve = actor.shape("sleeve", path(relaxed, stroke=ink), parent=arm)
actor.set_deform(sleeve, ("upper", "forearm", "forearm", "wrist"),
                 bend_angles=(20, 120), bend_commands=folded)
```

- **Anchor each point.** Use `"upper"`, `"forearm"`, or `"wrist"` in command order, with controls before the endpoint. A cubic contributes `control1`, `control2`, then `to`; `close` contributes no points. Coordinates are local to the selected joint frame.
- **Optionally add a second pose.** Pass both `bend_angles=(start, end)` and `bend_commands`, with `0 <= start < end <= 180` and the same command operations in the same order as the base path. Rust interpolates points between the two poses using the solved bend angle (0° straight, 180° folded) and holds the nearest pose outside that range. Call `set_deform(sleeve, anchors)` without either keyword to follow the joints using only the base path, replacing any previous bend pose.
- **Save to validate.** As with sockets, Rust checks the arm relationship and [deformation rules](../graph.md#arm-driven-paths) on save. Each template instance copies the deformation and can override it independently.

## Stretch a cartoon limb without scaling the glove

1. Create the controller with `actor.arm("arm", shoulder=(24, 40), lengths=(22, 18), bend="clockwise", max_stretch=1.6)`. Leave the option off (or pass `None`) for fixed lengths. `1` also means fixed; the largest cap is `8`.
2. Use the continuous sleeve above **instead of** the two socketed lines. Its start and end use `"upper"` and `"wrist"` with X = 0, so they follow the shoulder and glove. Controls in the `"upper"` and `"forearm"` frames use rest-length X offsets; those offsets alone stretch as needed. The sleeve keeps its transverse offsets and stroke width.
3. Keep the glove in the `"wrist"` socket. It follows the solved tip at its authored size even after the target exceeds the cap. Animate the target or edit its X/Y tracks; the anchors and wrist are sampled together at the new pose.

## Keep a manual correction when regenerating

Target corrections are `x`/`y` delta tracks on the controller's stable ID (for example, `left--arm`). Regenerate with the same namespace and local ID, then call `scene.save("arms-retimed", validator=..., edits_from="arms")` using your validator path. Authored keys stay in seconds; the copied sidecar keeps its exact bytes and normalized timing, so a delta at `0.5` still lands halfway through the new duration.
