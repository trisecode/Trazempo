# Trazempo · Hello Scout
Branch: feat/trazempo-pose · ask-on-risk · two slices (~400 lines each)
Runner: viewer Cargo tests, Python unittest, FFmpeg/ffprobe and contact sheet.

## Specs
S1. “vamos por lo sigueinte” — accepted sixth milestone: original full-body Scout walks, stops, smiles and waves; camera pushes in. Use existing pose engine with the saved corrections. No change to existing editor behavior.
S2. “vamos por lo sigueinte” — deliver a ten-second short at 24 fps with 240 PNG frames and MP4. Verify exact dimensions, count, timing, successful decode and visual appearance.

## Tasks
T1 · S1 · done · parallel worker · native scene and raw frames · 5190c8d
T2 · S2 · done · parallel worker · Python choreography and export, integration · 7a69204

## Log
L1. vamos por lo sigueinte
L2. Baseline 71ce474. Two independent surfaces; shared contract: apps/viewer binary scout-frames PROJECT writes exactly 240 top-down opaque RGBA8 frames 1920x1080 to stdout, 24 fps, at t=i/24. PROJECT is a 10s SDK wave with existing Scout pivots; right arm rotations in degrees, zero points UP, hangs near 165°, raise around 5s, greeting during 6–9s. Export into a new directory, no overwrites. Generated media outside Git. Keep benchmark and editor unchanged.
L3. T1: 2 RED then GREEN, both Cargo suites passed. Isolated native scene, 1024 lines including tests, art, docs and tracking. Native medium, review not due.
L4. T2: 6 RED then GREEN. Native review-ed3f30287284df7e approved; SIGTERM can leave temporary files. Full-size integration run outside fixture suite: target/hello-scout/hello-scout.mp4, H.264 1920x1080, 10s, 240 exact timestamps, min SSIM 0.996583 vs 240 PNGs. Visually checked 16 samples incl. walk, stop, smile, wave and push-in.
