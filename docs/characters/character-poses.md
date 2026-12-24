# Reuse a static profile pose without moving the feet

`trazempo.poses` captures the authored body controls of a placed [profile rig](character-rigs.md). Apply the whole pose or just its arm roles to another compatible instance. The source instance, character definition, and unselected destination tracks stay unchanged.

## Capture, round-trip, apply

```python
from trazempo.poses import ARM_ROLES, Pose, apply_pose, capture_pose

# `source` is a CharacterInstance posed in a SceneGraph; `other` is another instance.
guard = capture_pose('guard', source)
loaded = Pose.from_json(guard.to_json())
apply_pose(loaded, other, roles=ARM_ROLES)  # Guard arms over other's current pose.
# Omit roles= to apply the whole pose.
```

Try the three courier proportions with an existing native validator and a **new** output directory:

```sh
PYTHONPATH=sdk/python:examples python3 -B examples/character_poses.py courier-arms \
  --validator target/debug/examples/validate_graph --pose arms-only
```

Use `--pose rest`, `guard`, or `crouch` for the individual studies. `arms-only` applies crouch first, then guard arms; the hip and soles stay in crouch. The [example](../../examples/character_poses.py) captures each study from independently authored controls and round-trips it before applying it to a fresh instance.

## What a pose stores

| Semantic roles (`side` is `near` or `far`) | Channels |
| --- | --- |
| `hip` | Local `x`, `y`, `rotation` |
| `torso`, `head` | Local `rotation` |
| `arm.{side}.shoulder`, `.target`, `.hand` | Shoulder `x`, `y`, `rotation`; shoulder-local wrist request `x`, `y`; socket `rotation` |
| `leg.{side}.target`, `.boot` | Instance-local ankle request `x`, `y`; socket `rotation` |

- **Capture** reads authored tracks, not solved joints or project edit deltas. An omitted pose track contributes zero; one key in range is static at every time. Empty or multikey pose tracks raise `ValueError` identifying the role and channel, even if all keys have the same value. Animation outside these channels is ignored.
- **Apply** validates the selected roles and their frame ancestors before writing. A missing or incompatible control raises `ValueError` identifying the role and instance, and nothing is written. Success replaces just the selected channels with holds at time zero, including any animation on those channels. Placement, proportions, facial controls, scale, opacity, and art are not part of a pose.
- **Save/reopen** uses strings only. `Pose.name` and the nested `Pose.values[role][channel]` mappings are read-only. Version 1 uses exactly `version`, `name`, and `values`; the importer rejects duplicate fields, missing or unknown roles/channels, and non-finite or out-of-range values. Output is sorted compact JSON with a final newline.

## Integrate with motion and editing

- **T5 motion:** Read `Pose.values` as authored values for clips and write timed keys with [`SceneGraph.set_keyframes`](../graph.md#node-motion). `apply_pose` is for static replacement, not blending or sequencing. Rust still evaluates curves and IK. Targets are absolute local pixels, not normalized by limb length; re-author or retarget for different proportions and validate contacts in the native solve.
- **T8 editor:** Save/select a pose by name and apply it to the selected instance as one undoable operation. For undo, save the previous tracks, including whether a track was absent; a static pose cannot restore animation or distinguish an omitted track from an explicit zero. Preview the resulting graph via Rust. Instance changes do not edit the template.
