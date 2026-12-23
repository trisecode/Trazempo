# Trazempo v0.15 · S4 — The Last Lantern workflow recovery

**S4 passed on one isolated run.** The release editor navigated the four-minute film, canceled a live export without publishing it, handled a missing encoder, and reopened the untouched montage and published a new MP4 alongside two existing copies. This is E3 recovery/publication evidence and the recovery part of P2, not an exported picture/sync verdict or a revision of the [S3 performance result](v015-measure.md).

## Setup

Mac17,3 / Apple M5 arm64, macOS 27.2.1; FFmpeg/ffprobe 9.0.2. Used the existing [S3 release editor](v015-measure.md) at `target/v015-base/cargo/release/trazempo-editor`, SHA-256 `c63a79ee1138a706c4f5ab981ee52f64bbbb627c99e424691cf6895e2509f6f4`. No new editor build, engine change, instrumentation or optimization.

The runner copied `target/v015-film/project` into a writable `target/v015-recovery/run-04/project`. It separately seeded `run-04/project-export/sequence.mp4` and `run-04/project-export-2/sequence.mp4` from the matching S3 directories. The frozen project and both S3 MP4s were opened only for read/copy/compare. The editor received only the scratch project path. Controls were sent through macOS Accessibility to the native Sequence Editor window of the just-launched PID; no broadcast input or other process was targeted.

## Actions and observations

| Case | Control and observed result |
|---|---|
| Cut seeks | Set the **Global frame** field and confirm (Return). Tested `cut−1` and `cut` for each of the 15 frozen cuts. All 30 global/shot/source-local readings matched the freeze, e.g. 287 `watch` local 287 → 288 `ratchet` local 0 and 5351 `quay` local 383 → 5352 `home` local 0. Repeated all 30 checks after reopening. |
| Backward scrub | Used the timeline ruler’s native accessibility **decrement** action 19 times, not repeated edits to the seek field. The readout descended from 5352 via 5064, 4776, 4488, …, 168 to 0, traversing all earlier shots in reverse order. Exact runtime global/local labels are in the receipt. This tests the ruler’s committed seek, not mouse-drag tracking or continuous repaint while dragging. |
| Mid-scene Play/Pause | Sought 3696 (`path`, local 168) and pressed **Play**. Button became **Pause** at the requested start, exposure advanced to 3744 (`path`, local 216), and pressing **Pause** held 3744 for the 350 ms follow-up read. This was not a visual cadence or audible-output test. |
| In-progress cancel (PID 5646) | Pressed **Export MP4**; did not cancel at mere button transition. Waited for `Exporting snapshot · 9 frames` with **Cancel Export** active and a 48-byte MP4 in a hidden private stage; the next public destination did not exist. Pressed **Cancel Export** and read `Export stopped: Export canceled`; the button returned to **Export MP4**. At completion only the two seeded publications existed, both byte-identical to their references (`cmp` exit 0), and there was no stage directory or direct FFmpeg child (`pgrep` exit 1). Closed via the native close button; editor exit 0. |
| Safe failure (PID 5771) | Reopened the same project with the editor’s `PATH` pointing only to an empty scratch directory. Native export reported `Export stopped: Cannot start FFmpeg (check PATH): No such file or directory (os error 2)` and returned to idle. No new published path or leftover stage; both prior copies still `cmp`-equal. Native close: exit 0. No global PATH, encoder binary, permissions or input assets changed. |
| Reopen and export (PID 5816) | Restored a normal encoder PATH by starting a fresh editor, reopened the same project at global 0, and repeated the 30 boundary seeks. **Export MP4** reported `Exported: …/project-export-3/sequence.mp4`, leaving both occupied sibling destinations intact and no stage. Native close: exit 0. About 127 s from the export command receipt to the published status; this one workflow run is not a throughput benchmark. |

## Identity checks

The existing freeze verifier passed before and after: **51 files identical** to the lock in each project, including scene graphs, the sequence manifest (16 ordered scene/source IDs and their half-open trims), audio manifest and prepared WAVs (39 cue ranges). The verifier also matched the existing S2 native PCM proof to the 11,520,000-sample-frame frozen grid; no new PCM capture was made. Reopening the scratch directory does not require an edit, Save Copy, or repair step.

`ffprobe -count_frames` decoded **5,760 video frames** (H.264, 1920×1080, 24 fps), with a 240.000000 s file and AAC stereo at 48 kHz. The recovered 7,858,229-byte MP4 compared byte-for-byte to **both** seeded originals; all three share SHA-256 `405299537050c2725a4354a8d8f8f6783a75b093be0f39c1c5a9a1e14d6752db`. Consistency with earlier exports does not prove those exports match the intended frames or cues (S5).

## Reproduce and inspect

From the repository root on a logged-in Mac with native Accessibility permission, the existing release editor, frozen fixture, S2 PCM proof, both S3 exports, Python 3 and working FFmpeg/ffprobe. Use an **unused** `run-NN` name; the runner refuses to replace an existing directory. It runs sequentially and checks every editor exit. The local evidence scripts live under the ignored `target/` tree; retain that tree alongside this report.

```sh
r=target/v015-recovery
swiftc -O "$r/control.swift" -o "$r/control"
python3 -B "$r/run.py" run-05 > "$r/run-05.log" 2>&1
```

- `target/v015-recovery/run-04.log`: native PID/action/status receipts, subprocess exits, freeze verifier, `cmp` and raw ffprobe output. `target/v015-recovery/exit-status.txt` records the foreground runner exits and the independent comparison. The `run-04/*-editor.log` streams are retained separately (empty: user-facing export statuses came from the native window, not stderr).
- `target/v015-recovery/run-04/project/`: reusable verified project. `project-export/` and `project-export-2/` alongside it are protected test baselines, not the S3 reference paths. `target/v015-recovery/run-04/project-export-3/sequence.mp4` is the recovered movie. `run-04/ffprobe.json` is its raw probe data.
- `run-01.log`–`run-03.log` retain setup failures. AX slider value-setting alone did not dispatch a seek, the trial PID-posted drag did not move the ruler, and assuming a one-frame AX decrement was wrong (it moved about 288 frames). The successful run uses the ruler’s actual decrement semantics and validates the resulting timeline positions. These were control-adapter failures, not confirmed product defects; each editor closed normally.

**Limits:** No new product defect was observed on the completed path. The public-path and stage checks were observations around the cancel/failure/finish states, not filesystem tracing. This did not test force-quit, disk-full, an encoder that crashes midstream, cancellation at the publication race boundary, slot exhaustion, or editing during export. No new RSS trend, compositor-drop, acoustic measurement or frame/cue fidelity verdict; see [S3](v015-measure.md) for performance evidence and keep S5 separate.
