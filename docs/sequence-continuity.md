# Carry a pose across a cut

Use `trazempo.continuity.transfer_continuity` **before applying either shot’s camera**. It samples the outgoing actor and prop at the cut and bakes their state into a detached copy of the incoming scene. The original graphs and the sequence manifest do not change.

```python
from trazempo.continuity import transfer_continuity

continued = transfer_continuity(
    outgoing_world,
    incoming_world,
    [(out_actor.root_id, in_actor.root_id),
     (out_parcel.root_id, in_parcel.root_id)],
    exit_time=71 / 24,
    entry_time=0,
)
view = incoming_camera.apply(continued)
view.save(project_path, validator=validator)
```

Use local seconds in each graph. To match an outgoing shot with an exclusive `out_frame`, sample its **last visible exposure**, `(out_frame - 1) / fps`. Use `in_frame / fps` for the incoming entry if the shot starts after frame zero. `entry_time` defaults to zero.

| What | How transfer treats it |
| --- | --- |
| Identity | A pair matches the exact IDs and IDs formed by adding `-` and the same suffix on both sides. This includes `actor--near_arm` and `parcel-box-handle-right`. Missing roots, different suffix sets, and overlapping pairs are errors. Other nodes stay as authored. |
| Pose and expression | Samples graph channels for root motion, IK limb targets, footwear, wrist and glove pose, and face tracks such as those from `apply_face`. It resets incoming-only channels to the outgoing graph defaults at entry. |
| Grip and support | Bind the prop and actor together. An already-authored wrist-to-grip or foot-to-support match carries over when both sides use compatible rigs and geometry. The operation does not detect or create a contact. |
| Incoming animation | Replaces a key at entry without changing its outgoing curve, or inserts a key with a linear outgoing curve. All other authored keys are kept. Interpolation next to the new key can change. |

Use valid v3 `SceneGraph` inputs with matching rigs, pivots, sockets, geometry, and visual links. Bind any moving parent frames explicitly; unbound ancestors must be shared, same-ID, unanimated groups. Different camera views can then wrap the same world placement without changing the baked pose.

The operation matches one instant, not velocity or contact over an interval. It does not retarget a different rig, read `graph-edits.json` (including `expression_edits` deltas), replay editor-only contact constraints, or transfer audio. Put the state you want to carry into graph motion first. Ordinary cuts never infer bindings or invoke the operation.
