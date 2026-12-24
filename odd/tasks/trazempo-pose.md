# Trazempo · First pose prototype
Branch: feat/trazempo-pose · ask-on-risk · ~350 authored lines · one slice
Runner: rustc --edition 2024 --test prototypes/pose.rs; standalone executable for the SVG demo.

## Specs
S1. “me parace bien inicia con el desarrollo” — start with the agreed internal pose model for “Un personaje articulado (recomendado)”. First slice assumption: a three-part waving arm with parent-relative pivots and interpolated rotation, deterministic at arbitrary times.
S2. “Guardar la corrección aparte (recomendado)” — keep a wrist rotation adjustment separate from the programmed motion. Acceptance example: at 50% of a two- or four-second wave the same adjustment applies, scoped to stable character, action and joint identities. Removing it restores the base.
S3. “me gusta Trazempo sigue con la planificacion del proeycto” — use Trazempo for the demo. Proposed proof: show the original, corrected and retimed poses side by side in a standalone animated SVG on stdout. No desktop editor or Python bridge in this first prototype.

## Tasks
T1 · S1–S3 · done · worker (context backstop) · Rust pose evaluator, tests and visual demo · f7c7c22

## Log
L1. me parace bien inicia con el desarrollo
L2. Empty repository on unborn main. One dependency-free Rust experiment before selecting render or SDK dependencies. Run tests before and after implementation and check SVG structure and animation timing.
L3. a10ad8c root spec; f7c7c22 single 448-line slice including tests and artwork. RDD medium, not due (under_budget). RED 6 failed; GREEN 6 passed (0.813 s including compilation); rustfmt, -D warnings and SVG smoke passed. Browser: wrist -7° → 23° at 1/2 s and 23° at 2/4 s. Next: persist and reload adjustments.
