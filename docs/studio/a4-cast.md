# A4 · Cast and handoff controls

**Closed with documented limits.** The owner approved the rear turns in `turn-02/`. The initial V1 style threshold was missed and identity was not tested. The mixed scene preserves Oro’s adjustment and contacts across 288 matching lossless frames. Only Pip’s paint has native undo/redo; workshop paint used reversible graph snapshots. Neither operation swaps geometry. See `review/README.md` and `review/Revision.sha256` in the local bundle. A5 was not started.

Use `exports/trazempo-a4.TNFSr4w9/` locally, not the historical movie. `baseline/sources.json` maps the copies; run `(cd exports/trazempo-a4.TNFSr4w9/baseline && shasum -a 256 -c A4.sha256)` before reuse. Work outside that directory. `a3` is the approved door performance, `a3-edited` the optional bounded correction, and `shot02`–`shot04` the v0.13 controls per style. Anime comes from `contrast/`, not the initial A3 review.

## Drawing the exchange

Use local frame 96, inside the shared grip. In `construction/anchors.json`, subtract (522,60) from the stage coordinates to obtain a 1280 × 960 study window. Both soles meet y=920. The handles are (590,428) and (690,428). These points are not the anatomical wrists. The red and teal lines in `construction/Structure.png` distinguish the near and far chains; the separate A2 Vela profile is a scale reference, not another participant in the handoff.

- **Pip:** keep a compact forward lean, swept crest, freckles, lateral pouch and flexible shoe. The right-facing profile should carry the eye toward the box.
- **Oro:** keep a broader rib cage, short beard, light hair streak, larger hands and reinforced toes. Allow space for the forearm across the front of the torso without moving the shoulder to the chest.

Compare the isolated v0.13 poses against the same floor and grip guides. A simplified outline is useful for distinguishing masses, but cannot establish correct finger order; review each palm, handle and finger stack separately. The study box is a common measuring reference, not approval of a final prop.

## Static decision · review 02

The owner approved the six designs including the revised minimal Oro. Use `revision-02/studies/{pip,oro}/{cartoon,anime,minimal}.svg`. Verify `Studies-02.sha256` inside `revision-02/`. The first study remains untouched. `plates/Oro.png` inside the revision compares anime, the earlier minimal study and the selected drawing. Only the vest changed; the more horizontal shoulder and straighter back preserve the grip and both boot contacts. The six studies keep the palm behind the handle and the fingers in front. This approves static art only. Do not count an artist's choice as a V1 observer response.

## What supports the parcel?

Frames are local, 24 fps, end excluded. Add 192, 432 or 672 for film frames in shots 02, 03 or 04. Compare the contact ID, not record order. `controls/timing.json` lists exact intervals and heel/toe ranges. The nine CSVs sample the Rust evaluator every displayed frame: depth-first draw index, stage coordinates with camera removed, opacity. These are node origins except the worktop's surface point; a handle origin is **not** its grip centre. Use the separate 96 Hz audit for grip error.

- **02:** Pip carries the parcel with both hands. Vela grips the real door handle on [39,80); the rear palm draws below the handle, fingers above. Keep the free wave unbound. See [A3](a3-contact-control.md).
- **03:** Pip continues carrying. Vela turns on [1,15], starting on near support. Compare physical feet across the change of depth labels, not the same node name throughout. `baseline/checks.json` holds the subframe control.
- **04:** Pip holds the left grip [0,108); Oro holds the right [82,162). Both support the box for **26 frames**. At frame 157 the base reaches the worktop at (1250,600) and stays there through 287. Oro releases five frames after landing, then holds the lid [197,227). The linked near hands match their sources and their visible fists draw over both handles. This is the old layer order, not proof of convincing fingers.

Inspect `controls/Transfer.png` at 81, 96, 108 and 162. In all three styles the shot 02 and 04 audit logs match A3, including the 0.031196 px door and 0.166026 px right box grip maxima. These are observations, not new tolerances or approval of A4 art.

## V1 and modular drawings

The static pilot used 12 individual sessions, one artist and one non-artist per variant. See `V1/results/Informe.md` and `metrics.json` in the local A4 bundle. Shared support or transfer was recognized in 6/6 per treatment. Style recognition was 3/6 for A4 (cartoon 1/2, anime 2/2, minimal 0/2) versus 1/6 for the paint control, whose line images are identical. SVG alone names a format, not a style. A4 missed the 4/6 target; after reviewing minimal line art the owner retained revision 02. Portrait matching was not asked; identity is unassessed.

`library/{pip,oro}/` contains `Views.png`, `Hands.png`, `Catalog.json` and `Checks.json` per actor. Each style has six neutral views named by screen direction and six `hands/` drawings named by anatomical side and action (hold, receive, release). Wrist pivot: (128,128). Keep the handle between the palm and fingers. The pouch stays on Pip’s anatomical right; Oro’s pocket stays on his left. No requested static views are missing. The 216 cuff fits and 72 sole contacts are static checks, not evidence of animated continuity. Verify the 80 local files from `library/` with `shasum -a 256 -c Library.sha256`.

## Independent props and backgrounds

Use `props/projects/` (six copies) and `sets/projects/` (nine copies) independently. Each has its own `replacements/` in the parent folder. From the local A4 root, verify both with `shasum -a 256 -c Props-Sets.sha256` (67 files).

- `props/plates/Agarre-capasy-dedos.png` shows the approved static palms behind the new handles with fingers in front. The animated shot04 still uses control hands. `props/evidence/checks.json` covers 18 pairs and 8,868 samples: unchanged maxima of 0.031196 px (A3) and 0.166026 px (shot04), not a finger collision test.
- `sets/plates/` compares the entrance, corridor and workshop at reduced size in grayscale and color. `sets/verification.json` compares nine projects against their controls. Actors, props and timing are unchanged. Selected frames cannot establish continuous readability.

## Motion evidence

All clips below are silent, 24 fps. Each local study folder has a README, editable projects and checks. Use the corrected `door/` copies, not the earlier `retarget/` reach trials, for gesture review.

- **V2** `turn/Turns-24fps.mp4`: 36 studies, 540 camera-free frames. The loaded pivot holds, not the entire sole. Heel, ankle or toe guides move up to 15.79 px. Missing rear three-quarter drawings leave cuts at 04→05 and 11→12 and up to 99.27 px of wrist travel in one frame. Not a smooth rear turn.
- **V3** `door/Door-V3-24fps.mp4`: 18 profiles × 164 grip samples at 96 Hz, worst 0.035167 px. Protected local wrist probes at 100/116/136 (0/−3/0) preserve grip. Pip’s minimum sampled face clearance changed from −44.277 to +2.582 px. Oro retains an inner sleeve crease.
- **V4** `handoff/clips/{cartoon,anime,minimal}-{LR,RL}.mp4`: 12 takes, two weights per clip. At frame 108 the heavy parcel is 33 px lower and Oro leans another 9°. Maximum registration errors in px: Pip 0.169101, Oro side 0.153727, lid 0.131788, table 0. No unsupported samples; largest event step 0.122 px. These checks do not prove continuous finger clearance or perceived weight.

### Rear turn revision 02

Use `turn-02/Rear-turns-before-after-24fps.mp4` and `turn-02/metrics/` for rear turns; `turn/` remains the baseline and front reference. Eighteen rear three-quarter drawings preserve the 15-frame timing and frame 08 transfer. Maximum cuff path step dropped from 99.321 to 24.574 px. Across 296 mutually visible steps the maximum dropped from 83.295 to 25.020 px but the median rose from 3 to 7.071 px. The loaded pivot stayed fixed, not the whole shoe. Silhouette cuts and boot occlusions remain.
