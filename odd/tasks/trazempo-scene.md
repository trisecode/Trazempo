# Trazempo · Reopenable poses
Branch: feat/trazempo-pose · ask-on-risk · one coherent slice (~500 authored lines plus moves)
Runner: cargo test --workspace --offline; compare SVG with standalone rustc output.

## Specs
S1. “me parace bien la animacion sigue con el desarrollo” — accepted next step: modular Cargo workspace with reusable Rust pose engine. Preserve the greeting SVG and six existing tests.
S2. “Guardar la corrección aparte (recomendado)” — save and reopen the scene and independent edits. Verify direct seeking and the same +30° wrist correction halfway through 2s and 4s after reload; removing edits restores the base.
S3. Proposed implementation: validated JSON scene and edits, runnable greeting example with save to a new directory and load to SVG stdout. Reject invalid input without modifying saved files. No editor or Python yet.

## Tasks
T1 · S1–S3 · in progress · worker (context backstop) · workspace and persistence · commit pending

## Log
L1. me parace bien la animacion sigue con el desarrollo
L2. Baseline 82cb98d. Risk: item 5 (Cargo dependencies). Compare output before and after; validate round trip in isolated directories.
