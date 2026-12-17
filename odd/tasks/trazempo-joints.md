# Trazempo · Interactive joint editing
Branch: feat/trazempo-pose · ask-on-risk · one integrated editor slice (~600 authored lines)
Runner: cargo test --locked --manifest-path apps/viewer/Cargo.toml; native smoke if available.

## Specs
S1. “sigue con lo proximo” — accepted next milestone: select shoulder, elbow or wrist and rotate with the mouse in the native viewer. Show the result immediately at the paused frame and preserve playback.
S2. “Guardar la corrección aparte (recomendado)” — reversible, action-relative corrections; undo/redo and toggle visibility. Save as a new project without changing the source, preserving previous corrections. Check reopened poses including wrist at midpoint and after retiming.

## Tasks
T1 · S1–S2 · done · worker (context backstop) · native interaction and versioning · d5e8faf + 4a9d2e3

## Log
L1. sigue con lo proximo
L2. Base 9e1f552. Risk: item 3 (existing viewer dispatch and drawing). macOS screen capture unavailable last milestone; verify state and rendering via tests independently of screenshots.
L3. RED editor, handles and help; GREEN 18 tests including synthetic AppKit and pixel probes (independent 12.127s), 6 differential cases matched. Slice d5e8faf–4a9d2e3: RDD high/high_risk approved after help correction. Window launched, live screenshot denied. Follow up symlink retargeting, long names and blocking I/O.
