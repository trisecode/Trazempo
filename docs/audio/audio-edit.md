# Edit a project audio snapshot in Rust

With `trazempo-pose`'s default `persistence` feature, use
`audio_project::load_audio_document(project_dir)` to open the optional
[validated v1 sidecar and prepared WAVs](audio-project.md). An absent sidecar
returns `Ok(None)`; a valid empty one returns a snapshot with a silent mix. An
invalid sidecar or missing or corrupt prepared asset returns a loader error.
`load_mixer` is unchanged for callers that only need playback or export input.

## Timeline data and edits

- `placements()` exposes clips and bindings in sidecar order, with track and
  asset IDs, the timeline start, and the half-open source range. `PlacementId`
  distinguishes a clip ID from a binding ID, even if the strings are identical.
- `event_markers()` exposes one saved position per binding, with its binding,
  motion, and event IDs. Events without bindings aren't stored in the sidecar.
  Multiple bindings can mark the same position; select one by binding ID.
- `waveform(placement, max_buckets)` returns signed left/right min and max PCM
  values for the trimmed source before fades, track controls, or mixing. Set
  `max_buckets` between 1 and 4096. Each bucket covers
  `ceil(trimmed_source_length / max_buckets)` sample frames except for a
  possibly shorter final bucket. Samples come from the same verified buffers
  as the mixer, even for muted placements.

Call `edited(AudioEdit::Move { target, start })` for an independent clip.
`ClipStart::Sample` sets its start directly, `ClipStart::Frame { frame, fps }`
uses a zero-based video frame at a positive integer FPS, and
`ClipStart::Event { binding_id }` uses that marker's exact saved position. Frame
conversion rounds to the nearest 48 kHz sample frame, ties to even. For example,
video frame 108 at 24 fps lands at sample 216,000; a contact saved at sample
235,000 stays there instead of snapping to an exposure. Event snapping does
not create a binding. Moving an existing binding is rejected rather than
changing its event position or silently detaching it.

`edited(AudioEdit::Trim { target, source })` replaces the source range of a clip
or binding without moving its start. The new range can recover previously
trimmed samples, but must be nonempty, lie within the original prepared asset,
and fit the existing fades. An edit also has to pass the shared loader's
manifest and mixer limits before the new snapshot becomes available.

## Preview, undo, and Save Copy handoff

`edited` returns a new `AudioDocument`; clones are cheap handles to immutable
snapshots. An editor can keep the old and new handles for undo and redo and
use `mixer()` to install the current snapshot's rebuilt `Arc<Mixer>` for
preview. `manifest_bytes()` returns v1 JSON for a future Save Copy; loaded
snapshots keep the original bytes and edited snapshots emit compact JSON with
unchanged fields and placement order preserved.

The engine does not implement editor history, copy a project, touch a device,
or write to disk. A Save Copy caller must put these bytes in the new project's
`audio.json` and copy its referenced prepared WAVs into `audio-assets/` under
their existing digest names. Reopening that copy verifies the media again.
Edits use the already verified buffers and do not read originals, retime
motion events, or modify the graph or prepared media.
