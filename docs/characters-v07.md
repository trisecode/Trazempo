# Trazempo v0.7 · Reuse benchmark

Can the same sequence drive a short, a tall and a broad character without rewriting the action? Judge it against the approved v0.6.1 posture retakes, the punch and the hammer study. Preserve both earlier lower-body takes and the duel as regression controls.

## Before implementation (aafd43c)

`SceneGraph.instantiate` already copies a template into a namespace. It does not transfer movement. Count an adaptation site as a distinct action-specific input or code path, not a line of code or an estimate of developer time. In `examples/anatomy_upper.py` the punch and hammer differ at six sites: frame budget, stance, body guides, arm/tool guides, profile construction and motion dispatch. They share one set of segment proportions. Neither action takes a different body as an input. For the final comparison, report how many action definitions or per-character curve overrides are needed for three bodies. Do not equate the six sites with six required rewrites.

## Shared run

Use one ordered score: walk → run → brake → squat → rise → punch → recover. Compare the same beats at 24 fps. Include repeated gait cycles and a changed duration as separate checks. A pose or costume edit on one actor must not change its neighbor or the source definition.

- Measure heel and toe during their planted intervals relative to the ground, not the camera. Running includes flight. Measure both soles in the squat and the striking hand against the intended contact at extension. Record nonempty sample counts for every interval. Maximum error: 1 px, or explicitly identify a pose requiring adjustment. Do not score a missing or clamped contact as successful.
- Sample transitions and in-between frames. Check continuous positions, contact timing, bend direction, reach and replay after seeking. Review weight transfer, foot roll and silhouette at normal and half speed; measurements cannot approve acting.
- Preserve graph v3, 1 MiB and 4,096 nodes per project. Compare graph size, cold start and warm playback separately. Verify the loaded graph hash before measuring. Count scheduled bitmap updates separately from display timing.
- Render three synchronized 1080p24 takes and a comparison, with a slow view retaining every frame. Prior takes must remain unchanged. The final artistic decision belongs to the viewer.

## Reference hashes

896 frames total. Each row is relative to `exports/trazempo-v061/`: take, frames, graph bytes, nodes, graph SHA-256, raw RGBA SHA-256. Hash the exact `project/graph.json` bytes and the complete stdout of `apps/viewer/target/debug/graph-frames TAKE/project` after checking its exit code and byte count. Studies are 960×720, duel 1920×1080.

```text
walk 136 155843 129 b9f39bf5310aa493e3adfa735f0cbd3ee4ec506ee7473d3c377e44fdd9f8244e 8875614d3589ce7f3b7f1eab2e39a7b9e803c2de325b59a0bcfe620cb5118ffe
squat 120 89823 83 92d1e84a605215b1b62e3a05d310566dcfcfd349712d4101af8571d1f0613119 6a5cfacd0421166b5186479cb8b13f0e6375608454d6b8d07ead4c6992f4cf38
posturas/walk 136 155813 129 7d80a9f2af17ad6165aca9760c5bf7081a574a2ba5ec4e5f8ded910d51f77348 3fbc9e03e66d5eda95d7b7d4dd66c17a6684e6913ac0d2aa9cd75a1093ba6c63
posturas/squat 120 89996 83 cb39d810d9ce8ae462d4dd3261630e2880eb1a1245ff4d1109429f276a84ab4e e09b28a77b9379066138e464918ada1c4be75d1e9655c635af9d202ac300e844
punch 84 104440 76 b169355ad167d370a3bd5955844d6a31e4e244f2147d547b9fa2ee3acddaa762 213f3f9267aaa38ccdb889d92e879461272670209566b448e4a447b08a1509c4
hammer 108 156991 92 11afd6bdac27ec798da006349ce4305416e1e67582df93ad7c5a34ac6a96f35e 7f1f79445326240fb3d3d833eab9989447de66b270276ea99f167faf9854a0bf
duel 192 395224 374 252f9db7ad10ba31ef0f2b325eaa144746fae20fe5ac570186139edef1bfc7be facb408bb44603c27b2197b23580a34397a0cacc3c41a9d2b1975cf5a6818ad7
```

## Final editable cast

Open `exports/trazempo-v07-live/{short,tall,broad}/project` in the editor. Adjust the original far-arm target or torso, not the rear artwork. The four visual links per instance keep the rear sleeve and glove behind both legs and the torso. The near arm stays in front. Earlier depth projects have copied tracks; opening them does not migrate those tracks.

Pip, Vela and Oro share one 206-frame score at 1920×1080, 24 fps. Their graphs contain 232, 237 and 244 nodes (227526, 232499 and 232003 bytes respectively). All 618 native images match the corrected depth studies. The five MP4s also match byte for byte. `comparison-slow.mp4` repeats each exposure three times. All 1442 decoded timestamps matched, with minimum source SSIM 0.999047.

Each take passed 37 contact intervals, 10 joins and 2417 reverse seeks without reach clamps. Maximum sole drift was 0.150271 px and maximum join displacement was 0.000286 px. Raw render took 0.907–1.268 s per take; encoding took 1.877–5.191 s per clip in this run. See `metrics.json` in the bundle for commands and hashes.

At paused frame 1 the mounted native inspector changed isolated rear artwork in all three projects. Undo, redo and reopening a saved copy restored exact bitmaps. This exercises AppKit actions, not physical keyboard input.

Visible editor playback (`target/v07/live-playprobe/run-visible`): six cold/warm passes, 1236/1236 scheduled updates. Each pass took 8591.339–8595.320 ms; p95 updates took 4.455–6.235 ms. Cold startup was 651.182–761.334 ms. These are bitmap updates, not compositor presentation timestamps.
