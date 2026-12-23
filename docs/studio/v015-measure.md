# Trazempo v0.15 · S3 — The Last Lantern performance

Frozen [S2 film](v015-film.md), `fd691f056e0bdda5cbadc572439462b11b245a9f`. The [S1 Option B limits](v015-baseline.md) are unchanged. **Option B is not met:** all six Play startups and all three warm audio preparations miss their budgets; cold #3 also has sampled moving-picture stalls. Stage throughput and successful export do not override those failures. No optimization, recovery test (S4), or exported-cue fidelity decision (S5) was made here.

## Setup and method

- Mac17,3 / Apple M5 arm64, 10 CPU cores, 24 GiB, macOS 27.2.1; Cargo/rustc 1.100.1, Skia 0.159.0, FFmpeg/ffprobe 9.0.2. Native Play used the T1 release binary (`c63a79ee1138a706c4f5ab981ee52f64bbbb627c99e424691cf6895e2509f6f4`): the editor, pose crate, Cargo manifest and lock are identical between its `7d2406e` source and `fd691f0`. The auxiliary release stage runner was built separately from the archived `fd691f0` source with a local Skia archive; neither executable was instrumented for internal picture presentation. `target/v015-base` and `target/v015-film` are read-only inputs to this measurement.
- Isolated input: `target/v015-measure/project`, copied from `target/v015-film/project`. 1920×1080 / 24 fps, 5,760 exposures, 240 s, 16 shots, 15 hard cuts and 39 synthetic cues. The frozen lock, all 51 files per copy, exact placement of 11,520,000 stereo PCM sample frames in the prior native mix, and unchanged authored inputs are independently checked. The prior mix is fixture evidence, not a capture of sound reaching a speaker in S3.
- Cold is the first pass in a fresh process, **not** cold disk, OS or audio hardware. Warm is the second pass in the same PID, without editing or reopening; it does not imply cache hits. Timed workloads ran serially. Each stage pass reloads graphs and rebuilds audio; each native Play recreates the transport and frame worker; each native export starts a new FFmpeg. Launch → first paused AX read is separate. Play starts at global 0, with no cut-preseeks (unlike the T1 A6 control); warm seeks back from EOF to 0 and settles before Play. Export PIDs have not played the film. Outside load and audio-device state were not controlled.
- Offline stages: buffer reserve/zero, `Graph::sample` and editor `render_at` (which also does shape/paint work), in order for **every** frame. Times are monotonic wall time, with individual and combined stats; `p50` is median, `p95` nearest rank. The sum is formed per frame before taking percentiles. `Sequence::audio_mix` and audible `AudioTransport::for_sequence` are measured once per pass; the latter materializes the full WAV but does not start the device. Preflight and individual workspace loads are separate. This is not presentation latency nor a pure Skia benchmark.
- Native Play: PID-specific AppKit AX press, ScreenCaptureKit captures only that editor window (1180×782, 1920×1080 75 Hz display, crop 812×456, requested 30 Hz). Raw rows retain PTS/arrival/callback cost/status, changing canvas and label indexes and RGB deltas; only opening/ending stills and distinct button crops are saved. Vision identifies the visible `Pause` transition. Startup = request → first changed canvas bytes; also report the first meaningful change (≥371 pixels with any RGB-channel delta ≥4, same as T1). AX reads displayed frame/button about every 0.2 s until automatic EOF; editor RSS about every 0.95 s. No pause or seek occurs during the full traversal. AX reads are undersampled; neither AX jumps nor screen-capture label deltas enumerate frames actually dropped by the editor or compositor.
- Motion windows were fixed before the run: shot-local **[4,10) s** for every shot; all cuts, the full clock and static intervals are reported separately. A separate ordered render projects each frame to 812×456 (nearest) and checks the same adjacent-change threshold: 14 windows qualify with ≥95% of expected changes; `dark` (3/144) and `home` (0/144) do not. Nearest projection does not match native filtering exactly; small changes in `dark` are especially threshold-dependent. Align windows to the median active AX host timestamp minus global frame/24 (not an audio-sync measurement). For the visible gate report worst transition rate and longest inter-change interval, conservatively including a single interval to each window edge. If a complete-sample gap overlaps >100 ms of a window, that window is unscorable, not passed or counted as an app stall; raw observations remain recorded.
- Native export: monotonic AX request → first file observation after atomic publication; interval between negative/positive probes (~0.2 s). Includes preflight, mix/PCM, 5,760 native rasterizations, H.264/AAC and publication. The separate RSS peaks are sampled per editor/child FFmpeg, and combined is the largest simultaneous sum, not the sum of each peak. Shared pages may be double-counted, spikes between samples may be missed, WindowServer/GPU excluded. The 15–30 / 90–105 s bands are editor-only in Play, combined in export (for exports <105 s, equal-duration 10–25% / 70–85% bands). A >256 MiB rise flags investigation, not a leak diagnosis.

## Offline stages and audio

All rows are ms, p50 / p95 / max, three new processes with immediate same-process repeats. Audio cells are mix + transport = total (single observation); thresholds B are 33/28 ms p95, 65/55 ms max, 500/250 ms audio, cold/warm.

| Pair / pass | Buffer | Evaluate | Raster | Combined | Audio preparation |
|---|---:|---:|---:|---:|---:|
| 1 cold | .033/.037/.395 | .001/.002/5.425 | .480/.581/4.344 | .515/.620/9.835 | 291.546 + 26.694 = 318.240 ✓ |
| 1 warm | .034/.038/.435 | .001/.002/.024 | .489/.587/2.560 | .524/.626/2.597 | 290.520 + 25.033 = **315.553 ✗** |
| 2 cold | .034/.039/.522 | .002/.003/.133 | .495/.676/21.577 | .530/.720/21.807 | 305.187 + 26.142 = 331.329 ✓ |
| 2 warm | .033/.038/.373 | .002/.002/.072 | .488/.584/3.130 | .523/.624/3.197 | 295.191 + 24.600 = **319.791 ✗** |
| 3 cold | .034/.041/2.056 | .002/.003/.388 | .494/.709/2.768 | .529/.753/3.593 | 293.625 + 26.023 = 319.647 ✓ |
| 3 warm | .035/.046/.327 | .002/.003/.220 | .506/.724/5.985 | .543/.781/6.061 | 320.454 + 26.127 = **346.580 ✗** |

All six combined p95/max **pass**. Worst is cold #2 at global 1646 (`break`, 21.807 ms, 21.577 ms raster), next 1645 (13.730 ms) and 1340 (10.997 ms). Cold #1 frame 3476 (`release`) has the evaluation outlier (5.425 ms, combined 9.835 ms); worst warm at 5306 (`quay`, 6.061 ms). No cause attributed to these isolated spikes. Open 1.659–1.805 ms, preflight 3.451–4.617 ms, largest graph/workspace load 0.580 ms. Total timed frame work 2.953–3.236 s per pass, stage process 6.61–7.07 s for two passes and 120.2–120.5 MiB peak RSS. Unlike silent A6 (~14.3 ms median raster but effectively zero audio setup), this film is far cheaper to draw yet substantially costlier to prepare for audible Play. Mixing accounts for the bulk of warm audio failures; no track reuse was forced.

## Native Play, cold and warm

All six plays went from native frame 0 to automatic EOF at 5759. The six opening crops matched each other exactly, the six ending crops matched each other exactly, and the opening and ending differ. Launch → first paused AX read was 0.515 / 0.306 / 0.572 s (see `play-*.log` for the separate opening measurements). B startup is ≤750 / ≤550 ms; all six **fail**, even using the earliest byte change rather than waiting for meaningful motion. Button `Pause` was visible 0.568–2.835 s after request; it is not playback onset.

| Pair / pass | First byte / meaningful change (ms) | Request → EOF (s) | Complete samples / observed label changes | Min changes/s / max inter-change (ms), covered moving windows | Editor peak; early → late median (MiB) |
|---|---:|---:|---:|---:|---:|
| 1 cold | 2062 / 2062 ✗ | 242.311 | 6988 / 5756 | 23.83 / 81.0 | 328.0; 282.9 → 224.2 |
| 1 warm | 1891 / 2027 ✗ | 242.394 | 6398 / 5256 | 23.33 / 82.2 | 325.6; 317.7 → 222.1 |
| 2 cold | 2117 / 4266 ✗ | 244.568 | 7122 / 5754 | 23.83 / 77.5 | 258.0; 216.9 → 197.3 |
| 2 warm | 1868 / 2346 ✗ | 242.562 | 7054 / 5752 | 23.83 / 78.9 | 262.3; 191.8 → 186.0 |
| 3 cold | 2248 / 2248 ✗ | 242.565 | 6947 / 5625 | 23.67 / 136.1 | 329.8; 204.8 → 176.8 |
| 3 warm | 1768 / 2273 ✗ | 242.578 | 6886 / 5614 | 23.67 / 91.1 | 270.0; 174.8 → 172.4 |

- **Cadence/window B:** ≥22/23 changes/s and ≤170/125 ms cold/warm. Every covered fixed moving window meets both. Unscorable: #1 warm `watch` and `ratchet`; #2 warm `narrows`; #3 cold `narrows`; #3 warm `narrows` and `quay`. #1 warm's raw 3.848 s callback gap is not a 3.848 s observed app stall: during that gap AX advanced from 155 to 250 (~5 frames per read). Other largest complete-sample gaps: #1 cold 45.9 ms; #2 cold 72.5 ms, warm 100.9 ms; #3 cold 1216.4 ms, warm 1019.9 ms. Catch-up, compositing and capture undersampling are not separated by counts alone. `5759 − observed label changes` is **unobserved**, not a dropped-frame count. Exact app/compositor drop totals and audible start/sync are unknown.
- **Observed moving stalls (outside/inside the fixed windows):** #3 cold `tiller` held both canvas and counter for **at least 879.6 ms** (174.400–175.280 s) with repeated *complete* captures; the independent reference is moving on 22/22 corresponding exposures. The total interval between counter changes was 2.136 s, but it includes capture loss and is not all confirmed stall. The concurrent AX request took 2.002 s and returned at 4208 after the last successful read at 4155. #3 cold also held both for **213.1 ms** in `narrows` (183.634–183.847 s, 6/6 expected changes), despite that window not scoring as a whole. Both confirmed sampled holds exceed B's cold 170 ms limit. The run recovered and finished; these are not baseline static holds. Capture time and AX linkage do not isolate the cause; #3 cold had a 237.9 ms worst capture callback, and #3 warm 161.3 ms. No equivalent sampled moving hold exceeded the warm bound in the other traces, but incomplete windows remain unknown.
- **Static material vs stalls:** near 202–205 s the cold #1/#2/#3 and warm #2 traces show ~3.14–3.17 s between meaningful picture changes in `dark` while the counter advances. `home` starts at 223 s and is effectively still by reference. In five passes the last meaningful change is near that cut and there are 405–407 visible counter transitions after it. Warm #3 has extra late significant samples even though its opening/ending match the others; do not treat the static shot's delta counts as verified motion or a stall. The raw strongest picture changes and AX brackets at all 15 cuts per pass are kept separately from window rates. They are time-near-cut observations, not verification of the exact first displayed frame after each cut.
- **RSS:** peak editor sample 329.8 MiB; no +256 MiB trend signal (late medians lower in all six). Native Play traces occupy ~17 MiB total, not a four-minute raw video recording. The same-PID lifetime RSS peaks via `wait4` are separate from timed windows. The startup worst case (#2 cold, 4.266 s to meaningful change) and the `tiller`/`narrows` stalls merit S6 follow-up. Audible playback schedules a 1.5 s device-clock lead in `apps/viewer/src/audio_transport/macos.rs` (`start_deadline`); that is a known part of the path, not a measured decomposition or a complete explanation for the worst case. Time mix/materialization, device prepare/schedule, first presented picture and actual present/drop events separately in S6, then rerun long film and A6. Do not optimize based solely on the offline raster maxima.

## Native export

All six publications pass B (≤210 s cold / ≤180 s warm, ≤1,200 MiB combined). The suffix is the application’s exclusive sibling publication order under `target/v015-measure/`; keep **all six** `sequence.mp4` files. For S4 preserve `target/v015-measure/project-export/sequence.mp4` as the prior output; for S5 start with that cold export and `target/v015-measure/project-export-2/sequence.mp4` (same-PID repeat). Reuse a fresh fixture copy for destructive recovery cases, not either frozen input.

| Pair / pass | Output directory | Publication interval (s) | Editor / FFmpeg / combined peak (MiB) | Early → late combined median (MiB) |
|---|---|---:|---:|---:|
| 1 cold | `project-export` | (40.188, 40.429] | 146.4 / 252.9 / 372.7 | 357.5 → 324.1 |
| 1 warm | `project-export-2` | (106.517, 106.746] | 103.8 / 256.2 / 358.8 | 316.7 → 313.9 |
| 2 cold | `project-export-3` | (47.388, 47.613] | 148.4 / 265.7 / 413.5 | 331.1 → 335.5 |
| 2 warm | `project-export-4` | (114.219, 114.448] | 109.9 / 256.0 / 365.9 | 314.1 → 312.2 |
| 3 cold | `project-export-5` | (39.871, 40.113] | 147.4 / 265.3 / 404.6 | 345.2 → 334.0 |
| 3 warm | `project-export-6` | (38.127, 38.359] | 115.8 / 265.4 / 381.1 | 379.6 → 341.2 |

ffprobe decoded **5,760 video frames** per file (H.264, 1920×1080, 24 fps) and reported AAC stereo 48 kHz and 240 s. All six files are 7,858,229 bytes with SHA-256 `405299537050c2725a4354a8d8f8f6783a75b093be0f39c1c5a9a1e14d6752db`; bytes are consistent, not a reference-matched picture or cue/sync verdict. No RSS trend warning (largest sampled rise +4.4 MiB). Two repetitions were >2× slower than their first passes despite small buffer/evaluation/raster work; cause unisolated. Do not treat the fast pair as a throughput promise or infer that 'warm' was a cache hit. These runs do not explain the earlier A6 timeout.

## Reproduction and retained evidence

From the repository root with T1/T2 evidence available. Commands below expect a **new** scratch directory: do not overwrite this run. To repeat while keeping it, use a fresh scratch root in the paths below, point `m` inside the scratch copy of `run.sh` at that root, and keep the scratch root a sibling of `v015-base` so `native.py` can find the T1 editor. No new build or edit to the native shipping source is needed.

```sh
m="$PWD/target/v015-measure"
mkdir -p "$m/source"
git archive fd691f0 apps/viewer crates/trazempo-pose Cargo.toml Cargo.lock | tar -xf - -C "$m/source"
cp -R target/v015-film/project "$m/project"
cp -cR target/v015-film/cargo-home "$m/cargo-home"
cp -cR target/v015-film/cargo "$m/cargo"
# Copy the evidence scripts from this run, including the adapted stage example at
# $m/source/apps/viewer/examples/v015-stages.rs; originals in target/v015-base stay intact.
PYTHONPATH=sdk/python python3 -B -m examples.v015_film.verify target/v015-film/project "$m/project" target/v015-film/proof/mix.s16le > "$m/fixture-verified-before.log"
shasum -a 256 target/v015-base/cargo/release/trazempo-editor
git diff --exit-code 7d2406e fd691f0 -- apps/viewer crates/trazempo-pose Cargo.toml Cargo.lock
nohup /bin/bash "$m/run.sh" > "$m/queue.log" 2>&1 < /dev/null & echo $! > "$m/queue.pid"
# After queue complete (no timing overlap):
python3 -B "$m/summarize.py" > "$m/summary.log"
python3 -B "$m/verify_movies.py" 6 > "$m/movies.log"
PYTHONPATH=sdk/python python3 -B -m examples.v015_film.verify target/v015-film/project "$m/project" target/v015-film/proof/mix.s16le > "$m/fixture-after.log"
/bin/bash "$m/check.sh" > "$m/numerical-check.log"
```

`run.sh` gives exact offline builds, timing commands and measurement order; `plan.txt` is the preregistered window and procedure note. Stage/preview/export all have distinct raw logs; `numerical-check.log` independently recomputes stage counts and maxima from the CSV, checks the frozen-source diff, and hashes the native opening/ending pairs. `summary.log` gives each motion window, strongest sampled picture change near every cut, the bracketing AX global frames, distributions, worst intervals and per-shot RSS medians. `play-{1,2,3}/{first,repeat}/` retains bounded native stills/PTS/pixel deltas and AX and RSS traces, not fullscreen or private input. `export-{1,2,3}/` retains action and RSS traces with publication logs alongside. Native Play deadlines are 258 s from Play or 278 s per probe, native publication 230 s per attempt. No native invocation timed out or was abandoned; coverage failures and confirmed stalls are included above, not discarded from the attempt log. The initial fixture command failed (`ModuleNotFoundError: trazempo`, `fixture-before.log`/terminal); setting `PYTHONPATH=sdk/python` made the exact fixture verifier pass before measurement. The Swift build emitted an AppKit activation deprecation warning but succeeded; actual PID/window targeting is verified in the probes.
