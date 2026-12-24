# Camera study · v0.8

Use the `short`, `tall` and `broad` projects in `exports/trazempo-v07-live/` as locked plates. Keep the 206-frame performance at 24 fps. Compare the same exposure across A (fixed), B (directed) and C (directed with effects); change the camera, never the actor's keys.

## Shot plan

| Performance cue | Framing and camera motion | Check in the image |
| --- | --- | --- |
| Walk | Start wide and level. Let the courier enter the leading space before tracking. | Establish the court, feet and direction of travel. |
| Run | Track sideways, keeping the body behind center and the view ahead open. | Background moves more slowly than the ground. Avoid following each vertical bounce. |
| Brake | Ease past the stopping point slightly, then settle. | Keep the planted boot in view through the stop, even with dust. |
| Squat | Push in toward the space between chest and hips. | Both soles and the head stay readable at the bottom. |
| Rise | Lift the framing with the chest, leaving headroom. | Anticipate full height instead of clipping the head. |
| Punch | Cut on anticipation, not on contact. Place the shoulder back from center and hold the line of attack. | Leave space beyond the fully extended fist. Only C adds a short impact shake. |
| Recover | Pull back to the opening scale and let the camera settle before the last frame. | Recover a stable horizon and clear silhouette. |

Use action boundaries from the shared score rather than new per-character timing. Review Pip first at normal speed for timing and in slow motion for overlap. Adapt framing to Vela's height and Oro's width, preserving the cut frame.

## Locked native reference

`target/v08/frames.tsv` records body, zero-based frame and SHA-256 of each 8,294,400-byte RGBA exposure, in short/tall/broad order. Manifest SHA-256: `23d83769f28d4f4e2bbb5552a2fa48252ed959983c1219d14a1fcc26d6a6c439`. To rebuild, split successful `graph-frames PROJECT` stdout into exactly 206 frames per take. Require these full-stream SHA-256 values before comparing individual frames:

```text
short aa74793e2fd1676fcbb03530d7f33fd36d3923fa2eaa8e66a61928aa2d8f590f
tall  426ff7fd324cee13c96ad9b334ebc5a5198b360f7da4ddf30423a69462cfb2e4
broad 1f52f37fe5bd44a0a36c5a13541a7959ab075ef6e27be92c5bc8aed09498dd7d
```

## Directed cast

Use the [camera controls](camera/camera-controls.md) for position and lens, [tracking](camera/camera-follow.md) for advance and shot boundaries, [layers](camera/camera-layers.md) for depth, and [accents](camera/camera-effects.md) for timed effects. See [editor controls](camera/camera-editor.md) before changing focus: regenerate the depth offsets to restore the authored ratios after a focus edit.

The same cue sheet drives all three builds. Brake dust starts at the heel on frame 108. The cut at 179 precedes punch contact at 185. The camera returns to the opening scale by 202. The tall framing leaves extra court at the edge during shake. Across the effects takes, the minimum silhouette margin was 73.3 px; the camera introduced less than 0.000001 px of extra contact error across 1,614 heel and toe samples.

The fixed takes match all 618 v0.7 reference images. The editor bitmap matched the native export raster byte for byte on 1,854 frames across nine projects, before H.264 compression. Local evidence: `target/v08/playprobe/parity.tsv` and `target/v08/cast/native-metrics.json`.

## Local delivery

In `exports/trazempo-v08/`, choose `short` (Pip), `tall` (Vela) or `broad` (Oro). Play `abc-normal.mp4` or `abc-slow-3x.mp4` to compare the fixed, directed and effects takes. Each of `fixed/`, `directed/` and `effects/` contains an editable `project/` and a matching `take.mp4`.

All 15 movies are 1920×1080 at 24 fps. The 12 normal cuts contain 206 frames each; the three slow comparisons repeat each frame three times. All 4,326 decoded timestamps matched and minimum per-frame SSIM was 0.997667. `metrics.json` records the encode checks and native stream hashes. Render, hash and spool time in the same campaign was 1.235–2.930 s for v0.7 and 1.247–2.094 s for v0.8 per take. These ranges include I/O, not just rasterization.

## Visible playback

Six cold/warm effects passes completed all 1,236 scheduled updates in the visible editor. Each took 8.588–8.595 s. Cold startup took 689–805 ms. The p95 native update rose by 0.664–2.535 ms versus the corresponding v0.7 pass, reaching 6.825–7.248 ms. Total playback changed by −6.952 to +4.074 ms. These bitmap timings do not guarantee uniform compositor presentation. Evidence: `target/v08/playprobe/run-visible/`.
