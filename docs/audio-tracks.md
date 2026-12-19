# Carry detached audio tracks into a new project

Use `trazempo.audio` to place already-prepared WAV clips and write a fresh portable project. It does not import or relink originals, play audio, or change `SceneGraph.save` or the native editor's Save Copy.

## Author and copy

```python
from trazempo.audio import AudioTimeline, PreparedAudio, write_audio_project

audio = AudioTimeline()
for kind in ("ambience", "music", "effects", "voice"):
    audio.add_track(kind, kind)
# Read this metadata from a trusted record for your prepared WAV.
audio.add_asset(PreparedAudio("step-wav", prepared_sha256, sample_frames))
audio.add_clip("brake", "effects", "step-wav", frame=108, fps=24,
               source_start=0, source_end=2400)
audio.add_clip("step-repeat", "effects", "step-wav", seconds=5.25)

copy = write_audio_project("base-project", "first-copy", timeline=audio,
                           prepared_from={"step-wav": "prepared-bundle"})
assert AudioTimeline.load(copy).snapshot() == audio.snapshot()
write_audio_project(copy, "retimed-copy", scene=retimed_scene, validator=validator_path)
```

Use zero-based frames with an explicit FPS, or seconds. Placement rounds to the nearest sample frame, ties to even; f108 at 24 fps is exactly 216,000 sample frames. Source ranges are nonempty and half-open (`[source_start, source_end)`); omit the end to play through the end of the asset. Trimming changes only the clip reference. Independent clip positions do not move when the graph duration changes.

## What travels with the copy

| File / field | Meaning |
| --- | --- |
| `graph.json` | Byte-for-byte copy, or a regenerated graph validated by `SceneGraph.save`. |
| `graph-edits.json` | Optional manual edits, carried byte-for-byte; regeneration uses the existing graph edit validation. |
| `audio.json` | Optional sidecar with `version: 1`, `sample_rate: 48000`, and `tracks`, `assets`, `clips` arrays sorted by ID. |
| Track / asset entries | Tracks store `id` and `kind`. Assets store `id`, `prepared_sha256`, and `sample_frames`. |
| Clip entries | `id`, `track_id`, `asset_id`, `start`, `source_start`, `source_end`. Offsets count integer stereo sample frames; `start` is the timeline position. |
| `audio-assets/<prepared_sha256>.wav` | Relative path derived from the asset digest, not a user-supplied path. Identical prepared files share one path. |

IDs are case-sensitive, unique within their kind of entry, and use 1–64 ASCII letters, digits, underscores or hyphens. No external original paths or hashes are stored or accessed. `AudioTimeline.load` reads metadata only and returns `None` for a project without `audio.json`. Without a timeline override, the writer carries the existing sidecar and looks for media in the source project unless given a bundle root for an asset ID.

Use trusted local parent directories and do not modify input directories during a copy. The destination's parent must exist, and the destination must not. The writer stages the project, rejects symlink input files and symlink project/bundle/media roots, and verifies the canonical 48 kHz stereo PCM16 WAV header, exact size, frame count and digest before publication. Missing, invalid, or changed prepared media fails the write without publishing a partial project.
