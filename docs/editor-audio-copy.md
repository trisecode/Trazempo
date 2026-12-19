# Save a copy with audio in Trazempo Editor (macOS)

Use **Save Copy** to publish a new sibling (`PROJECT-edited`, then
`PROJECT-edited-2`, and so on). The source is untouched. The copy contains the
original `graph.json`, committed graph adjustments and recent graph edit
history. Neither Compare nor a drag in progress changes what is saved.

- When the workspace initializes audio, it validates the current `audio.json`
  and prepared WAVs again. A valid replacement manifest or restored WAVs at
  this point are used for the timeline, preview, Save Copy and audio export.
  The workspace keeps this audio even if the preview device cannot initialize.
- Save Copy writes committed audio edits, or preserves `audio.json` byte for
  byte if there were none. It copies every declared prepared WAV under
  `audio-assets/`, including unused assets. Shared digests are copied once.
  Unlisted files and original recordings are not copied.
- If the workspace never had valid audio, Save Copy can make a graph-only
  copy. A broken sidecar or prepared WAV produces a warning at initialization.
  Losing previously validated audio is not a switch to graph-only delivery.
- If the validated manifest changes later or prepared media is missing, linked
  or invalid, normal Save Copy and audio export refuse to publish. Reopen the
  project to adopt the disk audio. Export without audio is still available as
  an explicit choice.

The editor entry point remains `OpenedProject::save_copy(&workspace)`. Audio
validation does not use the playback device, and low-level callers can use
`workspace_with_audio` to get the initial audio error rather than silently
opening a visual workspace. `workspace()` without audio initialization keeps
using the original open snapshot. Open, copy and export expect a stable local
project tree, not one being rearranged concurrently.

### Recovery without reopening

If the manifest changes during editing, explicitly call
`save_copy_with_relinked_audio(&workspace)` to retain committed graph edits
and graph history with the newly validated disk audio instead of session
audio. Missing or invalid replacements fail without publication. This does not
replace the current workspace.
