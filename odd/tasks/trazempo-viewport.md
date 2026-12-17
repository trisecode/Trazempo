# Trazempo · Native viewport
Branch: feat/trazempo-pose · ask-on-risk · two dependent slices (~400 lines each plus lockfiles)
Runner: isolated Cargo viewer tests, release benchmark, macOS desktop smoke.

## Specs
S1. “sigue con lo proximo” — accepted next milestone: compare Vello and Skia on this Mac using the same pose, dimensions and samples. Record timing, memory and fidelity evidence and limitations, not assumed GPU performance.
S2. “donde se pueda editar manualmente” — first viewer step only: load a Python-authored project via the existing evaluator, show the animated robot with its corrections in a native desktop window. Test playback, pause and frame stepping. Manual editing remains the following milestone.

## Tasks
T1 · S1 · in progress · worker (context backstop) · shared drawing and renderer measurement · commit pending
T2 · S2 · pending · worker (depends on T1) · native playback viewport · commit pending

## Log
L1. sigue con lo proximo
L2. Baseline f502711. Risk: item 5 (graphics dependencies). Isolate new Cargo dependencies to preserve the offline SDK and engine. No GUI toolkit or backend preselected for shipping.
