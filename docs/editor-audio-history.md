# Native editor audio history (macOS)

The workspace keeps the audio document even when preview output cannot start.
A valid silent sidecar is still a document; missing or broken audio has no
document and keeps the existing graph-only Save Copy path. Broken audio still
reports the preparation warning.

- `Workspace::audio_document(&self) -> Option<&AudioDocument>` exposes the
  current placements, event markers and trimmed-source waveforms.
- `Workspace::edit_audio(&mut self, edit: AudioEdit<'_>) -> RenderResult<bool>`
  takes the [engine edit type](audio-edit.md). Move independent clips to a
  sample, frame or saved event marker, or trim clips and bindings. It returns
  `Ok(true)` for a changed snapshot and `Ok(false)` for no document or no change.
  Invalid edits return the engine validation error without changing history.
- `undo_audio(&mut self) -> bool` and `redo_audio(&mut self) -> bool` restore
  audio snapshots without changing graph history. They return whether a
  snapshot was restored. A new edit clears redo only if it changes the audio.

Edits and history do not write any files. Save Copy writes the current
committed `audio.json` to the new sibling with its verified prepared WAVs.
Undo to the opened snapshot restores its exact manifest bytes. The source
project and original recordings are not modified. Reopening loads the saved
placements and trim ranges, but audio undo and redo are session-only.

This API does not wire timeline controls or replace an active playback
transport. After a change, the caller can use the current document's
`mixer()` for refreshed preview.
