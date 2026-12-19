# Trazempo v0.8.1 · Footwear baseline (T1 / S1)

**S1 passes.** Both feet of Pip, Vela, and Oro are captured in walk, run, brake, and squat, with and without landmarks. Vela is the clearest starting point: her tall boot keeps its outline fixed to the foot while the shin swings across the opening. The far cuff is **38.08 px** off the shin axis in the deepest squat (f150), rising to **38.12 px** at the squat-to-rise boundary (f151). This is a cuff alignment error, not a 38 px hole.

## Review the original poses

Open the [marked sheet](../target/v081/base/review-marked.png) next to the [clean sheet](../target/v081/base/review-clean.png). Each 1040×788 sheet shows the strongest offset for each of the 24 character/action/foot combinations. The panels are unscaled 152×148 crops; only the marked sheet adds landmark rings. `Near` and `far` are the rig sides, not interchangeable screen positions.

Each cell is **absolute offset in px / zero-based frame** at 24 fps. Near and far peaks within an action need not occur at the same exposure.

| Action | Pip near | Pip far | Vela near | Vela far | Oro near | Oro far |
|---|---:|---:|---:|---:|---:|---:|
| Walk | 10.88 / f063 | 9.64 / f009 | 25.42 / f028 | 23.19 / f045 | 13.23 / f064 | 10.63 / f045 |
| Run | 12.78 / f097 | 11.12 / f079 | 31.80 / f097 | 28.18 / f079 | 16.71 / f097 | 13.13 / f079 |
| Brake | 8.31 / f108 | 11.19 / f115 | 15.65 / f108 | 27.66 / f116 | 8.92 / f108 | 13.55 / f116 |
| Squat | 7.73 / f144 | 14.03 / f150 | 15.27 / f144 | 38.08 / f150 | 8.43 / f144 | 18.76 / f150 |

- **Start with Vela near f097 and far f150.** At f097 the shoe pitches +7.9° (toe down) while the shin heads −56.6° from screen-down; the high cuff and gold inlay still roll with the shoe. At f150 the far sole is level, but the shin heads −66.1° from screen-down and enters the boot at an oblique angle. The far boot first peaks during brake at f116 (27.66 px); keep it as a less extreme comparison.
- **Whole-take peaks:** All three near feet peak in run at f097. All three far feet peak at f151, the first rise exposure, with level soles: Pip 14.03 px, Vela 38.12 px, Oro 18.78 px. The full take was scanned, but the squat row stops at f150. The [individual crops](../target/v081/base/closeups/) include both feet at f151 and the shared review cues f013/103/116/150. Where the opposite shoe obscures a landmark in a peak crop (e.g. Vela far f079), switch to the shared cue (f103 there); no layers were hidden to make a crop.

## How the measurements work

- **Landmarks:** Native `Graph::sample` at `frame/24` maps sole-local heel `(-22,24)`, ankle `(0,0)`, ball `(26,24)`, and toe `(47,24)` through the painted sole's world transform. Heel and toe match the graph's contact marker nodes, and ankle matches the solved wrist socket at every sample. The ball is a design mark, not an IK node or anatomical measurement: x=26 is 70% along the 69 px outsole, beneath the vamp-to-forefoot transition and near the rear edge of Oro's toe plate. Ring centers round to the nearest crop pixel; the data retain the native coordinates.
- **Offset:** Transform the midpoint of the drawn cuff chord (the two top endpoints of each upper path) and project it onto the solved knee-to-ankle axis. The signed perpendicular component is positive toward screen-right for a vertical shin. Local cuff endpoints are Pip `(-18,-14)` / `(13,-15)`, Vela `(-18,-41)` / `(15,-41)`, and Oro `(-20,-24)` / `(20,-19)`. The larger lever arm of Vela's cuff makes the mismatch more visible; the number is not the length of a contour gap.
- **Gap check:** `Graph::sample_shape` gives the posed shin shell and upper fill. At every exposure the ankle was inside **both** fills, with at least **3.71 px** of common interior radius for Pip and Vela and **5.77 px** for Oro (64 curve subdivisions; 32-vs-64 distance difference below 0.001 px). This rules out complete separation at the ankle in the sampled geometry, not local opening overhang, painter-order occlusion, or subframe artifacts. Ground contact accuracy is not evaluated here (S6).

## Reproduce and reuse

From the repository root, with the existing v0.8 validator, native `graph-frames`, and exposure hashes, plus an offline Rust dependency cache, Python, FFmpeg/ffprobe, `shasum`, and `cmp`:

```sh
umask 077; source target/v08/env.sh; python3 -B target/v081/base/prove.py
```

The run checked **618/618** native RGBA hashes against `target/v08/frames.tsv`, **1,236** foot samples, and **98** PNG closeups by pixel-exact decode. Each original `graph.json` passed the [SHA-256 lock](../target/v081/base/originals.sha256) and a byte comparison to its `v0.7-live` counterpart before and after; no original was rewritten. The proof and generated evidence are local, Git-ignored artifacts, not part of a clean checkout.

| Reusable evidence | Contents |
|---|---|
| [`native-frames.csv`](../target/v081/base/native-frames.csv) | Per-foot landmarks, solved shin, cuff projection, affine matrices, angles, fill clearances, and sampled floor y |
| [`metrics.json`](../target/v081/base/metrics.json) / [`raster-hashes.csv`](../target/v081/base/raster-hashes.csv) | Action windows and extrema; one native raster hash per exposure |
| [`closeups.json`](../target/v081/base/closeups.json) / [`closeups/`](../target/v081/base/closeups/) | File index, originating frames, exact crop boxes and marker positions, clean/marked PNGs |

Next (S2): carry Vela's opening with the shin while leaving the sole and contact landmarks unchanged; compare the same frames without effects.
