# Author audio mix settings in Python

Set levels, mutes, solos and fades on an existing `AudioTimeline`. Python validates and saves these settings in `audio.json`; it does not mix, play, measure peaks or export audio.

## Set controls and save a copy

Start with [tracks and clips](audio-tracks.md) and any [motion bindings](audio-events.md) you want to mix. The IDs below refer to entries already in `audio`.

```python
from trazempo.audio import write_audio_project

# Keep narration at its original level over quieter music and ambience.
audio.set_track_mix("voice", gain=1)
audio.set_track_mix("music", gain=0.25)
audio.set_track_mix("ambience", gain=0.5)
audio.set_clip_fades("music-bed", fade_in=2400, fade_out=4800)
audio.set_binding_fades("brake-sfx", fade_out=480)

project = write_audio_project(source, destination, timeline=audio)
```

The setters update only the keyword arguments you supply. To reset a setting, pass its default value. An unknown ID or an invalid value raises `ValueError` without applying any of that call's changes. Clip IDs and binding IDs are separate: use the setter for the entry you intend to update.

## Fields and limits

| Entry | Optional `audio.json` fields | Rules |
| --- | --- | --- |
| Track | `gain` (default `1`) | Finite linear multiplier in `[0, 4]`, not decibels. `0` is silent; `1` leaves the level unchanged. |
| Track | `mute`, `solo` (both default `false`) | Strict booleans (`True` or `False` in Python). Any solo excludes all non-solo tracks, and mute always silences its track, even if it is soloed. |
| Clip or binding | `fade_in`, `fade_out` (both default `0`) | Nonnegative integer 48 kHz stereo sample frames. Their sum cannot exceed `source_end - source_start` for the trimmed range. `480` frames is 10 ms. |

A zero fade leaves that edge unfaded. To change both fades without exceeding the trim in an intermediate state, set them together in the same call. Neither fades nor track controls change the prepared media.

## What survives a save or retime

The sidecar stays at version 1. `snapshot()` and `AudioTimeline.load()` keep omitted fields absent and preserve explicit values, even when those values equal the defaults. Project copies and regeneration carry these settings with the existing audio references. `resolve_motion()` changes only the matching bindings' `start` positions, leaving fades, mix settings and independent clips unchanged.

Older readers that require the original v1 fields may reject manifests containing mix settings.
