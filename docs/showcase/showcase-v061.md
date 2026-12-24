# Trazempo v0.6.1 · Duel retake

Watch `exports/trazempo-v061/duel/duel.mp4` first. The editable take is in `project/` beside it. To regenerate in a new directory:

```sh
PYTHONPATH=sdk/python:examples python3 -B examples/duel_v061.py NEW_PROJECT --validator target/debug/examples/validate_graph
```

- `tres.mp4`: v0.5, v0.6 and v0.6.1 from left to right.
- `antes.mp4`: v0.6 left, v0.6.1 right. `lenta.mp4` shows the same 192 pairs at 12 fps.
- The comparisons align elapsed time, not equivalent poses. The first impact moved from frame 44 to 32 to 48. In the new take, watch the counter at frame 84 and the low dodge at 139.

## What changed

The new shot uses the tested profile anatomy, continuous sleeve and trouser shapes and separate foot and grip orientations. Compare the [diagnosed fold](../characters/anatomy-diagnosis-v061.md) with the [optional angle limits](../characters/joint-limits.md). The changes are authored in a new project, not applied to legacy scenes. The staging and character designs changed too; this is not an isolated solver comparison.

## Native playback

The mounted editor used the verified graph `252f9db7` for the new duel. Cold and warm playback each covered 192 frames in 8.009 seconds (cold start separately: 1.006 s; first frame mounted before playback). The largest bitmap update gaps were 85.78 and 83.89 ms, versus 68.21 and 51.52 ms for the v0.6 control. The new duel, Swing and Rain covered all 1,440 scheduled frames across the six passes. Coverage does not imply uniform presentation. Logs: `target/v061/playprobe/run-visible/`.

## Evidence and limits

- 192 distinct 1920×1080 frames at 24 Hz, 8 seconds, minimum SSIM 0.998488. Graph: 374 nodes, 395,224 bytes. Local raw rendering took 0.73 s, encoding 1.096 s. These single runs do not establish a speedup.
- [Native measurements](../../examples/duel_v061/README.md): 3,072 timestamps, 24,576 limb samples, no clamps or bend reversals. Maximum grip drift 0.4972/0.6519 px. The contact table covered 48 heel/toe intervals, 15,872 samples and 0.7565 px maximum planted drift. Dodge clearance is measured in the attack windows, not a general collision guarantee.
- Historical raster checks: 816 editor references + 1,440 original and retake showcase frames + 720 v0.5 frames matched. The original v0.6 project and video hashes also matched.
- The separate studies and their approved posture retakes remain in `exports/trazempo-v061/` and `posturas/`. The shoe artwork is unchanged from those studies.
