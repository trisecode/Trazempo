# Edit audio in the macOS timeline

Open a project with audio placements to see its **Audio** lanes beneath the
property tracks. Projects without usable placements keep the graph-only
timeline. If the sound device is unavailable, you can still edit loaded audio.

- Click a waveform to select it. Each placement has its own row, so clips that
  overlap in time are still independently selectable. **Prev Rows** and
  **Next Rows** reveal more placements. Hover over a row label to see the track
  and whether the placement is event-bound.
- Drag the center of an independent clip to move its start to the nearest video
  frame. Or, with a clip selected, click a gold **Events** marker to set the start
  to that exact event sample without creating a binding. Event-bound placements
  can be trimmed but not moved.
- Drag either edge inward to trim the source range non-destructively. A left
  trim changes the source in-point without moving the timeline start. Only
  placements starting inside the picture range have an on-screen waveform.
  For short clips drawn wider than their time span, trim distance follows the
  visible waveform width for finer control. Press Escape to cancel a drag.
- **Undo Audio** and **Redo Audio** affect only audio edits. An edit or history
  change pauses active preview audio at its current sample and replaces the mix
  before the next Play. If replacement fails, the editor keeps the edit and
  cursor and stays silent. Play or the next edit, undo, or redo retries the
  current mix at the cursor; it never reuses the old mix.

**Save Copy** normally saves the current session audio to a new sibling project;
reopening the copy restores the placements and trims, not the session's undo
history. If `audio.json` has changed on disk since opening, the editor offers
**Cancel** (the default) or **Save Copy with Disk Audio**. The latter validates
the disk audio and uses it instead of the session audio for that copy only.
Both options keep the audio edits in the open session. Neither alters the source
project or recordings.
