# Add a global soundtrack to a sequence

Save music or ambience at the [sequence root](sequence.md) as a normal [v1 `audio.json`](audio/audio-project.md). Each shot still uses its own local audio. The global soundtrack stays on one clock across cuts and transitions; it is not restarted or trimmed at shot boundaries. No sequence or shot schema changes.

## Save the optional global bed

```python
from trazempo.audio import AudioTimeline
from trazempo.sequence_audio import save_global_audio

# sequence.save(root, validator=validator) has already created sequence.json.
# `bed` is a PreparedAudio record for a WAV in bundle_root/audio-assets/.
global_audio = AudioTimeline()
global_audio.add_asset(bed)
global_audio.add_track("score", "music")
global_audio.add_clip("theme", "score", bed.id, frame=0, fps=24)
save_global_audio(root, global_audio, prepared_from={bed.id: bundle_root})
assert AudioTimeline.load(root).snapshot() == global_audio.snapshot()
```

Omit this call for no global bed. Without a `prepared_from` entry for an asset, the SDK looks in the root's `audio-assets/`. It validates canonical 48 kHz stereo PCM16 and reuses an existing identical digest-named WAV without replacing it. An existing `audio.json` raises `FileExistsError`; bad media or a conflicting WAV prevent publication. A shot project named `audio-assets` never receives new WAVs from this helper. Use a stable directory tree while saving: media is installed before the sidecar, so a filesystem error during publication can leave unreferenced prepared WAVs, but never overwrites originals. The helper does not read unprepared media or edit `sequence.json` or shot sidecars.

## Find the local owner and dialogue marks

```python
from trazempo.sequence_audio import local_audio_spans, project_dialogue

assert local_audio_spans(sequence)[0].start_sample == 0
# Keys match the `project` paths in sequence.json, not the shot occurrence IDs.
voices = project_dialogue(sequence, {"shots/door": door_audio}, {"shots/door": door_score})
for voice in voices:
    for mark in voice.marks:
        print(voice.shot_id, mark.id, mark.timeline_sample)
```

`local_audio_spans(sequence)` returns one `LocalAudioSpan` per occurrence in shot order. `project_dialogue(...)` intersects each bound independent voice clip with that occurrence's audio ownership. It returns `ProjectedVoice` ranges in shot order, then by global start and clip ID. Each range gives the shot, project, speaker, clip and asset IDs, transcript, global sample bounds, source WAV bounds, and projected `ResolvedMark` records. Repeat shots keep distinct shot IDs even when the underlying clip and mark IDs repeat. Load [`Dialogue`](dialogue.md) scores separately; only projects with a supplied score are projected, and their scores must validate against their audio timelines.

Marks at the new start are included; marks at the end are excluded. When a montage trim starts inside a held viseme, the last mark **within the original clip range** before the new start is emitted at the boundary, unless a real mark is already there. The carried mark retains its original ID and `source_sample`, which is then less than the projected `source_start`. No mark is invented if there is no eligible predecessor. A clip with a nonempty intersection can have no marks. Projection only reports timing; it does not change the source clip, fades, mix controls, or artwork.

## Timing at cuts and overlaps

| Rule | Calculation |
| --- | --- |
| Shot start | Previous shot start + previous trimmed duration − incoming overlap. First shot starts at frame 0. |
| Local ownership | Incoming shot owns from `shot_start + transition.frames // 2`, or from `shot_start` at a hard cut. The outgoing range excludes that boundary. |
| Global sample boundaries | Round each absolute boundary `frame × 48000 / fps` to nearest, ties to even. Intervals include the start and exclude the end, including at sequence EOF. |
| First local sample | Round `(in_frame + owner_start_frame − shot_start) × 48000 / fps` the same way. Advance one local sample per owned global sample. |

When adjacent ownership ranges continue the same project at the next local frame, the next range starts at the previous range’s exclusive sample end. A continuous split does not re-emit a held viseme. This preserves the source phase even when the first range starts at a nonzero trim.

The length comes from subtracting the **global** sample boundaries, not from rounding a duration or independently rounding the local end. This matters when the frame rate does not divide 48 kHz: it avoids a missing or doubled sample at a handoff. At 24 fps, a hard cut at global frame 72 assigns sample 143999 to the outgoing shot and sample 144000 to the incoming one. The global bed uses samples 143999 and 144000 at those same positions regardless of the local handoff.
