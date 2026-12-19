# Save a copy with audio in Trazempo Editor (macOS)

Use **Save Copy** to publish a new sibling (`PROJECT-edited`, then
`PROJECT-edited-2`, and so on). The source is untouched. The copy contains the
original `graph.json`, committed graph adjustments and recent edit history.
Neither Compare nor a drag in progress changes what is saved.

- If the project had valid audio when opened, Save Copy keeps `audio.json`
  byte-for-byte and copies every declared prepared WAV under `audio-assets/`,
  including unused assets. Shared digests are copied once. Unlisted files and
  original recordings are not copied. This also applies when the editor warns
  that the preview is silent because the audio device could not initialize.
- If `audio.json` was absent when opened, Save Copy remains graph-only. If the
  sidecar or its prepared media was already broken, the editor warns at open
  and still allows a graph-only recovery copy. After repairing the source,
  reopen it to bring audio back into the editor.
- If a healthy source's sidecar changes or its prepared media is missing,
  linked, or invalid at save time, Save Copy reports an error and publishes
  no sibling. The staged sidecar and WAVs must pass the shared audio loader
  before the copy becomes visible. Reopen after changing `audio.json` on disk.

The editor entry point remains `OpenedProject::save_copy(&workspace)`. Audio
validation does not use the playback device, and low-level callers can use
`workspace_with_audio` to get the initial audio error rather than silently
opening a visual workspace. Open and save expect a stable local project tree,
not one being rearranged concurrently. No audio edits or event retiming are
applied by this slice. The internal staging entry point can accept future
committed manifest bytes and validate their prepared media before publishing.

### Recovery without reopening

Audio initialization rechecks prepared media, including files restored after open. If the manifest changes during editing, normal Save Copy still refuses the changed source. Explicitly call `save_copy_with_relinked_audio(&workspace)` to retain committed graph edits and graph history with the newly validated disk audio instead of session audio. Missing or invalid replacements fail without publication. The current workspace is not replaced.
