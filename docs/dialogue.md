# Bind dialogue to a voice clip (S4)

Import the opt-in `trazempo.dialogue` module. A `DialogueBinding` connects one
character ID to one existing **independent clip** on an `AudioTimeline` track
of kind `voice`. Motion-event bindings and other track kinds cannot be used;
an event binding with the same ID is a separate placement and is not edited.
Each clip has at most one speaker, but a speaker can own multiple clips.
Character IDs are the caller's cast IDs (for example `CharacterInstance.root_id`);
the module checks their syntax, not their existence in a graph.

```python
from trazempo.dialogue import Dialogue, DialogueBinding, VisemeMark

# audio already contains voice clip 'line-1', initially using source [0, 2000).
score = Dialogue([DialogueBinding('pip', 'line-1', '¡Vamos!', [
    VisemeMark('closure-1', 100, 'MBP'),
    VisemeMark('vowel-1', 900, 'A'),
])])
score.validate(audio)  # None or ValueError
moved, marks = score.move(audio, 'pip', 'line-1', start=48000)
trimmed, marks = score.trim(moved, 'pip', 'line-1', source_start=200, source_end=1600)
assert [(mark.id, mark.timeline_sample) for mark in marks] == [('vowel-1', 48700)]
assert score.resolve(trimmed, 'vela') == ()
```

`VisemeMark(id, source_sample, viseme)` uses the [eight case-sensitive shape
keys](dialogue/dialogue-visemes.md). All offsets are integer sample frames on the
48,000 Hz audio clock, not video frames or interleaved channel samples. Source
samples are absolute in the prepared asset, even if the clip already has a
nonzero `source_start`. All marks must exist in the asset; a clip may have
zero marks or hide some of them. IDs match `[A-Za-z0-9_-]{1,64}`; mark IDs and
source positions must be unique **within a clip**. The transcript must be
nonblank and is stored verbatim. The constructors accept lists or tuples of
bindings and marks and store sorted immutable tuples.

`move(audio, character_id, clip_id, *, start)` sets the absolute timeline
start. `trim(audio, character_id, clip_id, *, source_start, source_end)` replaces
only the half-open source range and does not change the timeline start. The new
range must be nonempty, fit within the original asset and accommodate the
existing fades unchanged. Both methods return `(new_audio, visible_clip_marks)`
without changing their inputs, and reject a clip owned by another speaker.
Tracks, assets, other clips, mix controls and event bindings are preserved.
Expanding a trim reveals the original marks with their original IDs.

`resolve(audio, character_id)` returns only that speaker's visible marks, in
timeline order (clip ID breaks ties). Each `ResolvedMark` has `character_id`,
`clip_id`, `id`, `source_sample`, `viseme` and `timeline_sample`, where
`timeline_sample = clip.start + source_sample - clip.source_start`. A mark
exactly at `source_start` is visible; one at `source_end` is not. The resolver
does not generate boundary marks, choose among overlapping clips, or apply
artwork to a character.

## Companion data and T5–T7 handoff

`score.snapshot()` returns detached JSON-ready data. Version 1 has the exact
keys `version` (1), `sample_rate` (48000) and `bindings` (array, sorted by clip
ID). Each binding object has `character_id`, `clip_id`, `transcript` and
`marks` (array sorted by `source_sample`); each mark object has `id`,
`source_sample` and `viseme`. This snapshot includes hidden marks. Use
`Dialogue.from_snapshot(json.loads(encoded), audio)` to rebuild and validate
it against the corresponding `AudioTimeline`. Missing or extra fields,
unsupported versions or clocks, and invalid audio references are rejected.
No API writes a file or changes the `audio.json` or graph v3 schemas.

- **T5:** Use the transcript, current clip source range and pause inputs to
  propose `VisemeMark` records. Add `source_start` to clip-relative offsets
  before constructing a binding. Supply stable mark IDs; they are never
  derived from timing or array positions.
- **T6:** Query `score.resolve(audio, character_id)` for one actor. Use
  `timeline_sample / 48000` for second-based artwork keys. Articulation,
  boundary rest/return to expression and overlap handling belong to the caller.
- **T7:** Select marks by `(clip_id, id)`, not by visible index or time. Build
  replacement immutable bindings to update marks; keep prior `(audio, score)`
  pairs for history and save both corresponding snapshots for reopen. Locking,
  regeneration, undo/redo and Save Copy integration are not part of this module.
