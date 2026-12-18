# Animate a profile character

Use the same score for different [profile rigs](character-rigs.md). Compile for the proportions you actually instantiate. The output consists of editable graph v3 keys; the Rust evaluator solves the joints at playback time.

```python
from trazempo.graph import SceneGraph
from trazempo.rig import ProfileProportions, profile_character
from trazempo.motions import MotionScore, compile_motion

p = ProfileProportions()
score = MotionScore().repeat('walk', 2).retime('run', 1.25)
scene = SceneGraph(1600, 720, duration=score.duration, fps=24)
actor = profile_character(p).instantiate(scene, 'lead')
motion = compile_motion(score, p, origin_x=180, floor_y=625)
motion.apply(actor)
```

This creates controls only. Supply a painter to `profile_character` for visible artwork. Use a fresh, untransformed instance to compare the contacts directly with world coordinates.

## Timing and contact guides

The score orders walk, run, brake, squat, rise, punch and recover. `retime(action, seconds)` sets the duration per cycle. `repeat(action, count)` sets the number of two-step cycles for walk or run. Both return new scores. Use `score.span(action)` for the full interval in seconds, including repeats. The default lasts 156 frames at 24 fps.

`apply(actor, start=0)` replaces the addressed body channels, not a slice of their old keys. Facial tracks and other actors stay independent. The scene must contain the entire score. Long combinations can exceed the 256-key channel limit; reduce repetitions or use separate shots.

`motion.contacts` records the role, point in instance space and start/end seconds relative to the score. A heel or toe rotates around its contact point. The punch target is the **wrist socket** (`arm.near.hand`), not the tip of the glove. `motion.flights` records the unsupported intervals while running. Add the start offset and transform the landmarks through any parent before checking against native samples. Guides describe intent, not a reachability guarantee: reject clamped samples and report misses over one pixel.
