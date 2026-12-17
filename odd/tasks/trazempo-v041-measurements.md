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
