# Character profiles and half turns

`face` sets the initial body profile. `turn_to` schedules a change of profile. Neither command changes the eye target or translates the actor through the scene.

```python
actor = definition.instantiate(scene, 'vela')
actor.face('left')
actor.turn_to('right', start=1.0, duration=0.6, support='near')
actor.turn_to('left', start=2.0, duration=0.8, support='far')
```

Use a scene at least 2.8 seconds long for this example. `actor.facing` is the initial direction; `actor.facing_at(seconds)` reports the dominant profile, switching at the midpoint. It does not describe the intermediate silhouette. Choose the initial direction before scheduling turns. Each turn changes sides. Turns may touch, but not overlap.

## Graph v3 extension

The instance group owns one optional `facing` object. An unedited right-facing instance omits the field, preserving the original document and node IDs. Times here are **seconds**, not normalized motion key times. The destination is implicit: each half turn reverses direction.

```json
{"initial":"left","turns":[{"start":1.0,"duration":0.6,"support":"near"}]}
```

`initial` is `left` or `right`. Each entry names the supporting foot at the start of the turn (`near` or `far`), a nonnegative start and a positive duration within the scene. The maximum is 256 entries. Authoring errors leave the instance unchanged. This is a local character orientation, not a 180° rotation in the image plane, a change to the camera, or a negative uniform scale.
