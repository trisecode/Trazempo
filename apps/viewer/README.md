# Edit Trazempo poses on macOS

`trazempo-viewer PROJECT` opens a native Scout viewport. Pass the project directory containing `scene.json` and optional `edits.json`, not the Python source or the generated SVG. You can correct the pose and save a new project without changing the source or re-running Python.

## Open a project

From the repository root on a Metal-capable Mac with Rust/Cargo and Xcode command-line tools:

```sh
cargo build --locked --manifest-path apps/viewer/Cargo.toml --bin trazempo-viewer
apps/viewer/target/debug/trazempo-viewer /path/to/project
apps/viewer/target/debug/trazempo-viewer --help
```

The first build downloads Rust dependencies from crates.io and a native Skia archive from GitHub Releases. On Apple silicon, the locked Skia version uses [this 0.159.0 archive](https://github.com/rust-skia/skia-binaries/releases/download/0.159.0/skia-binaries-3efd44b091e3bab76a56-aarch64-apple-darwin-ganesh-gl-jpegd-jpege-metal-pdf.tar.gz). Allow GitHub's release-asset redirect too. If the download fails, restore access and retry; rust-skia may otherwise fall back to a much slower Skia source build. No manual Skia install is needed when the archive is reachable.

The viewer opens paused at frame 0. The title shows the current and final frame indices, and the shortcuts stay visible below the canvas.

| Key | Action |
| --- | --- |
| **Space** | Play or pause. Playback stops at the end; press again to play from frame 0. |
| **← / →** | Pause and move back or forward one frame at 24 fps. Steps stop at the first and last poses. |
| **R** | Return to frame 0 and pause. |
| **Drag a joint** | While paused, drag the shoulder, elbow, or wrist handle horizontally. The pose updates as you drag; release to keep the correction. |
| **Esc** | Cancel the current drag. Losing window focus or changing playback also cancels it. |
| **⌘Z / ⇧⌘Z** | Undo or redo one completed drag. |
| **C** | Compare against the authored pose with all corrections hidden. Press again to resume editing. |
| **⌘S** | Save applied corrections and the source's existing edits to a new sibling project. |

A rightward drag adds half a degree per window point to the selected joint's local rotation. Corrections fade to zero within 10% of the action on either side, clipped to the action ends, and follow the same relative time after retiming. Each completed drag uses one of the project's 32 edit slots. An invalid drag leaves the pose and history unchanged.

Save creates `PROJECT-edited` beside the resolved source, using `PROJECT-edited-2` and higher if the name is taken. The footer shows the saved path or an error. Comparison only changes what's on screen; it does not change what gets saved. A copy requires at least one applied correction from this session.

### Try the corrected wave

With Python 3.9+, generate the demo and open it using the binary built above. Pause at frame 24 of the two-second wave to inspect the peak wrist correction.

```sh
scratch=$(mktemp -d)
CARGO_TARGET_DIR="$scratch/target" cargo build --locked --bin pose
PYTHONPATH=sdk/python PYTHONDONTWRITEBYTECODE=1 \
  python3 examples/wave.py --pose "$scratch/target/debug/pose" "$scratch/wave"
apps/viewer/target/debug/trazempo-viewer "$scratch/wave/wave-2s"
```

## Render the Scout short

`scout-frames PROJECT` renders *Hello Scout* with the saved pose corrections, without opening a window or touching the project. Use a ten-second Scout wave project with the standard pivots and an authored lift and wave. The right arm follows that project; the walk, expression, and camera are staged by the short.

```sh
cargo build --locked --manifest-path apps/viewer/Cargo.toml --bin scout-frames
apps/viewer/target/debug/scout-frames --help
```

The frame stream is headerless, top-down RGBA8 at 1920 × 1080 and 24 fps. Legacy projects use exactly 240 opaque frames, sampled from `0` through `239/24` seconds. With `motion` or body edits, the viewer and exporter instead share a letterboxed 16:9 Skia raster stage, centered on Scout's (149, 171) pivot. The exporter writes `ceil(duration × 24)` frames, without handles or a duplicate endpoint. Try `apps/viewer/target/debug/trazempo-viewer target/scout-v02/jump-4s` from the repository root. The first frame is intentionally transparent over the landscape. Pipe stdout to a raw-video reader configured with these parameters. Keep diagnostics on stderr and write generated media to a new directory outside Git.

## Preview and export v3 graph scenes

Use the graph-specific binaries for a directory containing `graph.json` and optional `graph-edits.json`. They read but do not change the project. Both apply the saved graph edits and print one warning per missing edit target to stderr. Neither uses Scout artwork or the legacy project format.

```sh
cargo build --locked --manifest-path apps/viewer/Cargo.toml --bin graph-viewer --bin graph-frames
apps/viewer/target/debug/graph-viewer /path/to/graph-project
```

The macOS preview starts paused at frame 0. **Space** plays or pauses; **← / →** pause and step one frame at the scene's FPS, clamped to the first and last exported frames; **R** restarts at frame 0 and pauses. Playback holds the last frame until the scene ends; play from the last frame starts over. The viewer centers the whole canvas without cropping or stretching, with bars as needed. The background behind the scene and the bars are window chrome, not exported pixels.

`graph-frames PROJECT` opens no window and writes only raw video to stdout. Use the canvas width, height, and integer FPS from `graph.json` when decoding:

- Each frame is exactly `width × height × 4` bytes: tightly packed, top-down **premultiplied RGBA8**, without a header or row padding. These are the same native pixels passed to the preview before display scaling and compositing.
- Frames are sampled at `index / fps`, beginning with index 0 and stopping strictly before `duration`. A 4 s scene at 24 fps produces 96 frames, ending at `95/24` s, with no duplicate endpoint.
- Transparent pixels are composited over transparent black; for example, half-alpha red is `(128, 0, 0, 128)`. Raw `rgba` describes the channel layout, not the alpha convention. Author an opaque canvas-filling background for an opaque video, or unpremultiply before writing a straight-alpha format such as transparent PNG.

For an **opaque** 1920 × 1080, 24 fps graph, this Bash example writes new PNGs and an MP4 in a fresh directory:

```bash
set -o pipefail
out=$(mktemp -d)
apps/viewer/target/debug/graph-frames /path/to/graph-project | \
  ffmpeg -nostdin -v error -xerror -n -f rawvideo -pixel_format rgba \
    -video_size 1920x1080 -framerate 24 -i pipe:0 \
    -map 0:v -c:v png -start_number 0 "$out/%03d.png" \
    -map 0:v -c:v libx264 -crf 17 -pix_fmt yuv420p -movflags +faststart "$out/graph.mp4"
```

## Open the v3 graph editor on macOS

```sh
cargo build --locked --manifest-path apps/viewer/Cargo.toml --bin trazempo-editor
apps/viewer/target/debug/trazempo-editor /path/to/graph-project
```

`trazempo-editor PROJECT` also opens a [sequence](../../docs/sequence.md) when the directory contains `sequence.json` instead of `graph.json`. The editor resolves its global frame to the trimmed source exposures and shows saved shot corrections, including both sides of a transition. A single graph takes precedence if both files exist.

Pass a project directory containing `graph.json` and, optionally, `graph-edits.json`. The editor opens at frame 0 with the layer hierarchy, project properties, and a frame ruler. Use **−**, **+**, and **Fit** above the canvas to inspect the scene. The canvas stays centered as you resize; zoomed content clips at the canvas pane. The zoom percentage is display points per native pixel.

Click a painted object to select the frontmost visible, unlocked layer at that pixel. Click empty canvas space to clear it. The Layers pane scrolls to the selected row, the Inspector shows its exact ID, and the canvas outlines its painted bounds. Click a layer or group name directly, or click **Select Parent** in the Inspector to move from a detail (such as the owl’s wing feathers) to its group.

Scroll the Layers pane horizontally to read long names, or secondary-click a name and choose **Copy Layer Name**. In the Inspector, the layer ID and project name are read-only selectable text: click the text, then use **Edit → Select All** and **Copy** for the full value, or **⌘→** to read the end. Scroll down in the Inspector to reach the project name when the window is short.

Click **H** beside a layer to hide it or **L** to lock it. Both apply to descendants. Locked layers stay visible but neither they nor their descendants can be selected; clicking through them can select paint behind them. Toggle the original button off to restore availability. These settings last only for the current window and are not included in saved copies. Selection, visibility, and zoom do not affect `graph-frames` output.

Use **Back 1** and **Next 1** to pause and step by one frame. **Play** becomes **Pause** during playback; playback stops on the last exported frame, and playing again from there starts at frame 0. Click or drag the timeline ruler to pause and scrub; dragging past either end holds the first or last frame. The four-second owl scene spans frames **0–95 at 24 fps**.

Select a layer to show its X, Y, Rotation, Scale, and Opacity lanes. Generated motion keys appear as mint squares in the upper half of a lane; manual adjustment keys appear as amber bars in the lower half, even when both are at the same time. Lanes show the selected node’s own keys, not inherited motion. The canvas and selection outline follow the current frame.

### Adjust the current pose

Pause on the frame to edit and select a visible, unlocked layer. For the owl, scrub to frame **48** and select the `wing--1` group in Layers. Drag the **+** at its pivot to move it, the **circle** to rotate it, or the **square** to scale it uniformly. The controls follow the authored pivot, even under a rotated or scaled parent and at different zoom levels. If the pivot is outside the canvas pane, use the Inspector instead.

In the Inspector, type a local **X** or **Y** (parent-space pixels), **Rotation** (clockwise degrees), **Scale** (uniform multiplier), or **Opacity** (0–1), then press **Return**. Unlike world values, these do not include a parent’s transform or opacity. Invalid input shows an explanation and restores the previous value.

Release a drag to create an adjustment key at the playhead. One drag is one undoable action, including both channels of a diagonal move. Press **Esc** before releasing to cancel. **Undo** and **Redo** step through completed actions. The editor replaces an existing key at the same time without changing its curve; otherwise it adds a linear key. Like existing graph adjustment tracks, a lone key holds its delta throughout the clip. Closing the editor discards adjustments not saved to a copy; `graph-frames` always uses the files on disk.

### Move an arm target

1. Pause on the frame you want to adjust. In **Edited**, click the visible hand or cup, then click **Arm Target** next to **Select Parent** in the Inspector. This selects the nearest arm controller above the picked layer; clicking the canvas still selects the painted object normally.
2. Drag the **+** handle, or enter local **X** and **Y** in the Inspector and press **Return** in each field. The handle marks the requested target, not the solved wrist. Rotation and scale are unavailable on the controller. The resulting X/Y keys use the same **Manual Keys** panel as other adjustments.
3. Step or scrub to review the pose. Use **Undo / Redo** or **Compare** to check the change, then **Save Copy** and reopen the saved sibling to continue editing.

### Adjust a planted foot

1. Pause in **Edited**. Click the painted foot and choose **Foot Target** next to **Select Parent**. You can also select the leg controller directly in the layer tree.
2. Drag **+**, or enter **X** and **Y** in the Inspector. These values are in the hip parent's coordinates (the scene if the hip is a root). The handle marks the requested target, not the solved ankle. Rotation and scale aren't available on the leg controller.
3. Select the hip in the layer tree to adjust the body without moving the held target. A hip edit that collapses the sampled pose is rejected. Select the hand and choose **Arm Target** to adjust its wrist on the same rig.

Use **Undo / Redo**, **Compare**, and **Save Copy** as for arm edits. Keep the rig IDs and use `edits_from` when regenerating from Python (see below). See [leg controls](../../docs/characters/leg-controls.md) for plant space and reach.

### Read target limits

With an arm or foot **target** selected, look below Undo / Redo and the edit message in the Inspector (scroll down if needed). The readout follows the playhead and shows the solved elbow or knee angle and its authored range, if present. Angles are interior: 0° is folded and 180° is straight.

**Unreachable** means the solver stopped short of the requested point or pushed it outward to stay within reach or the authored range. **Requested** is the X/Y you edit; **Solved** is where the wrist or ankle lands. Both are in parent-space pixels for an arm or plant-space pixels for a foot. The readout is also available in **Original** and reports that view's unedited pose.

### Edit a character instance

1. Pick a character or one of its painted layers on the canvas or in Layers. Click **Character** in the Inspector header. The panel shows the enclosing instance without changing the selected layer. Click **Select Instance** to select its root explicitly, or **Layer** to return to the ordinary Inspector.
2. In **Local overrides · Edited**, pause on the desired frame. Enter a positive **Head scale (×)** or **Torso scale (×)** and press **Return** to key it. Head scale is relative to the torso. Torso scale affects the attached arms and head but not the hip or legs. **Hide Pocket** / **Show Pocket** keys the standard pocket and its stitching together; if the project lacks that optional artwork the control reads **Pocket unavailable**. These changes are local keys on the selected instance, not changes to its siblings, layer flags, or the SDK template.
3. Click **Capture** to sample the displayed body pose. Seek or step to another frame, or select another compatible instance, then click **Apply** while paused in Edited. One pose is retained in the window across seeks and mode switches; a new capture replaces it. The pose excludes root placement, scales, and appearance. Apply keys the body controls at the destination playhead; it is not retargeting. Preview using the existing ruler and **Play / Pause**, and use **Undo / Redo** in either Inspector mode. A rejected edit shows the reason in the panel without adding to history. At short window heights the Inspector scrolls independently.
4. **Compare: Edited** switches the panel to **Template · Read-only**, the generated motion embedded in the scene. It is not a template editor. You can preview and capture a generated pose while paused, but must switch back to **Edited** to apply it or make any adjustment. **Save Copy** writes committed local keys and editor history in the usual way; the temporary capture slot is not saved.

Character mode recognizes compatible SDK profile rigs by their published node IDs and hierarchy. Ordinary layers still use **Layer**; a missing or incompatible pose control is reported by name when capturing/applying. The AppKit adapter delegates character changes to the same `Workspace` transactions as the regular inspector. To exercise the production mount on macOS without showing a window, run `python3 -B apps/viewer/src/bin/trazempo-editor/character_ui/proof.py` from the repository root with `target/v07/editor/t7-profile-pair` and `target/v07/editor/t6-profile` available. It uses the locked offline editor build and tests the mounted controls at the default and minimum sizes.

### Edit body facing

Select a profile character or one of its layers, pause in **Edited**, and click **Facing…** at the top of **Layers**. The dialog names the selected character. Choose **Initial direction**, **Add a turn…**, or an existing numbered turn, then click **Continue**.

- Set the initial profile to **Left** or **Right** without changing existing turns. Facing does not change the character’s gaze or path.
- For a turn, enter **Start (seconds)** and **Duration (seconds)**, then choose the **Supporting foot** (**Near** or **Far**). Each turn reverses the profile. Turns can touch but cannot overlap or run outside the scene.
- Click **Apply** to commit one change. **Remove Turn** deletes only the selected turn; **Cancel** makes no change. Invalid edits show their reason and leave the existing facing intact.

The paused canvas refreshes on Apply or Remove. Scrub or play through the turns, use **Undo / Redo** to check changes, and compare against the authored profile in **Original** (read-only). **Save Copy** keeps committed facing and history in a new sibling you can reopen; **Export** uses committed edited facing even in Original comparison. Neither changes the source project. See [character profiles and half turns](../../docs/facing.md) for rig and pose requirements.

### Preview a character style

Select a character or one of its layers, pause in **Edited**, and click **Style…** next to **Facing…** at the top of **Layers**. Choose **Modern Cartoon**, **Flat-Shaded Anime**, or **Minimalist Vector**, with or without texture. **Inherit** removes the explicit style from that instance: it uses the enclosing style, or keeps the unstyled paint if there is none. Style affects the whole clip, not just the playhead. Selecting linked foreground artwork edits the character it comes from, even if the artwork draws under another character in Layers.

Click **Apply and Preview** to update the paused canvas; **Cancel** leaves it unchanged. Use **Undo / Redo** to step through style changes and **Compare: Edited** to see **Original**, including any style authored in `graph.json`. Style changes do not replace manual pose keys, contacts, or dialogue.

**Save Copy** saves the committed style and history to a new sibling you can reopen. **Export** captures the committed edits when clicked, even in Original comparison. Neither changes the source project.

### Swap a hand drawing

In the montage’s **Timeline**, select the shot and click **Shot Inspector → Open Shot**. Pause in **Edited** and select the hand’s path layer, not the wrist group. In **Character**, click **Swap Hand Drawing…**. The dialog names the exact layer. Enter the first local frame and the exclusive end frame, then paste a node-local JSON path command array (the `commands` array from a graph path). For Vela’s cartoon fist, the dialog supplies a **Rounded Grip** drawing you can apply as-is.

Each path layer has one replacement interval. Applying again replaces that interval and drawing. This changes the path geometry, not the wrist motion, opacity, paint, or shared character. Use **Compare** or **Undo / Redo**; **Save Copy** retains the edited drawing and history without redirecting the montage. Shot preview and export use the same drawing at the same local frames. See the [A6 comparison](../../docs/studio/v014-hand-swap.md).

### Use a saved shot in the montage

Open the folder containing `sequence.json` with `trazempo-editor`. Select the shot in **Timeline** and check the active **Source** in **Shot Inspector**. **Open Shot** opens that source in a separate editor while the montage stays open. After saving a shot copy, return to the montage, paste its saved folder path (or type the path relative to the montage folder), and click **Replace Source**. The new source must be inside the montage folder, match its canvas and frame rate, and cover the existing trim. Invalid paths, linked projects, and incompatible sources are refused without changing the reference or history.

Montage **Undo / Redo** switches the reference without moving the playhead or changing the shot’s trim. Montage **Save Copy** keeps whichever source is currently selected for that shot in the new montage; it does not change the opened montage on disk. Reopen the reported montage folder and check **Source**. The new window starts with fresh montage history. See the [verified A6 workflow](../../docs/studio/v014-montage.md).

### Edit manual keys

With playback paused in **Edited**, select an unlocked layer and click **Manual Keys** at the top of the timeline. The panel shows the object ID as selectable text and labels the current **Playhead** frame. Choose the property in the first menu. **Add at Playhead** inserts a linear manual key with the currently sampled local value; it does not affect the pose at that frame. It may change nearby frames because it splits the manual track. If an overshooting curve produces a delta outside the key bounds, Add reports an error and leaves the pose unchanged. The second menu shows the key targeted by Move, Delete, and Apply Curve, by frame or by its off-grid position. The selected manual marker gets an outline, and selecting it does not seek the playhead. The menu includes keys too close together to distinguish on the ruler. Generated keys are not editable.

Type a whole destination frame in **Frame #** and click **Move** to keep the selected key’s delta and outgoing curve, or click **Delete**. Only the chosen property changes. Add and Move report an error if another manual key occupies the destination; use the Inspector if you intend to change an existing key’s value. Select **Linear**, **Hold**, **Ease In**, **Ease Out**, **Ease In-Out**, or **Cubic Bézier**, then click **Apply Curve**. Bézier takes `x1, y1, x2, y2` in that order: x controls time (0–1) and y controls the interpolation weight (−10–10). The outgoing curve belongs to the left key of a segment; after the final key its delta holds. Every completed change is one Undo / Redo step. **Hide Keys** restores the full-width ruler.

Manual edits leave all other property tracks intact, including tracks for missing layers. If an edit would exceed the 1 MiB sidecar limit, the editor rejects it without changing the pose, undo/redo history, or files. Delete unused manual keys, then retry.

For the owl, select `wing--1`, choose **Rotation**, and add keys at frames **36** and **60 before editing the pose**. At **48**, enter **70** in the Inspector’s local Rotation field and press Return. In the manual key menu select frame **36** and apply **Ease In-Out**, then do the same for frame **48**. Scrub the three frames and compare Edited / Original: the boundary poses should match and the wing should differ at 48. Save a copy and reopen it to check the same poses, curves, and history.

### Compare and save a copy

Click **Compare: Edited** to show **Original**, the generated motion without any manual adjustments. The playhead and history do not change. Inspector fields, transform handles, and Undo / Redo are unavailable in Original; click **Compare: Original** to return to Edited. Playback and scrubbing work in either view.

Click **Save Copy** to save the opened `graph.json` and the current committed adjustments, even while comparing Original. The editor reports the full saved path or an error. It creates a new sibling named `PROJECT-edited`, then `PROJECT-edited-2` and so on when names are taken; it never changes the original or replaces an existing destination. Reopen the reported directory with `trazempo-editor` to see the saved poses and resume undoing or redoing completed actions.

To carry the adjustments onto a regenerated SDK scene, save it to a new path with `scene.save(destination, validator=validator, edits_from=saved_copy)`. Manual pose keys follow stable IDs and normalized time. If a pose edit target is absent, the editor shows **Warning: Missing IDs** (click for details) and retains the adjustment for a future graph with that ID. Wrist path overrides use shot-local frame numbers instead, and require the target to remain a compatible wrist path with the entire interval inside the shot.

Copies optionally contain `editor-history.bin`, private to the editor. It stores at most the nearest 32 undo and 32 redo actions, and is omitted if that history would exceed 4 MiB. Older projects open without history. The editor ignores history if the exact graph or adjustment bytes (including an absent sidecar) do not match, or if the history is unreadable, unsupported, or corrupt. This never changes the saved pose. The checksum detects accidental damage, not deliberate tampering. History does not follow SDK regeneration; neither engine nor export reads it.

Controller integration: use `OpenedProject::workspace()` to restore history and `OpenedProject::save_copy(&workspace)` to save that project's committed pose and history. Both use the existing validated graph snapshots; edits that go through the existing commit transaction automatically participate. No drag draft, playhead, selection, or comparison state is saved.

### Export PNG and MP4

With `ffmpeg` (including `libx264`) on `PATH`, click **Export** next to **Save Copy**. Export uses the committed edited pose at the moment you click, even in Original comparison. It ignores drag drafts, the playhead, visibility and lock toggles, zoom, selection, and guides. You can keep editing or playing while it runs. The Inspector footer shows frame progress, then the export folder or an error (hover for the full error). Use **Copy Path** to copy just the full absolute path; the path is also selectable and scrolls while navigating the text. Closing or quitting the editor cancels an unpublished export and stops both FFmpeg processes. If the final folder has already appeared, it stays.

Both outputs appear together in a new sibling of the resolved source: `PROJECT-export`, `PROJECT-export-2`, and so on. Existing files, directories, and symlinks are never replaced. Staging and output directories are owner-only (`0700` under umask `022`); published PNGs and MP4 use `0600`. Encoder errors retain the last 4 KiB of stderr per encoder in memory, so reporting an FFmpeg write failure does not need space on the output volume. `frames/000.png` onward use native dimensions and straight alpha; `graph.mp4` is H.264 with transparency composited over black and odd dimensions padded by one pixel on the right or bottom. Both start at frame 0 and sample `index / FPS` strictly before the scene ends, just like `graph-frames`. The MP4 duration is the number of frames divided by FPS. To compare transparent PNGs with the raw render, premultiply their decoded RGB by alpha first.

Controller integration: `OpenedProject::start_export(&workspace)` returns an `ExportJob`. Call `progress()` for completed and total frames and `poll()` for the terminal path or error; dropping an active job cancels it before publication and reaps both FFmpeg processes. Once publication succeeds, dropping the job leaves the output intact. The editor export tests need both `ffmpeg` and `ffprobe` on `PATH`.

## Measure native editor playback on macOS

Run from the repository root on an otherwise idle Mac. Use the existing Cargo/Skia cache and have `ffmpeg` with `libx264` on `PATH`. Build before timing; don't run the visible and offscreen campaigns together. These commands use the same debug executable for both modes (compare only like build profiles):

```sh
cargo build --locked --offline --manifest-path apps/viewer/Cargo.toml --example editor-playback
bench="$PWD/apps/viewer/target/debug/examples/editor-playback"
scenes="$PWD/exports/trazempo-v04"
"$bench" offscreen "$scenes"
```

For **visible** measurement, launch the prebuilt executable directly from the logged-in graphical session (with a screen tool, pass the argv `[$bench, "visible", $scenes]`, expanding both paths). It orders a real 1200 × 760 editor window forward without activating the app or requesting keyboard focus. Leave the window unobstructed, don't interact with it, and verify visibility on screen separately from timing. **Offscreen** constructs the same AppKit workspace but never orders its window on screen. It uses the same native event loop, raster/bitmap updates, timeline, and Export UI; AppKit need not draw a hidden window. Neither mode simulates key-window state. Both dispatch the native Play and optional Export control actions programmatically, not mouse clicks. To check setup without showing windows, run `"$bench" offscreen "$scenes" --smoke` (cartoon, one process per Export setting).

Each full mode runs 30 processes sequentially: cartoon (owl), stickman and chart, with and without real PNG + MP4 Export, five trials in each cell. **Each of the five** trials starts a fresh process for its cold pass, then immediately replays in the same workspace for its warm pass. This is process-cold, not a filesystem or OS cache purge. Export is requested in the same turn as Play for both export passes; if it outlasts playback, the runner waits for it before replaying or exiting. No other scene runs at the same time. All projects and exports are private copies in a fresh `trazempo-playback-*` directory under the system temp directory, printed before work starts. Allow space for 30 PNG/MP4 sets in a full mode. The runner keeps its output on success or error; remove the scratch directory when finished with the evidence.

Output (TSV with headers, except `run.tsv` key/value metadata and `process.log`):

- `summary.tsv` combines `passes.tsv` rows for each completed child, with one row per cold/warm pass. The startup column is child entry to first AppKit window update, only on cold rows; it excludes process loading before `main`. `play_action_ns` times consumption of the native transport action. Wall time runs from Play's schedule origin through the AppKit update that observes playback stop, independently of Export. `first_update_ns` measures the first distinct **completed native bitmap update** after Play; `first_advance_ns` always excludes index 0 for cold/warm comparison. Cold coverage credits index 0 already rendered at mount (no fabricated playback update); warm index 0 is credited only if actually updated. Skips are exact missing indices, and p95 is nearest-rank update cost. These are not display refreshes, confirmed presentations, or FPS. Peak RSS in bytes is the editor process lifetime high-water mark at playback end and pass end; the warm high-water mark includes the preceding cold pass, and FFmpeg processes are excluded. Export duration is editor submission to UI-observed completion (up to a polling interval after the worker); the offset and overlap are also logged. Unavailable/not-applicable cells are empty.
- The editor completes initial native control layout, renders frame 0 through the same staged raster as later frames, and submits the initial Core Animation transaction once before entering the event loop. This does not drain input events or certify compositor presentation. All of that work is included in startup; compare startup and Play-to-first-advance together.
- Each trial retains `startup.tsv` (monotonic marks from `main`), `updates.tsv` (actual frame indices, timestamps relative to Play, and stage costs for scheduling, raster/copy/invalidation, other editor refresh, Export UI, timeline, and AppKit `updateWindows`), `early-events.tsv` (first 500 ms of AppKit event waits and dispatch, capped at 256 entries per pass), and `process.log`. All timing values use integer nanoseconds. Per-frame costs cover the main loop iteration through `updateWindows`, not asynchronous compositor/display work or the wait between iterations.
- `run.tsv` records schema, mode, architecture, build debug assertions, and whether it was a smoke run. The runner publishes each completed pass log before the next replay, and the aggregate records finished children. On a graceful failure logs can include updates without a successful pass row; if interrupted hard, the current in-memory pass can be lost while prior passes remain. Keep visible and offscreen output directories separate when interpreting results.

## Trace editor mouse routing

Run from the repository root on macOS with a private copy of the v0.4 edited owl. By default the example never orders a window, activates the app, posts OS input, or moves the pointer.

```sh
scratch=$(mktemp -d)
cp -R exports/trazempo-v04/cartoon-edited "$scratch/cartoon-edited"
cargo build --locked --offline --manifest-path apps/viewer/Cargo.toml --example editor-selection
apps/viewer/target/debug/examples/editor-selection "$scratch/cartoon-edited"
```

The trace covers Play, Pause, Back 1, Next 1, and a ruler drag at 840 × 540 and 1200 × 760, with no selection and with `sky-star-1` selected. It logs window, workspace and canvas coordinates, the AppKit hit view and configured selector/tag, the actual queued controller action, and frame/playback/selection before and after dispatch. Explicit canvas clicks must pick `sky-star-3` and `sky-star-2` as positive controls.

The example uses window-local `NSEvent` mouse input and the editor's interception, `NSApplication.sendEvent`, and action handling. A button hit is not an action: AppKit may not deliver clicks to an unordered window, and missing actions are counted as **unverified**, even if the routing diagnostic exits successfully. The ruler is tested both with the real non-key state and with only its key-window predicate simulated; the second pass checks scrub handling without acquiring keyboard focus. Neither pass replaces a visible native click/drag check. Pass `--visible` before the path to order and focus four native windows, require all 16 button actions and test ruler drags with real key-window status. These events are synthetic, not physical mouse input. Do not interact with the test windows.

## Offscreen renderer comparison

Skia used less time and process peak RSS than Vello for this small offscreen wave on an Apple M5. Both rendered the same corrected poses on Metal. This is a latency comparison **with CPU readback**, not a GPU-throughput claim.

### Reproduce the benchmark on a Mac

Run from the repository root with a Metal-capable Mac, Rust/Cargo, Xcode command-line tools, and Python 3.9+. The viewer is a standalone Cargo workspace: its lockfile and graphics dependencies do not affect the root pose CLI or Python SDK. The first build needs access to crates.io and the rust-skia GitHub binary cache. Tested on Apple silicon with Rust 1.100.1, Vello 0.12.1 / wgpu 30.0.2, and skia-safe 0.159.0 (Ganesh). The Skia features match a published prebuilt archive; GL is enabled for that archive, but neither renderer uses it. Non-macOS and software fallback are not supported by this benchmark.

```sh
scratch=$(mktemp -d)
export CARGO_TARGET_DIR="$scratch/target"
cargo build --locked --bin pose
PYTHONPATH=sdk/python PYTHONDONTWRITEBYTECODE=1 \
  python3 examples/wave.py --pose "$CARGO_TARGET_DIR/debug/pose" "$scratch/wave"

cargo build --locked --release --manifest-path apps/viewer/Cargo.toml --bin viewer-bench
bench="$CARGO_TARGET_DIR/release/viewer-bench"
project="$scratch/wave/wave-2s"
(
  for mode in vello skia skia vello vello skia; do
    /usr/bin/time -l "$bench" "$mode" "$project" || exit
  done
) && "$bench" compare "$project"
```

`vello` and `skia` time one renderer each; `compare` reads both outputs and reports pixel differences without timing. An existing Python-authored project directory can stand in for `wave-2s`. Nothing is written to the project. Use the `maximum resident set size` field (bytes) from each `/usr/bin/time -l` run, not the `peak memory footprint` field.

## Measured release results

Apple M5 (Mac17,3, 24 GiB), macOS 27.2.1 (26B131), Python SDK `examples/wave.py` 2-second wave with the midpoint +30° wrist correction. Rows are in process launch order.

| Renderer | Mean (ms) | Median (ms) | p95 (ms) | Peak RSS (bytes) |
| --- | ---: | ---: | ---: | ---: |
| Vello / wgpu Metal | 0.722 | 0.558 | 1.163 | 36,962,304 |
| Skia / Ganesh Metal | 0.385 | 0.373 | 0.434 | 26,869,760 |
| Skia / Ganesh Metal | 0.571 | 0.416 | 1.102 | 26,902,528 |
| Vello / wgpu Metal | 0.570 | 0.549 | 0.680 | 37,126,144 |
| Vello / wgpu Metal | 0.549 | 0.530 | 0.668 | 36,765,696 |
| Skia / Ganesh Metal | 0.377 | 0.366 | 0.432 | 26,968,064 |

**Fidelity:** Across all 240 frames at 640 × 640 px, mean absolute RGBA8 channel error was **0.1425/255**. **0.3803%** of pixels differed by more than 16 in at least one channel, and the largest single-channel error was **128/255**. The average is small, but the renderers are not pixel-identical. The comparison is against each other, not a golden image or the browser SVG.

### What the numbers include

- Both paths use the same 240 evenly spaced samples across one loop (including the start, not the duplicate end), the same shared vector drawing, and 30 untimed warmup frames selected across that loop. Loading, pose evaluation, initialization, and warmup are outside the per-frame timer.
- Each timed frame encodes/draws, submits, and waits for CPU-visible RGBA8. Vello uses area antialiasing and copies its mapped staging rows into a reusable packed buffer; Skia uses Ganesh path antialiasing and synchronous `read_pixels` into a reusable packed buffer. Both compare opaque top-down pixels, but AA behavior and readback costs need not match.
- Each timing run uses a fresh process and only one GPU backend. RSS includes initialization and host resources. It is not GPU memory usage. Neither path presents a window, measures GPU timestamps, or pipelines in-flight frames; the numbers apply only to this scene, size, and machine.

## Implementation and checks

The desktop viewport uses the same pose evaluation, Scout artwork, and Skia Metal renderer as the benchmark. The paused handles use the same canvas transform as the artwork; AppKit presents the pixels at the window's backing scale. Saving validates both files in a private staging directory before publishing them together without replacing an existing project.

```sh
cargo fmt --manifest-path apps/viewer/Cargo.toml -- --check
cargo test --locked --manifest-path apps/viewer/Cargo.toml
cargo clippy --locked --manifest-path apps/viewer/Cargo.toml --all-targets -- -D warnings
```

### Export the jumping salute

After building `pose` and `scout-frames` from the repository root, run the following in Bash with FFmpeg on `PATH`. Use a fresh output directory; the commands refuse existing frame directories and movie files. The 4 s and 8 s examples produce 96 and 192 frames respectively. Unlike `target/`, the exported media survives `cargo clean`.

```bash
(
  set -eo pipefail
  projects=$(mktemp -d)
  PYTHONPATH=sdk/python python3 -B examples/jump.py --pose target/debug/pose "$projects/scenes"
  out=exports/scout-jump
  mkdir -p exports
  mkdir "$out"
  for n in 4 8; do
    mkdir "$out/frames-${n}s"
    apps/viewer/target/debug/scout-frames "$projects/scenes/jump-${n}s" | \
      ffmpeg -nostdin -v error -xerror -n -f rawvideo -pix_fmt rgba -s 1920x1080 -framerate 24 -i pipe:0 \
        -map 0:v -c:v png -start_number 0 "$out/frames-${n}s/%03d.png" \
        -map 0:v -c:v libx264 -crf 17 -pix_fmt yuv420p -movflags +faststart "$out/scout-${n}s.mp4"
  done
)
```
