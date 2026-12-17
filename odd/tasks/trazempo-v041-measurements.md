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
