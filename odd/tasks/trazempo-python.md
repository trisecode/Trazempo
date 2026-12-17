# Trazempo · Author a wave in Python
Branch: feat/trazempo-pose · ask-on-risk · one slice ~350 lines
Runner: Python 3.9 unittest + existing Cargo pose binary (offline).

## Specs
S1. “sigue con lo proximo” — accepted next milestone: Python SDK to create and modify the three-joint animation by code without rebuilding Rust. Demonstrate an original wave script with stable character and action IDs, pivots, duration and joint keys.
S2. “Guardar la corrección aparte (recomendado)” — preserve separate corrections when retiming 2s to 4s. Show +30° at both midpoints using Rust output.
S3. Agreed plan: surface script errors without losing the last valid scene. Design assumption: save new versions in fresh directories only, validate via existing Rust load before publishing; never overwrite a previous project. No editor, new dependencies or changes to Rust.

## Tasks
T1 · S1–S3 · done · worker (context backstop) · Python SDK, example, tests and usage · a4164dc + b3fd737

## Log
L1. sigue con lo proximo
L2. Base b8dd81e. Use existing JSON boundary and local prebuilt renderer; isolate test outputs.
L3. RED missing save, then ENOSPC partial directory; GREEN 28 Rust and 7 Python tests (0.386s Python), 12 eight-writer races on macOS and matching edits. RDD high (high_risk), R4-001 corrected, approved and acknowledged. Slice a4164dc–b3fd737. Linux/Windows not exercised.
