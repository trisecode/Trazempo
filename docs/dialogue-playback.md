# Dialogue playback at 24 fps

The native editor uses the observed 48 kHz audio cursor to select the picture. Near a frame boundary it requests a refresh sooner, but only a new device reading can advance playback. Moving the playhead invalidates its old and new positions rather than the whole timeline. Waveform geometry is reused until the clip data or geometry changes; the selection overlay redraws when its bounds or handles change.

## Measured playback

The local `startup-01` campaign ran the instrumented release candidate in four fresh editor processes, Exchange first. The original checker credited all **383/383** pictures and saw native audio EOF on each project. It required first live submission of every picture to be strictly within **2,000 samples** (one frame at 24 fps).

| Project | Pictures | Worst absolute submit offset |
| --- | ---: | ---: |
| Exchange | 132/132 | 1,363 samples (28.396 ms) |
| Pip | 79/79 | 956 samples (19.917 ms) |
| Vela | 78/78 | 1,030 samples (21.458 ms) |
| Oro | 94/94 | 1,060 samples (22.083 ms) |

Earlier runs failed: `pip-live01` submitted picture 1 at +2,428 samples; the presentation prewarm campaigns had visibility and timing failures; and all seven `presentation-01` attempts failed (Exchange credited 127/132, with 29 out of bounds). In `cached-01` all 383 pictures were credited, but Exchange picture 1 was still +2,632 samples late. One passing campaign does not establish a failure rate or isolate the cause of earlier stalls.

The production patch was verified against the tested candidate, excluding the measurement hook. The offline editor build and 37 automated test executions passed, covering marker and waveform cache invalidation, pause/seek/step and EOF, audio-lane edits, graph playback, and dialogue corrections, history, copy and export. No production GUI run or fresh end-to-end v0.9 playback measurement was performed during promotion.

These are AppKit submission times against the native media cursor, not measurements of physical scan-out, speaker latency, or lip-marker accuracy. A fresh process does not guarantee a cold OS or device cache, or the same timing on other hardware.
