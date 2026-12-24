# Trazempo · Native viewport
Branch: feat/trazempo-pose · ask-on-risk · two dependent slices (~400 lines each plus lockfiles)
Runner: isolated Cargo viewer tests, release benchmark, macOS desktop smoke.

## Specs
S1. “sigue con lo proximo” — accepted next milestone: compare Vello and Skia on this Mac using the same pose, dimensions and samples. Record timing, memory and fidelity evidence and limitations, not assumed GPU performance.
S2. “donde se pueda editar manualmente” — first viewer step only: load a Python-authored project via the existing evaluator, show the animated robot with its corrections in a native desktop window. Test playback, pause and frame stepping. Manual editing remains the following milestone.

## Tasks
T1 · S1 · done · worker (context backstop) · shared drawing and renderer measurement · 33301ce
T2 · S2 · done (native smoke verified on e86cb2a) · worker (depends on T1) · native playback viewport · ce9c1cd

## Log
L1. sigue con lo proximo
L2. Baseline f5b0e6d. Risk: item 5 (graphics dependencies). Isolate new Cargo dependencies to preserve the offline SDK and engine. No GUI toolkit or backend preselected for shipping.
L3. T1: compile RED, 3 tests green. 240 frames 640² Metal, CPU readback included: median 0.434 ms Skia vs 0.622 ms Vello; independent comparison agrees. Choose Skia. RDD high/high_risk approved. Slice 33301ce (881 lines excluding tracking/lock).
L4. T2: 6 failing tests then 9 passing incl T1, focused rerun 0.364s. Independent CLI and source checks; verifier lacked compiled tests. RDD high/high_risk approved, slice ce9c1cd. Window opened on wave-2s; macOS denied screenshot. Still check Space, arrows, R, resizing and corrected wrist visually.
L5. antes de continuar puedes acomepltar el paso 4 ya tienes los permisos para que esa tarea no quede incompleta
L6. Screen capture now works: observed Scout and shortcuts at frame 0/48, 24 fps. Space rejected by macOS Accessibility; playback, stepping, reset, resize and midpoint comparison still pending.
L7. ya le di el permiso que flata sigue con al preuba
L8. Permissions work. Verified Right 0→1 on wave-2s and Space playback on a 15s scratch retiming (1, 56, 207 and automatic pause at 360). Foreground focus lost before manual pause. Remaining: manual pause, Left, restart, zoom and midpoint comparison.
L9. listo
L10. Live wave-2s on macOS: R reset to 0, Space paused at 2/48 and held, arrows stepped 24→23→24, C hid/restored the wrist correction at frame 24. Window 740×672→1920×1050→740×672 retained pose, aspect and visible controls. S2 complete.
