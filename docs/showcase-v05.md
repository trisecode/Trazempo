# Trazempo v0.5 · Organic animation trials

The three editable projects use the [arm controls](characters/arm-controls.md). Compare with the [second takes](showcase-v042.md), not the smaller first drafts. Local media is outside Git in `exports/trazempo-v05/`. Each scene directory contains `project/graph.json`, the scene MP4, a preview and `metrics.json`.

Play `trazempo-showcase.mp4` at normal speed. In `antes-despues.mp4` and `detalle-contactos.mp4`, the second take is on the left and v0.5 on the right. The latter uses native-pixel crops at half speed, retaining all 720 pairs at 12 fps.

## What to watch

- **Duelo en las salinas** (0–8 s): watch the hand and hammer through the overhead swing, dodge and rebound (frames 34–47). Eight targets drive both fighters and their reflections. The counter flash briefly hides the grip at frame 90.
- **El último compás** (8–18 s): the arms extend at frame 110, then the trailing leg stretches at frame 151. Watch the ear settle later than the foot. Only three of six limbs stretch. The beat remains 12 frames at 120 BPM.
- **Después de la lluvia** (18–30 s): check the elbow fold, fingers and rim at frames 65–77. In the paused editor, select the cup, choose **Arm Target**, change X or Y and compare with Original. Save a copy rather than replacing the generated scene.

Frame numbers are local to each shot. Earlier projects still play with their original graphs. Regeneration is not a migration: retired cel IDs become orphan edits, and a placement edit reused on a glove or shoe now acts in wrist-local coordinates. Keep the earlier project for the original placement.

## Cost relative to the second take

| Scene | Nodes | Graph bytes | Reduction | Python lines | Raw seconds | Peak RSS (MB) | Encode seconds |
|---|---:|---:|---:|---:|---:|---:|---:|
| Duel | 1,295 → 617 | 1,036,670 → 505,299 | 51.26% | 573 → 646 | 1.70 | 27.92 | 2.509 |
| Swing | 1,905 → 477 | 930,909 → 426,340 | 54.20% | 521 → 543 | 1.70 | 27.51 | 1.263 |
| Rain | 1,641 → 490 | 761,099 → 190,078 | 75.03% | 509 → 505 | 3.90 | 26.72 | 1.902 |

The graphs got smaller, but the scripts grew by 91 lines overall (physical lines, including comments and blanks, `cae5ac2` vs `290ac54`). The examples replace many generated drawings with explicit rig and contour definitions. This is not a reduction in total source code.

Raw seconds and decimal MB: one sequential observation per scene with `/usr/bin/time -l`, debug `graph-frames` writing RGBA to the null device. Encoding was measured separately from raw files, using H.264 CRF 15, fast preset, six threads and yuv420p. These are not editor playback rates. All 720 frames were opaque, with exact 24 Hz timestamps and minimum frame SSIM 0.996637 against the YUV-converted source. Regenerating each scene preserved both graph bytes and an independent target adjustment. All 2,256 earlier reference frames matched.

## Native playback before the correction

A single visible AppKit session per scene ran the production editor loop, first from a new process, then immediately in the same window. No concurrent export. The scratch probe used the actual clip lengths and the existing skip calculation. Local evidence: `target/v05/playprobe/run-visible/summary.tsv` and per-scene samples.

| Scene | Cold coverage (seconds) | Skipped indices | Warm coverage (seconds) | Process peak MB |
|---|---:|---|---:|---:|
| Duel | 190/192 (8.010) | 2, 5 | 192/192 (8.010) | 460.60 |
| Swing | 239/240 (10.011) | 4 | 240/240 (10.010) | 399.90 |
| Rain | 288/288 (12.010) | none | 288/288 (12.010) | 401.39 |

The first plays covered 717/720 scheduled frames and replays 720/720. These are completed bitmap updates, not compositor presentations. This single run cannot establish a sustained rate or the cause of startup skips. A second run on the same binary covered 710/720 cold and 720/720 warm, including misses mid-clip. A startup-only change would not cover those misses.

## Recovering late editor updates

In Duel the editor began one update at 50.7 ms and the next at 131.0 ms. At 24 fps the elapsed-time clock went directly from frame 1 to 3. Drawing those frames took about 10 ms each. The logs establish late event-loop turns, not a particular macOS cause.

The editor now renders one overdue frame per event-loop turn while lag is at most three whole frames and at most 125 ms of whole-frame backlog. An expired deadline allows an immediate next turn, with normal event handling in between. The original start time, clip end, export, standalone preview and coverage calculation are unchanged. Long stalls still resynchronize. Back during recovery steps from the displayed frame, not the later elapsed-time sample. It pauses and discards the backlog.

Three independent visible runs, each with a fresh process per scene followed by a warm replay, covered 4,320/4,320 scheduled frames. The cold frame zero was already mounted. The raw update indices were consecutive for all 18 passes. Elapsed times: Duel 8.010–8.012 s, Swing 10.010–10.012 s, Rain 12.010–12.011 s. The largest observed update interval including the first advance was 100.63 ms: full coverage does not imply uniform 41.67 ms presentation. No physical display rate was measured. Local logs: `target/v05/{cold-after,cold-confirm,cold-third}/run-visible/`.

After the Back correction, six more visible passes covered 1,440/1,440 frames, including 720/720 from fresh processes. Cold/warm durations in seconds: Duel 8.009/8.010, Swing 10.011/10.011, Rain 12.010/12.010. Local evidence: `target/v05/cold-final/run-visible/summary.tsv`.
