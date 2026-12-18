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
