# Follow an actor and cut on an exact frame

Use `follow_camera` when you already have one world-space position per exposure. It returns a normal [`Camera2D`](camera-controls.md); the follow calculation happens once in Python, and Rust samples the resulting tracks without any playback history.

```python
from trazempo.camera_follow import follow_camera

# scene: a 1920 × 1080, 24 fps SceneGraph; positions: 206 world-space hip positions.
zoom = [1.25] * 179 + [1.6] * 27
camera = follow_camera(positions, fps=scene.fps, viewport=(scene.width, scene.height),
                       bounds=(0, 0, 1920, 1080), lead=140, smoothing=0.25,
                       cuts=[179], zoom=zoom)
view = camera.apply(scene)
```

Use the destination scene's FPS and canvas size. The samples start at frame 0; a 206-frame take at 24 fps ends with exposure `205 / 24`. Pass `roots` to `apply` to leave separately authored overlays in screen space. The original scene and actor tracks are unchanged.

| Control | What it does |
| --- | --- |
| `lead` | Adds horizontal room in the last direction of travel. A stationary actor keeps that direction until it moves again or a shot starts. The first frame of a shot has no directional lead. |
| `smoothing` | Moves the focus this fraction of the remaining distance each frame, in `(0, 1]`. `1` follows immediately. At a cut the focus snaps to the new bounded target. |
| `bounds` | `(left, top, right, bottom)` in world pixels. The camera clamps its viewport, not just its center, and re-clamps after smoothing if the view widens. |
| `zoom` | One positive multiplier for the take or one per sample. A zoom that cannot fit the viewport inside the stage is rejected. |
| `cuts` | Increasing zero-based indices of the first exposures in new shots. Frame 0 is implicit. The previous focus and zoom hold until the exact cut time; ordinary intervals interpolate linearly. |

The helper is axis-aligned and anchors at the canvas center. Positions and bounds are limited to ±10,000 world pixels; `lead` accepts 0–10,000. Supply 1–256 samples per take (the native track limit).

## Native check

The private `target/v08/follow/prove.py` proof uses the locked [v0.8 Pip plate](../camera-v08.md). It samples the hip via Rust, checks forward and reverse equality of all render inputs, verifies stage edges and the anticipation cut at frame 179, then exports all 206 exposures with `graph-frames`. It does not write to the locked projects.
