# v0.14 · Playback validation
Compare the same native montage on the same machine. No engine correction without observed evidence. Linked workflow: trazempo-v014.md.

## Specs
S1 «Comparar debug y release en el mismo montaje» — «Tres pasadas por compilación desde global 190, con la misma ventana y resolución. Registrar avance, cambios reales del lienzo, pausas y cruce 191→192.»
S2 «Medir dónde se pierde el tiempo» — separate clock, preparation, render and presentation if reproduced.
S3 «Corregir solo la causa demostrada» — regression test where deterministic, preserve export.
S4 «Repetir la medición y verificar el flujo existente» — Pause, stepping, cut and saved corrected shot.
S5 «Validar con un artista sin guía» — time, errors, assistance, lost edits.

## Tasks
T1 S1 · worker · done · 946bba1
T2 S2 · done · 4806575 · 24 causal release runs
T3 S3 · done · cf1451f · 491 suite tests passed, 1 ignored; independent verification passed 16/16 (/tmp/trazempo-s3.ogdpDj).
T4 S4 · done on c8fdd12 · docs/studio/v014-play-final.md; six native runs passed on silent A6. Earlier cf1451f was not cleared: debug stalled 1.45–3.13 s; see v014-play-verify.md.
T4a S2/S4 · reproduced in paired 10.6s headless trials: exact-only discarded 121 due frames, 52 delivered, max hold 7.955s; latest due delivered 251, max hold 0.173s. target/v014-play-debug/headless-{base,latest}.log. Native recheck still required.
T4b S3/S4 · done headlessly · c8fdd12 · independent 36/36 pass (/tmp/trazempo-verifier.il02ofho/probe.log); full suites 498 passed, 1 ignored. T4 final native matrix pending.
T5 S5 · complete by human self-report: «Completé la edición sin guía»; corrected drawing persisted after reopening, no lost work, «no hubo dudas». Duration not reported. v0.14 workflow closed.

## Log
L1 «planificame como lo vas a realizar y corregir esos cambios»
L2 Run all play-release-validation approved. Existing debug case: PID 30840, global 190→206 in 10.31 s, paused at 206; previous artifacts under /tmp/trazempo-gui-evidence.jmZgkLJ9/. Use isolated clean copies, no personal data.
