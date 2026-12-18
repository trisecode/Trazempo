# Three editable animation studies

The 30-second reel joins three original, silent 1920×1080 shorts at 24 fps. The examples use the existing Python SDK and v3 graph renderer. No artwork is baked into video layers. The MP4s and local projects are generated outputs, not Git dependencies.

## Recreate a project

From the repository root with the existing debug binaries built, use a new directory for each run. Set `scene` to `duel`, `swing` or `rain`.

```bash
set -eo pipefail
scene=duel
work=$(mktemp -d)
PYTHONPATH=sdk/python python3 -B "examples/$scene.py" "$work/project" --validator target/debug/examples/validate_graph
apps/viewer/target/debug/graph-frames "$work/project" | ffmpeg -nostdin -n -f rawvideo -pixel_format rgba -video_size 1920x1080 -framerate 24 -i - -an -vf format=yuv420p -c:v libx264 -threads 6 -preset fast -crf 15 -movflags +faststart "$work/$scene.mp4"
apps/viewer/target/debug/trazempo-editor "$work/project"
```

On the authoring Mac the projects are at `exports/trazempo-v042/<scene>/project`. Use **Save Copy** in the editor to preserve the original. Keep `graph-edits.json` with the edited copy; when regenerating from Python, pass that directory as `edits_from` to `SceneGraph.save` with a fresh output path.

## Second takes

The scripts now produce revised takes. On the authoring Mac, open `exports/trazempo-retakes/<scene>/project` or play `exports/trazempo-retakes/trazempo-showcase.mp4`. In `antes-despues.mp4`, the originals are on the left and the revisions on the right. The clips have identical durations; action beats intentionally move relative to each other.

- **Duel:** continuous elbow outlines and a shared hand/hammer pivot replace segmented arms. Watch the dodge at frame 39 and the bright counter at frame 90, twenty frames earlier. The graph uses 1,036,670 of 1,048,576 bytes; additional poses have little room without reducing repeated geometry.
- **Swing:** syncopated footwork leads to a held anticipation. The launch now covers 315 rather than 118 pixels between frames 146 and 151, with a staggered landing and a second bounce.
- **Rain:** a fixed-length upper arm and forearm change the elbow angle as the cup rises. The sleeve folds along a continuous contour; the wrist and fingers follow the grip. Check the rim against the lips from 2.69 to 3.24 seconds. These are sampled drawings, not a new engine deformer.

## Original takes (commit 87bf8d2)

- **Duelo en las salinas** (00:00–00:08): the courier ducks under a wind hammer, then answers with a salt burst. Frame 110 has a single bright impact flash. Parent transforms provide camera motion. Hand-drawn reflections and timed pose swaps stand in for mirror transforms and deforming paths.
- **El último compás** (00:08–00:18): watch the two hand contacts as the bass escapes. The 120 BPM pulse is visual, not a soundtrack. Per-frame curves allow extreme stretch but take 848,076 bytes, about 81% of the 1 MiB graph limit. Curve interpolation or a limb rig would reduce the number of individually editable drawings.
- **Después de la lluvia** (00:18–00:30): a sip, a gust and a drop landing at about 7.42 seconds into the shot. Staggered foliage and steam tracks suggest wind; the ripples are animated shapes rather than a fluid simulation.

## Original measurements

Single sequential runs on Apple M5, debug `graph-frames`, wall time to render all frames to a null sink including startup. Peak RSS is the renderer only. Separate FFmpeg encoding times use already rendered raw frames. These are not interactive playback rates.

| Scene | Nodes | Animated | Frames | Render | Peak MiB | Encode | Minimum frame SSIM |
|---|---:|---:|---:|---:|---:|---:|---:|
| duel | 591 | 166 | 192 | 1.73 s | 25.8 | 2.12 s | 0.996838 |
| swing | 1902 | 1473 | 240 | 1.27 s | 19.8 | 1.37 s | 0.999297 |
| rain | 490 | 59 | 288 | 4.23 s | 25.3 | 1.80 s | 0.997821 |

All 720 raw frames were opaque and distinct within each shot. Each MP4 was decoded and compared to the corresponding render converted to yuv420p (per-frame SSIM > 0.98). The concatenated reel preserved every decoded frame and timestamp `i/24`. Rebuilding each graph produced identical bytes; adding a separate X adjustment and carrying it into a regenerated project preserved both files independently.
