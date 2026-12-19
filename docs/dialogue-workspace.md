# Dialogue corrections in the native workspace

A project can pair `dialogue.json` with `audio.json`. The native workspace
reads the [bounded v1 or v2 companion](dialogue-editor.md) and resolves each
binding against an independent voice clip in the validated audio document.
The character ID names the graph root that owns the viseme artwork. Missing
`dialogue.json` leaves legacy projects unchanged. A regular file without the
reserved top-level `bindings` member opens with a warning and does not activate
lip sync. This includes unrelated JSON, malformed drafts, binary files, and
files larger than 2 MiB. Files declaring `bindings` still require strict score
validation, including the 2 MiB limit, valid audio, and a successful graph
rebake. Unreadable or non-regular companions (including symlinks) fail to open.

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
  continue while the job is running. With an unrecognized companion, the
  editor asks before each export, including video-only export. Cancel starts
  no job; **Export Without Lip Sync** uses the committed scene without
  animating lips from that file and respects **Include Audio in Export**.
  The ordinary programmatic export entry points refuse until the caller uses
  the explicitly named omission path.

## Save Copy and reopen

Save Copy preserves the exact authored `graph.json`, writes manual adjustments
separately, and writes the current dialogue proposal and overrides as v2
`dialogue.json` beside the committed audio. Reopening rebakes the copy and
retains the Original comparison. Dialogue undo/redo starts fresh after reopen.
Save Copy streams an unrecognized companion to the copy byte for byte,
including when you choose relinked audio. Changing, replacing, or removing
an unrecognized companion stops the save without publishing a partial copy.
For recognized scores, saving and exporting compare the file contents with
those at open. Updating the timestamp or replacing the file with an identical
regular file in the same project preserves pending edits. Different bytes
still cause a conflict. Save Copy with relinked audio also validates the score
against the relinked document before publishing.

Dialogue audio edits and history steps pause and refresh playback at the same
sample. If output preparation fails, the edit is kept and playback is silent
until Play retries. Preparing replacement audio preserves dialogue corrections
and history, and rejects incompatible voice source bounds.
