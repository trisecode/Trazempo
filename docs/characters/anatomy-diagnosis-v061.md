# Trazempo v0.6.1 · Duel anatomy diagnosis (T1 / S1)

**v0.6 keeps both hands on the haft and reduces the largest screen-space wrist and foot jumps, but it makes the deepest folds sharper.** The clearest example is the bearer's primary elbow at f151–152: the wrist barely moves while the forearm swings 85°. The courier's feet translate more cleanly, but the boots stay level even in the air.

## What the frames show

Zero-based frames at 24 fps. Joint angles are interiors (180° straight, 0° folded back). A step is from the previous exposure, not an estimate of continuous velocity. Pixel distances use the exported canvas; v0.5 includes an animated camera, so screen-path lengths are not body-space comparisons.

| Measurement | v0.5 | v0.6 |
|---|---|---|
| Deepest elbow, bearer primary | 58.0°, f29 | **3.0°, f151** |
| Deepest knee, courier | 114.9°, leading f38 | **49.6°**, right/trailing f140 |
| Biggest forearm heading change | 60.5°, courier trailing f81→82 | **85.1°**, bearer primary f151→152 |
| Biggest wrist step | 121.6 px, courier leading f83→84 | 61.3 px, courier trailing f23→24 |
| Biggest ankle step | 113.1 px, courier leading f39→40 | 61.7 px, courier left/leading f90→91 |
| Courier ankle separation | 200.9–409.2 px, f0/f90 | **11.8**–300.0 px, f58/f124 |

- **Pose and IK — the folded elbow is real, not a painted kink.** At v0.6 f151 the 87/77 px links put the primary wrist 10.89 px from its shoulder, just above the 10 px inner reach radius. At f152 that radius grows to 22.20 px from shoulder to wrist while the wrist itself travels only 0.37 px on screen. The forearm turns 85.1° and the glove/haft only 3.6°. All 768 v0.5 arm solves and 1,536 v0.6 limb solves hit their targets; max screen-space link-length error across both cuts was 2.2×10⁻¹³ px (rounded up). Reverse-order sampling exactly reproduced the forward rows. This is a reachable but implausible authored target amplified by two-link geometry, not a reach clamp or seek-state error. The solver enforces triangle reach, not a human elbow limit ([`ik.rs:35`](../../crates/trazempo-pose/src/ik.rs#L35), [`duel_rig.py:227`](../../examples/duel_rig.py#L227), [`duel_action.py:79`](../../examples/duel_action.py#L79)).
- **Grip position and wrist angle are different problems.** The primary grip has zero measured slip in both takes. v0.5 has no support grip: its free hand is 207.8 px from the finite shaft centerline at f32. v0.6's two wrists stay 65 px apart and the support hand is within 4×10⁻⁹ px of its grip at integer frames. Both v0.6 glove drawing axes follow the shaft, but the shaft is almost perpendicular to the incoming forearm at primary f139 (**89.6°**) and support f188 (**89.9°**); v0.5 primary peaks at **80.6°** at f31. These are unsigned 2D shaft-axis angles, not anatomical wrist flexion. The grip roll is keyed independently of the forearm and the wrist socket passes position without forearm heading ([`duel.py:381`](../../examples/duel.py#L381), [`duel.py:524`](../../examples/duel.py#L524), [`duel_rig.py:233`](../../examples/duel_rig.py#L233), [`arm.rs`](../../crates/trazempo-pose/src/graph/arm.rs)).
- **Arcs and support — smaller travel does not guarantee a better pose.** The courier's leading ankle traces 1,725 → 776 screen px over the two takes, but its hip-relative trace grows 788 → 1,441 px. At v0.6 f90→91 the left ankle moves from (903, 809) to (961.86, 827.5), then lands at (1006, 846) on f92; the shin turns 28.5° at f91. The right ankle reaches y804 at f95, 42 px above its planted y846. The courier's leading wrist path shrinks 3,230 → 2,020 screen px (1,843 → 1,046 shoulder-relative); its widest wrist spread shrinks 355.2 px at f88 → 248.5 px at f34. v0.5 ankles/knees are authored FK cels with separately sampled transforms; v0.6 lift and landing are explicit ankle target keys ([`duel.py:244`](../../examples/duel.py#L244), [`duel.py:452`](../../examples/duel.py#L452), [`duel_action.py:26`](../../examples/duel_action.py#L26), [`duel_action.py:124`](../../examples/duel_action.py#L124)).
- **Drawing and exposure — inspect the joins separately.** At v0.6 f58, the courier's nearly coincident ankles make the two boots read as one silhouette; the overlap is visible in the crop and follows the pose. At f140 the low knee has a sharp trouser/boot join; at bearer f151–152 the separate sleeve pieces bunch and change silhouette as the solved elbow rotates. In contrast, v0.5's f29 sleeve visibly carries a continuous elbow contour. v0.5 keys shoe tilt with lift; v0.6 keeps heel and toe at the same height through every sampled lift, so the boot does not roll onto or off the toe. The v0.5 f90 flash additionally obscures the contact; judge the hands on neighboring frames rather than inferring a detached grip from that exposure ([`duel.py:259`](../../examples/duel.py#L259), [`duel.py:309`](../../examples/duel.py#L309), [`duel_rig.py:52`](../../examples/duel_rig.py#L52), [`duel_costume.py:37`](../../examples/duel_costume.py#L37)).

## Reproduce and inspect

From the repository root with `python3`, `rustc`, `ffmpeg`/`ffprobe` and the local `target/debug/build` Rust dependency cache. No Cargo build, network, or GUI is needed.

```sh
umask 077
python3 -B target/v061/measure/measure.py
shasum -c target/v061/baseline.sha256
```

The probe parses the hashed `graph.json` bytes, then uses `Graph::sample` and `Graph::sample_arm` at `f/24`. It converts solve-space joints to screen coordinates and checks v0.6 against the sampled shoulder/hip, elbow/knee and wrist/ankle sockets. v0.5 legs use actual thigh, shin and foot origins, not the intended targets or nominal link lengths. The auxiliary markers are heel/toe drawing landmarks, hand origins and haft/grip axes, not pixel collision boundaries. `*-native.csv`, `*-framewise.json`, `extrema.json` and `*-arcs.svg` carry per-limb positions, extrema, angles, adjacent changes and trajectory traces. No subframe contact, physical playback or 3D anatomy claim follows from this sampling.

The local probe and its generated evidence are ignored workspace artifacts, not included in a clean checkout. Both graph scans and both published 1080p24 duels covered **192/192** frames; the comparison encodes each retain **192/192** on the exact 24 Hz and 12 Hz grids. All six baseline hashes passed.

- `normal-v05-left-v06-right.mp4` is 8 s; `slow-v05-left-v06-right.mp4` is 16 s. These align elapsed time, not action. Compare the first strike separately at v0.5 f44 vs v0.6 f32, and the v0.5 salt flash f90 vs the v0.6 palm counter f96. `comparison-review.png` shows elapsed-time examples at f29/32/44/90/96/151 in row order. Visual inspection here was of the decoded stills and adjacent-frame crops, not GUI playback.
- Start with `v05-arm-fold-f029.png`, `v06-arm-turn-f151.png` / `v06-arm-turn-f152.png`, `v06-lead-shaft-angle-f139.png`, `v06-trail-shaft-angle-f188.png`, `v06-courier-ankle-gap-min-f058.png`, and `v06-leg-jump-f090.png` / `v06-leg-jump-f091.png`. `crops.json` lists the source frames, crop rectangles and metrics for all crops, including both first impacts and the worst knee folds.
