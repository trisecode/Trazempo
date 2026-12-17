# Trazempo · Native viewport
Branch: feat/trazempo-pose · ask-on-risk · two dependent slices (~400 lines each plus lockfiles)
Runner: isolated Cargo viewer tests, release benchmark, macOS desktop smoke.

## Specs
S1. “sigue con lo proximo” — accepted next milestone: compare Vello and Skia on this Mac using the same pose, dimensions and samples. Record timing, memory and fidelity evidence and limitations, not assumed GPU performance.
S2. “donde se pueda editar manualmente” — first viewer step only: load a Python-authored project via the existing evaluator, show the animated robot with its corrections in a native desktop window. Test playback, pause and frame stepping. Manual editing remains the following milestone.

## Tasks
T1 · S1 · done · worker (context backstop) · shared drawing and renderer measurement · d7a8fe4
T2 · S2 · blocked on macOS screen recording permission for visual smoke · worker (depends on T1) · native playback viewport · 51a9cb6

## Log
L1. sigue con lo proximo
L2. Baseline f502711. Risk: item 5 (graphics dependencies). Isolate new Cargo dependencies to preserve the offline SDK and engine. No GUI toolkit or backend preselected for shipping.
L3. T1: compile RED, 3 tests green. 240 frames 640² Metal, CPU readback included: median 0.434 ms Skia vs 0.622 ms Vello; independent comparison agrees. Choose Skia. RDD high/high_risk approved. Slice d7a8fe4 (881 lines excluding tracking/lock).
L4. T2: 6 failing tests then 9 passing incl T1, focused rerun 0.364s. Independent CLI and source checks; verifier lacked compiled tests. RDD high/high_risk approved, slice 51a9cb6. Window opened on wave-2s; macOS denied screenshot. Still check Space, arrows, R, resizing and corrected wrist visually.
