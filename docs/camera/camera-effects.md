# Camera accents

Start with a `Camera2D` or `apply_parallax` result. Keep the unaccented view for comparison.

```python
from trazempo.camera_effects import Cue, apply_effects

accented = apply_effects(view,
    speed=Cue(72, 36, 0.85, (695, 635), travel=184),
    dust=Cue(108, 15, 0.9, (890, 843)),
    shake=Cue(182, 5, 0.8))
```

`Cue(start, frames, intensity, origin, travel)` uses zero-based frames and an exclusive end. Use 1–250 frames within the scene. Omit an effect or use intensity zero to disable it; one is full strength. For a custom camera pass its `camera_id`. The function returns a detached scene.

For rightward travel place the streak origin near the body and set horizontal travel in world pixels. Place dust at the braking foot. Both draw at order −1 under focus, between the court and the courier in the cast study. Shake uses the lens translation channels (which must be unused); leave room for up to 10 horizontal and 5 vertical screen pixels. Screen-space titles stay fixed. Reapply to the original view to change cues.
