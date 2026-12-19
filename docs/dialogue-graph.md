# Reapplying dialogue in the Rust engine

Dialogue is opt-in. `AudioDocument::voice_clip(clip_id) -> Option<VoiceClip<'_>>`
looks up an independent `voice` clip, even if its track is muted. It returns
`id`, `track_id`, `asset_id`, `asset_frames` (the full prepared WAV length),
`start` (the current timeline start), and `source` (the current half-open
trim). Event bindings, non-voice clips and unknown IDs do not resolve.

Use `audio.voice_clip(id).map(|clip| clip.asset_frames)` when validating
[`dialogue.json`](dialogue-editor.md). For each actor, turn each bound clip into
`trazempo_pose::graph::DialogueClip { timeline, keys }`:

- `timeline` is `start..start + (source.end - source.start)` at 48 kHz.
- `keys` borrows a slice of `(timeline_sample, viseme_key)` pairs. Keep only
  effective marks in `source`, and map each to
  `start + (source_sample - source.start)`. Supply the exact case-sensitive
  `Viseme::key()` string. Marks must strictly increase within the clip;
  clips may arrive in any order but must not overlap for this actor.
- Keep the clip range even if trimming hides all its marks: the score restores
  rest at the clip end. Marks at a shared boundary belong to the next clip.

`graph.with_dialogue(root_id, &clips)` returns a new in-memory graph. It needs
SDK-installed viseme artwork for a speaking actor, and replaces only the base
opacity channels on `<root>_viseme--{rest,MBP,F,A,EI,O,U,L,legacy}`. It mirrors
T6's open-mouth easing, jitter suppression and exact `rest`/`MBP` holds. A
rest-only score can leave an actor without artwork alone. Other nodes,
non-opacity channels, and exact `graph-edits.json` bytes stay intact.

For an edited score, call `graph.with_dialogue_protected(root_id, &clips,
&protected_samples)`. Collect the timeline samples of all visible marks whose
`manual` or `locked` flag is set into a `BTreeSet<u64>`. Matching keys hold
exactly: jitter cannot remove them, and easing cannot enter or leave them.

The engine rejects out-of-scene or empty clip ranges, invalid artwork,
malformed keys, more than 128 clips or 4,096 marks per call, and a compiled
score beyond the graph limit of 256 keys per channel. Neither API writes
anything. Save the score separately and reapply it to the base graph on open;
there is no graph serialization step.
