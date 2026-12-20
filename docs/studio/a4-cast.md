# A4 · Cast and handoff controls

Use `exports/trazempo-a4.TNFSr4w9/` locally, not the historical movie. `baseline/sources.json` maps the copies; run `(cd exports/trazempo-a4.TNFSr4w9/baseline && shasum -a 256 -c A4.sha256)` before reuse. Work outside that directory. `a3` is the approved door performance, `a3-edited` the optional bounded correction, and `shot02`–`shot04` the v0.13 controls per style. Anime comes from `contrast/`, not the initial A3 review.

## What supports the parcel?

Frames are local, 24 fps, end excluded. Add 192, 432 or 672 for film frames in shots 02, 03 or 04. Compare the contact ID, not record order. `controls/timing.json` lists exact intervals and heel/toe ranges. The nine CSVs sample the Rust evaluator every displayed frame: depth-first draw index, stage coordinates with camera removed, opacity. These are node origins except the worktop's surface point; a handle origin is **not** its grip centre. Use the separate 96 Hz audit for grip error.

- **02:** Pip carries the parcel with both hands. Vela grips the real door handle on [39,80); the rear palm draws below the handle, fingers above. Keep the free wave unbound. See [A3](a3-contact-control.md).
- **03:** Pip continues carrying. Vela turns on [1,15], starting on near support. Compare physical feet across the change of depth labels, not the same node name throughout. `baseline/checks.json` holds the subframe control.
- **04:** Pip holds the left grip [0,108); Oro holds the right [82,162). Both support the box for **26 frames**. At frame 157 the base reaches the worktop at (1250,600) and stays there through 287. Oro releases five frames after landing, then holds the lid [197,227). The linked near hands match their sources and their visible fists draw over both handles. This is the old layer order, not proof of convincing fingers.

Inspect `controls/Transfer.png` at 81, 96, 108 and 162. In all three styles the shot 02 and 04 audit logs match A3, including the 0.031196 px door and 0.166026 px right box grip maxima. These are observations, not new tolerances or approval of A4 art.
