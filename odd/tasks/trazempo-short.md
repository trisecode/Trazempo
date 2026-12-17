# Trazempo · Hello Scout
Branch: feat/trazempo-pose · ask-on-risk · two slices (~400 lines each)
Runner: viewer Cargo tests, Python unittest, FFmpeg/ffprobe and contact sheet.

## Specs
S1. “vamos por lo sigueinte” — accepted sixth milestone: original full-body Scout walks, stops, smiles and waves; camera pushes in. Use existing pose engine with the saved corrections. No change to existing editor behavior.
S2. “vamos por lo sigueinte” — deliver a ten-second short at 24 fps with 240 PNG frames and MP4. Verify exact dimensions, count, timing, successful decode and visual appearance.

## Tasks
T1 · S1 · in progress · parallel worker · native scene and raw frames · commit pending
T2 · S2 · in progress · parallel worker · Python choreography and export, integration · commit pending

## Log
L1. vamos por lo sigueinte
L2. Baseline 310e073. Two independent surfaces; shared contract: apps/viewer binary scout-frames PROJECT writes exactly 240 top-down opaque RGBA8 frames 1920x1080 to stdout, 24 fps, at t=i/24. PROJECT is a 10s SDK wave with existing Scout pivots; right arm rotations in degrees, zero points UP, hangs near 165°, raise around 5s, greeting during 6–9s. Export into a new directory, no overwrites. Generated media outside Git. Keep benchmark and editor unchanged.
