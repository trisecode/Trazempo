# Native dialogue score and corrections

`trazempo_viewer::dialogue::Dialogue` models a `dialogue.json` companion without
opening or modifying any project. `Dialogue::new(bindings, voice_asset_frames)`
and `Dialogue::from_json(bytes, voice_asset_frames)` take a caller-supplied
lookup that returns the **full prepared asset length** for an independent voice
clip ID, or `None` for everything else. It must not resolve audio event
bindings, even if a clip and an event share an ID. Character IDs are cast IDs;
the score validates their syntax, not their existence in a graph.

- `bindings()` exposes the generated baseline and stored overrides. Use
  `effective(clip_id)` for the merged score and `select(clip_id, mark_id)` for
  stable lookup, including marks hidden by a clip trim.
- `apply(clip_id, Edit::Move { id, source_sample })` and
  `Edit::Change { id, viseme }` preserve the ID and mark the result manual.
  `Edit::Lock { id, locked }` controls whether moves and shape changes are
  allowed. Unlocking leaves a manual override intact, but releases a lock-only
  override to the latest generated mark (or removes it if no baseline remains).
- `Edit::Regenerate(marks)` replaces one clip's entire generated baseline. An
  override wins over a generated mark with the same ID and survives if that ID
  disappears. A collision between different effective IDs at one sample is
  rejected, not resolved by silently dropping a mark. The caller supplies the
  new proposal and is responsible for reusing IDs for the same marks.
- `apply` returns `Ok(true)` when it records a change and `Ok(false)` for a
  no-op. Neither errors nor no-ops change the score or history. `undo()` and
  `redo()` return whether they restored a state. A new change clears redo; up
  to 32 changes are retained across clips in the current session.

All offsets use absolute sample frames of the prepared asset at 48,000 Hz.
Use the current audio placement to display or rebake marks in the half-open
range `[source_start, source_end)` at `start + source_sample - source_start`.
The score neither edits the audio nor discards hidden marks.

## Companion format

`to_json()` returns compact UTF-8 v2 JSON for a later Save Copy operation:

```json
{
  "version": 2,
  "sample_rate": 48000,
  "bindings": [{
    "character_id": "pip",
    "clip_id": "line-1",
    "transcript": "¡Vamos!",
    "generated": [{"id": "close", "source_sample": 100, "viseme": "MBP"}],
    "overrides": [{"id": "close", "source_sample": 110, "viseme": "MBP", "manual": true, "locked": true}]
  }]
}
```

These are exact fields. The reader also accepts the [SDK v1 format](../dialogue.md):
a v1 binding has `marks` instead of `generated` and `overrides`. V1 has no
provenance; every imported mark becomes baseline, even if it was originally
hand-adjusted. Native v2 reopens both layers unchanged; session undo/redo is
not serialized. This API produces and accepts bytes but doesn't write a copy
or perform a workspace transaction.

IDs match `[A-Za-z0-9_-]{1,64}`. Clip IDs are unique. Each clip's baseline and
effective score must each have unique mark IDs and samples. Override IDs are
unique per clip; `manual`, `locked`, or both must be true. Output is sorted by
clip ID and each mark list by source sample. The reader rejects unknown,
missing, or duplicate fields and malformed JSON. Limits are 2 MiB of input,
128 bindings, 4,096 total generated and override records, and 1,024 UTF-8
bytes per nonblank transcript. All samples must be unsigned integers less
than the full source length supplied by the voice lookup.

## Graph rebake handoff

The SDK reference uses the actor roots `pip`, `vela`, and `oro`. For any
installed profile, the precise opacity target is
`<root>_viseme--<key>`, where `<key>` is one of `rest`, `MBP`, `F`, `A`,
`EI`, `O`, `U`, `L` (`Viseme::key()`). Non-rest targets are groups under
`<root>_viseme--profile-<profile>`; opacity belongs on the group, not its
mouth, teeth, or tongue shapes. `<root>_viseme--rest` contains
`<root>--face-lip` and, when present, the `<root>_expr` expression group;
`<root>_viseme--legacy` wraps `<root>--face-mouth` and is hidden for speaking
scores. These nodes are not guaranteed to exist for a rest-only actor.

Follow the SDK's `apply_articulation`: select the owning actor's visible
marks, keep `rest` and `MBP` as exact holds, ease only between open mouths,
and insert rest at clip ends. Leave other actors and expression motion alone.
The SDK converts timeline samples to seconds by dividing by 48,000, then
normalizes by scene duration when writing graph v3 motion keys. The native
score does not install artwork, rewrite graph tracks, or implement this bake.
