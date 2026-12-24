# Frame a v3 scene with `Camera2D`

Author camera tracks in Python and save with the usual Rust graph validator. Rust samples the same editable group tracks for preview and export; no matrices are baked into frames.

```python
from trazempo.camera import Camera2D
from trazempo.graph import SceneGraph

scene = SceneGraph(320, 180, duration=2, fps=24)
world = scene.group("world")  # Parent scenery and actors here.
scene.group("hud", order=1)   # Parent screen overlays here.

camera = Camera2D(
    screen_anchor=[(0, (160, 90), "hold")],
    focus=[(0, (120, 90), "ease_in_out"), (2, (200, 90), "hold")],
    zoom=[(0, 1, "linear"), (2, 1.5, "hold")],
    angle=[(0, 0, "linear"), (2, 8, "hold")],
)
view = camera.apply(scene, camera_id="shot", roots=[world])
view.save("new-project", validator="target/debug/examples/validate_graph")
```

Each track takes `(seconds, value, outgoing_curve)` keys. One key holds a constant. Omit any track to use its neutral value: `(0, 0)` for anchor and focus, `1` for zoom, and `0°` for angle. Omit the camera entirely or use `Camera2D()` for the same projection.

## Transform and editing

`screen = screen_anchor + zoom × R(-angle) × (world - focus)`. A positive camera angle is clockwise, so the world rotates counterclockwise. `focus` maps to `screen_anchor` at every sample.

| Group ID | Native tracks | Meaning |
| --- | --- | --- |
| `shot--anchor` | `x`, `y` | Screen-space position in pixels |
| `shot--lens` | `scale`, `rotation` | Uniform zoom and negative camera angle, around the origin |
| `shot--focus` | `x`, `y` | Negative world-space focus in pixels |

Applied in child-to-parent order, the groups give `T(anchor) × R(-angle) × S(zoom) × T(-focus)`. Reuse `camera_id` to keep the three IDs stable across generations. Existing node IDs and descendants are unchanged, so existing sidecar edits still target the same nodes. Use `save(..., edits_from=...)` to carry those edits.

## Root selection and limits

- `apply` returns a detached `SceneGraph`. With no `roots`, it wraps all roots. With `roots`, pass distinct top-level IDs forming one contiguous block in the original draw order; the sequence order does not matter. Roots outside that block stay in screen space. A single subtree cannot preserve interleaving with unwrapped roots. On an order tie with the new group ID, the copy may renumber top-level orders to preserve the original painter order.
- `camera_id` takes 1–56 ASCII letters, digits, underscores, or hyphens. The three generated IDs must be unused. The native node and file-size limits still apply.
- Each supplied track takes 1–256 strictly increasing times within the scene duration and uses the [native curves](../graph.md#node-motion). Anchor and focus coordinates are in ±10,000 pixels, angle keys are in ±3,600°, and zoom keys are in `(0, 10000]`. Native scale interpolation clamps negative overshoot to zero; avoid overshooting zoom curves if the shot must stay visible.
