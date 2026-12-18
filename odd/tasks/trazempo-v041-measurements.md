# Trazempo v0.4.1 playback measurements

## Before optimization · 840e215

Apple M5 arm64, macOS 27.2.1, Rust 1.100.1 debug, FFmpeg 9.0.2. `editor-playback` SHA-256 `2d7c400f8f6b6b5ee08494d2e58a2b095a2f81db8b996e51ec5f92cf05accec1`. See `apps/viewer/README.md` for commands. Private copies of the v0.4 edited projects. Each row: five fresh processes, each immediately replaying once. Offscreen first, then windowed. No OS cache flush. Windowed means ordered on screen, not a presentation guarantee; a spot check showed owl frame 63 with export at 55/96. Both modes count completed editor bitmap updates, not compositor FPS. Frame 0 is mounted on cold starts. Peak RSS excludes encoders and includes prior activity within that process.

Order in paired columns: cold / replay. Coverage lists all five results out of 96. Other fields are medians; startup is entry to first window update, advance is Play to the first completed nonzero frame. p95 is per-run update cost, not time between frames. Times in ms, RSS in MiB. Raw timings retained locally in `target/v041/baseline/{offscreen,visible}.tar.gz`.

| Mode | Scene | Export | Coverage | Startup | Advance | Wall | p95 | Peak RSS | Export time |
|---|---|---|---|---:|---|---|---|---|---|
| Offscreen | Owl | No | 94×5 / 96×5 | 273 | 184/59 | 4008/4008 | 9.8/9.8 | 218/218 | — |
| Offscreen | Owl | Yes | 93,94,93,93,94 / 95,96,96,96,96 | 268 | 194/61 | 4008/4009 | 11.0/11.3 | 234/235 | 4620/4711 |
| Offscreen | Stickman | No | 94,95,94,95,94 / 96×5 | 227 | 152/58 | 4011/4012 | 4.9/5.0 | 199/199 | — |
| Offscreen | Stickman | Yes | 94,95,94,95,95 / 96×5 | 218 | 150/54 | 4009/4009 | 3.2/3.0 | 208/208 | 3969/3925 |
| Offscreen | Chart | No | 94,95,95,95,95 / 96×5 | 185 | 135/58 | 4012/4011 | 7.6/7.9 | 191/191 | — |
| Offscreen | Chart | Yes | 95×5 / 96×5 | 202 | 137/53 | 4009/4009 | 5.7/5.8 | 207/207 | 4110/4007 |
| Windowed | Owl | No | 93,94,94,94,94 / 96×5 | 274 | 181/61 | 4008/4008 | 10.8/10.1 | 218/218 | — |
| Windowed | Owl | Yes | 94,93,93,94,94 / 96×5 | 264 | 190/61 | 4008/4009 | 10.7/10.4 | 237/237 | 4618/4608 |
| Windowed | Stickman | No | 95,95,94,95,95 / 96×5 | 214 | 145/59 | 4013/4012 | 4.7/4.8 | 200/200 | — |
| Windowed | Stickman | Yes | 94,94,95,95,95 / 96×5 | 214 | 149/55 | 4009/4009 | 3.1/3.0 | 208/208 | 3887/3924 |
| Windowed | Chart | No | 95×5 / 96×5 | 187 | 128/58 | 4012/4012 | 7.7/7.6 | 191/191 | — |
| Windowed | Chart | Yes | 95×5 / 96×5 | 196 | 135/53 | 4009/4009 | 5.6/5.8 | 208/208 | 3969/4006 |

## Final playback change · 3be0e97

The first attempt (mounted layout and one staged path) still skipped frame 1 on two of five cold windowed owl plays without export. The first AppKit wait took a median 81.5 ms despite a 41.67 ms frame period. Submitting initial layer changes once before Play also moves pending Core Animation work out of that wait, without draining events or changing deadlines. This improves coverage, not launch speed.

Same protocol and inputs; executable SHA-256 `c1ae27aa1327d1fe775d8ea206e87fff214d7c9824200d8650cd5fd616a49e24`. All 120 runs covered all 96 samples in 4.007–4.013 seconds. All 60 movies decoded to 96 H.264 frames at 24 fps, 1920×1080. Each output included 96 PNGs. All nine source hashes matched. A window spot check showed owl frame 62. Peak RSS medians increased by at most 3.27 decimal MB. Windowed startup increased by 100–163 ms; combined startup and time to first advance increased by 12–37 ms (median of sums). Timings archived locally under `target/v041/after3/`.

| Mode | Scene | Export | Startup | Advance | Wall | p95 | Peak RSS | Export time |
|---|---|---|---:|---|---|---|---|---|
| Offscreen | Owl | No | 411.5 | 60.6/63.0 | 4009.4/4009.7 | 10.9/11.2 | 218.5/218.5 | — |
| Offscreen | Owl | Yes | 407.7 | 60.7/61.4 | 4008.8/4008.6 | 10.8/10.5 | 234.9/234.9 | 4623.0/4613.1 |
| Offscreen | Stickman | No | 323.6 | 51.0/56.2 | 4011.7/4009.6 | 3.7/3.8 | 199.6/199.6 | — |
| Offscreen | Stickman | Yes | 319.1 | 50.9/54.8 | 4009.1/4009.6 | 3.1/3.0 | 207.7/208.0 | 3889.0/3883.9 |
| Offscreen | Chart | No | 290.3 | 49.5/55.8 | 4011.2/4010.4 | 7.2/7.2 | 191.1/191.1 | — |
| Offscreen | Chart | Yes | 282.4 | 49.5/54.2 | 4010.1/4009.4 | 5.6/5.5 | 207.0/207.4 | 3969.5/4109.1 |
| Windowed | Owl | No | 427.5 | 59.6/62.1 | 4009.2/4009.9 | 11.2/11.3 | 221.4/221.4 | — |
| Windowed | Owl | Yes | 426.4 | 58.1/62.2 | 4008.7/4008.2 | 10.6/10.8 | 237.5/237.5 | 4624.4/4611.6 |
| Windowed | Stickman | No | 329.7 | 50.8/57.3 | 4011.5/4011.1 | 4.0/3.8 | 202.3/202.3 | — |
| Windowed | Stickman | Yes | 325.9 | 47.9/55.9 | 4009.4/4009.2 | 3.0/2.9 | 210.5/210.9 | 3888.3/3925.1 |
| Windowed | Chart | No | 304.0 | 49.0/57.1 | 4011.8/4011.0 | 7.2/7.4 | 194.3/194.3 | — |
| Windowed | Chart | Yes | 295.8 | 49.9/54.6 | 4010.0/4009.8 | 5.6/5.7 | 210.2/210.5 | 3969.4/3967.8 |

## Selection spot check · 83f586c

Native 1200×760 content, edited owl in a private copy. Window screenshots after Play (221,630), Back (132,630) and Next (301,630) showed frames 1, 94 and 95 and no selection. Explicit row click (77,391) selected `sky-star-3`. Play, Pause, Back and ruler click (625,677) showed frames 1, 69, 68 and 48, retaining `sky-star-3`. Button clicks used background accessibility input, ruler click used foreground input. These were not live drag tests. The earlier unexpected star selection was not reproduced here.

Automated AppKit traces (`editor-selection`, `target/v041/selection/`): hidden windows hit 16/16 buttons but dispatched 0/16 actions. With `--visible`, four focused windows dispatched all 16 synthetic button clicks (Play/Pause/Next/Back), and 12 ruler events paused and moved 24 → 32 → 48 → 72. Both sizes, empty and sky-star-1 selection, unchanged throughout. Explicit canvas clicks selected sky-star-3 then sky-star-2. No production behavior change warranted.

## Final integration · 95e486e

**Windowed playback met the target in all 12 groups; the combined check failed (exit 1).** The final windowed run took about 4 min 15 s and covered 96/96 in 60/60 plays (4.000–4.012 s), including all 30 with concurrent export. Before optimization, 0/15 cold windowed plays without export reached 96/96. Cold windowed first advance improved by 76–130 ms. Startup increased by 132–192 ms; median entry-to-first-advance increased by 44–78 ms. Windowed peak RSS medians increased by 1.97–4.92 decimal MB. Cold owl export was about 4.62 s, close to the controlled baseline, not an improvement over the preliminary 4.55 s.

**Offscreen playback did not meet the target.** Even with idle sleep inhibited the control took 2 h 16 min, with nine inter-trial gaps over 30 s (104–1786 s). Only 40/60 plays covered every sample; 5/12 groups met the minimum. Playback took 4.008–4.386 s. Several omissions occurred mid-playback, not just at startup. The available traces do not establish why. Treat sustained offscreen performance as unresolved, not as evidence of a visible editor failure. All 60 control movies decoded successfully. Raw control traces are under `target/v041/final/`.

Local outputs (not tracked): `exports/trazempo-v041/{cartoon,stickman,chart}-edited-export/graph.mp4` and sibling `frames/`; the reopened projects are in `*-edited/`.

Rebuilt offline: 66 engine, 74 viewer/editor (including opt-in chart), 20 SDK tests passed. The reference checker reproduced all 816 frames: 240 Hello Scout, 96 and 192 jump, and 96 each for owl, chart and stickman.

### Save, reopen and export

Mounted AppKit controls in detached views drove three fresh v0.4 source copies. The driver captured the save alert and skipped window-only field cleanup. This checks selectors and state, not physical clicks. The original graph and resulting adjustments matched v0.4 byte for byte. Anchors at 36 and 60 held after reopening, with Ease In-Out outgoing at 36 and 48. At frame 48: `wing--1` 40.766341° → 70°, `far-arm` −31° → −11°, `bar-2` Y 497.302204 → 473.302204 px.

All 288 decoded PNG frames matched the edited v0.4 renders and fresh RGBA output. H.264 1920×1080 yuv420p, exact PTS `i/24`, four seconds per movie. Compared each decoded movie frame to its PNG converted to yuv420p (SSIM > 0.995 required per frame).

```
cartoon 96/96 exact timestamps + decoded PNGs vs current renderer and v0.4; SSIM min 0.998564 avg 0.9987699791666667
stickman 96/96 exact timestamps + decoded PNGs vs current renderer and v0.4; SSIM min 0.999087 avg 0.9991516354166667
chart 96/96 exact timestamps + decoded PNGs vs current renderer and v0.4; SSIM min 0.998571 avg 0.9987912708333325
```

### Playback after all changes

Same protocol as above, with `caffeinate -i` to prevent idle system sleep during each campaign; executable SHA-256 `b371afa4112d7706b2393d2dfcd0d7cf8e7603254becb13bc3f7f178347c8de4`. Hits per five attempts (96 samples without export, ≥95 with export); other fields are medians. Paired values: cold / replay. Peak RSS includes earlier process activity, not FFmpeg.

| Mode | Scene | Export | Hits | Startup ms | First advance ms | Wall ms | Peak MiB | Export ms |
|---|---|---|---|---|---|---|---|---|
| Offscreen | Owl | No | 3/4 | 437.2 | 59.9/61.8 | 4009.3/4008.5 | 220.2/220.2 | — |
| Offscreen | Owl | Yes | 2/2 | 496.3 | 65.0/72.0 | 4012.3/4008.8 | 236.5/236.7 | 9357.4/6900.1 |
| Offscreen | Stickman | No | 5/4 | 336.0 | 51.0/57.3 | 4011.5/4011.9 | 201.3/201.3 | — |
| Offscreen | Stickman | Yes | 2/3 | 317.3 | 50.4/57.9 | 4018.7/4013.1 | 209.2/217.3 | 6793.9/5750.5 |
| Offscreen | Chart | No | 5/3 | 312.1 | 50.1/56.3 | 4011.6/4012.0 | 192.6/192.6 | — |
| Offscreen | Chart | Yes | 2/5 | 283.1 | 49.1/61.2 | 4021.1/4012.2 | 208.5/208.6 | 7201.3/6253.1 |
| Windowed | Owl | No | 5/5 | 452.0 | 60.8/61.5 | 4008.4/4008.5 | 223.0/223.0 | — |
| Windowed | Owl | Yes | 5/5 | 455.7 | 60.6/61.2 | 4008.1/4008.2 | 239.2/239.5 | 4618.9/4606.6 |
| Windowed | Stickman | No | 5/5 | 377.0 | 53.1/55.7 | 4010.4/4010.8 | 204.3/204.3 | — |
| Windowed | Stickman | Yes | 5/5 | 364.1 | 52.4/55.3 | 4009.3/4009.3 | 212.5/212.8 | 3886.7/3882.6 |
| Windowed | Chart | No | 5/5 | 334.3 | 51.7/55.8 | 4011.2/4010.6 | 195.6/195.6 | — |
| Windowed | Chart | Yes | 5/5 | 328.1 | 51.1/53.6 | 4009.6/4008.7 | 211.7/212.0 | 3970.0/4006.0 |

### Interrupted offscreen series

The first final-build offscreen series took 1 h 33 min. Six consecutive-trial gaps exceeded ten minutes (607–1091 s). The largest measured playback interval was 4.081 s; an export took up to 10.289 s. Eight of twelve groups met the threshold. Both cold and replay concurrent exports fell short for the owl and chart (3/5 each). The interruptions are observable; their cause is not established. Keep this series separate from the idle-sleep-inhibited control; do not pool the samples. Local traces: `target/v041/interrupted/offscreen.tar.gz`.

### Limits and open review

- Screen checks are spot checks, not compositor measurements. The historical selection change did not recur. Compact panels and clipboard payloads were checked offscreen; live context was checked at 1200×760. The project name may require inspector scrolling at minimum size.
- Closing during export removed staging without publishing. Tests used write limits (EFBIG), not an exhausted filesystem (ENOSPC). Cancellation may wait for the PNG permission pass on slow storage. The close tests exercise both sides of publication, not a forced race at the exact rename.
- S5: the independent check covered 1,500 ordinary operations before the outer-whitespace correction. The three size-limit tests and seven history tests passed afterward. The native review rejected the timing assertions: the graph samples seconds, but keys use normalized progress (`animation.rs:200`, 2 s / 4 s = 0.5). Authority was released with explicit permission; the rejection remains. This is not release approval.
