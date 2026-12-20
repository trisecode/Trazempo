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

## Inspect both turns

Run from the repository root with the native validator built:

```sh
PYTHONPATH=sdk/python:. python3 -B -m examples.turn_study NEW_PROJECT \
  --validator target/release/examples/validate_graph
```

Use a new directory name. The four-second study holds the camera still. Pip and Oro start facing right, Vela faces left. Frames 12–36 show a turn with near-foot support; frames 60–84 show the return on the opposite foot. Compare 12, 18, 24, 30 and 36 for profile, three-quarter, front and the opposite views. The pause between turns makes it easier to spot foot drift.

The study starts with the last double-support pose from the shared action score. That score stores travel on the hip and both plant targets. Move all three into the same local frame before placing the actor; recentering the hip alone changes the leg reach.

## Rig requirements

A plain group has two profiles. For intermediate poses the sampler looks for the instance's `--hip`, `--torso` and paired `--near_leg` / `--far_leg` plant-space controllers. The built-in cast also has shoulder, arm, boot, heel and toe controls. `near` and `far` denote visible depth: track opposite roles across frontal to follow the same physical support. When the next landing is occupied, the free foot plants short and completes its step after the original support moves away.

Author the turn during a reachable, double-support pause. The plants are in instance space: moving the root moves them too. Use separate world-space contact checks for interactions. The body solver does not invent a front portrait from profile artwork. Call `examples.turn_art.install_turn_art(scene, actor, body)` once for the study cast. The extra `--head-q` and `--head-f` groups hold the quarter and frontal drawings. They start hidden so removing the turn track restores the original profile.

## Check bilateral actions

```sh
umask 077
scratch=$(mktemp -d)
PYTHONPATH=sdk/python:. python3 -B -m examples.facing_actions "$scratch/actions"
cargo run --locked --offline -p trazempo-pose --example facing_actions -- "$scratch/actions"
```

The original walk starts at x=325 in instance space. To run the score in the opposite direction, the example places the left-facing root at the canvas width so that local `x` becomes `width - x`. Only the actor and its floor shadow change. The probe checks the stage separately and compares the actual heel, toe, knee and wrist landmarks at 96 Hz and authored boundaries. The punch target is the score's wrist position, not a collision with a prop.

## Keep an existing world-space grip

For a detached copy of a fitted production scene, call `examples.facing_contacts.orient_interaction(scene, actor_id)` before camera wrapping. This static retake reflects the actor while fitting the wrist and elbow in the new shoulder frame. Flat ankle targets stay on their original marks. It does not animate a turn or retime a prop. Do not combine it with head-only reflection.

Run `PYTHONPATH=sdk/python:. python3 -B -m unittest examples.test_facing_contacts` to compare both versions against the same door and parcel handle geometry. The native check uses solved hand sockets, not just requested wrist targets.

## Editor overrides

The editor stores the override in the character root's entry in `graph-edits.json`. The authored `graph.json` remains unchanged. The sidecar distinguishes three states:

- Omit `facing` to inherit the authored profile and turns.
- Set `facing` to the complete object above to replace them together.
- Set `facing` to `null` to mask the entire authored track with implicit right and no turns. This reset is valid only in the sidecar, not the source graph.

Other entries and manual key deltas remain independent. Original comparison shows the authored track. Save Copy and export use committed edits, not the comparison view or unconfirmed form values.
