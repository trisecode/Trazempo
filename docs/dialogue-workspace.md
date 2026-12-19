# Dialogue corrections in the native workspace

A project can pair `dialogue.json` with `audio.json`. The native workspace
reads the [bounded v1 or v2 companion](dialogue-editor.md) and resolves each
binding against an independent voice clip in the validated audio document.
The character ID names the graph root that owns the viseme artwork. Missing
`dialogue.json` leaves legacy projects unchanged; a present but unreadable,
invalid, or unbakeable companion fails to load rather than opening without it.

## Edit and compare

- `Workspace::dialogue()` exposes the score. Use `select(clip_id, mark_id)`
  to inspect a mark by ID, including marks outside the current trim.
- Pause in Edited view to call `edit_dialogue(clip_id, edit)`. Move marks in
  absolute 48 kHz source samples, change their viseme, or lock/unlock them.
  Regenerate replaces the proposal for one clip; manual and locked overrides
  survive. The caller supplies the proposal and stable mark IDs.
- `undo_dialogue()` and `redo_dialogue()` use session history. An invalid edit,
  no-op, or history step that cannot rebake leaves the score, graph and history
  unchanged. Dialogue, audio, and manual graph adjustments have separate
  histories.
- The editor rebakes each actor from the current audio starts and half-open
  source ranges. A trim starts with the preceding pose if there is no mark at
  the in-point. This carried key does not edit the source score. Manual or
  locked marks hold exactly at their projected timeline samples. Audio moves,
  trims and history steps rebake the picture without changing other clips.
  Audio undo/redo returns `false` if the target snapshot cannot be rebaked.
- Original view shows the authored graph without session adjustments or
  dialogue rebakes. Export always takes the committed edited graph and mix
  at the time the job starts, even if Original view is selected or edits
  continue while the job is running.

## Save Copy and reopen

Save Copy preserves the exact authored `graph.json`, writes manual adjustments
separately, and writes the current dialogue proposal and overrides as v2
`dialogue.json` beside the committed audio. Reopening rebakes the copy and
retains the Original comparison. Dialogue undo/redo starts fresh after reopen.
If the source companion changed since open, reopen before saving a copy.
An explicit Save Copy with relinked audio validates the score against the
relinked document before publishing it.

Dialogue audio edits and history steps pause and refresh playback at the same
sample. If output preparation fails, the edit is kept and playback is silent
until Play retries. Preparing replacement audio preserves dialogue corrections
and history, and rejects incompatible voice source bounds.
