# Bind sound effects to motion events

Use `AudioTimeline` bindings for sounds that should follow a retimed motion. A binding keeps its motion and event IDs as well as its last resolved sample position. Ordinary clips keep their original positions.

## Bind, retime, and save

Start with a compiled `Motion` (for example, `retarget_motion(score, proportions).motion`) and an [audio timeline with prepared assets](audio-tracks.md). Apply the motion at scene time zero.

```python
from trazempo.audio import AudioTimeline, write_audio_project
from trazempo.audio_events import motion_audio_events
from trazempo.retarget import retarget_motion

for event in motion_audio_events(motion):
    audio.add_binding(f"sfx-{event.id}", "effects", asset_for[event.kind],
                      motion_id="courier", event=event)
# Place ambience or narration independently with audio.add_clip(...).

project = write_audio_project(base, first_copy, timeline=audio,
                              prepared_from=prepared_bundles)
audio = AudioTimeline.load(project)
score = motion.score.retime("run", 2.0)  # seconds per run cycle
retimed = retarget_motion(score, motion.proportions)
# Build retimed_scene with the new duration and apply retimed to its actor.
audio.resolve_motion("courier", retimed.motion)
write_audio_project(project, next_copy, timeline=audio,
                    scene=retimed_scene, validator=validator_path)
```

| Event ID | What triggers it |
| --- | --- |
| `touchdown-<action>-<side>-<ordinal>` | First support after a gap for that foot. Heel and toe intervals are treated as one support union. Initial support, continuous holds across beats, and toe roll-downs don't trigger more steps. The ordinal starts at 1 for each action and side. |
| `brake` | Start of the score's brake beat. It can coincide with a touchdown but is a separate event. |
| `punch` | First compiled punch contact for `arm.near.hand`, not the start of anticipation or the camera cut. |

`motion_audio_events()` returns `MotionAudioEvent` records (`id`, `kind`, `role`, `seconds`) in time order. IDs stay stable when a retime preserves which contacts occur; changing the gait or inserting steps may change ordinal matches. Review bindings if the support pattern changes. Use a distinct `motion_id` for each actor or take in a timeline. `resolve_motion` updates only that scope, and if a selected event no longer exists it raises without moving any binding. It does not add bindings for new events.

## Sidecar format and limits

`audio.json` remains version 1. If there are bindings it adds a `bindings` array sorted by binding `id`. Each row contains `id`, `track_id`, `asset_id`, `motion_id`, `event_id`, `start`, `source_start`, and `source_end`. Binding IDs and clip IDs are unique within their own arrays. The trimmed source range is half-open; omitting `source_end` when authoring uses the end of the prepared asset. `start` counts 48 kHz stereo sample frames from scene time zero. It rounds scored seconds to the nearest sample frame, ties to even, **not** to a video frame. Do not duplicate a binding in `clips` to store its resolved position.

Unbound v1 manifests retain their old shape and round-trip without adding `bindings`. Older SDK readers that enforce the original v1 fields cannot open manifests with bindings. Copy and load preserve the last resolved positions; after regenerating motion, pass the new `Motion` to `resolve_motion` before saving. This SDK does not recover contact data from `graph.json`, track later graph edits or actor time offsets, or import, mix, or play audio.

## Verify the cast retime

The [T1 reference](../audio-v09.md) has seven touchdowns per body. Its last touchdown lands at f117.5 (235,000 samples), shown on exposure f118. Changing the run from 36 to 48 frames moves the in-run far touchdown from f90 to f96, brake from f108 to f120, and punch contact from f185 to f197. The camera cut moves from f179 to f191; neither is used to place the punch. A clip at 5.5 seconds stays at sample 264,000. The test recompiles and validates the motion for the short, tall, and broad bodies using a synthetic prepared WAV and private temporary projects.

```sh
umask 077; source target/v08/env.sh
python3 -B -m unittest discover -s sdk/python/tests -p test_audio_events.py
python3 -B -m unittest discover -s examples -p test_audio_events.py
```
