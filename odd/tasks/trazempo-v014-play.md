# v0.14 · Playback validation
Compare the same native montage on the same machine. No engine correction without observed evidence. Linked workflow: trazempo-v014.md.

## Specs
S1 «Comparar debug y release en el mismo montaje» — «Tres pasadas por compilación desde global 190, con la misma ventana y resolución. Registrar avance, cambios reales del lienzo, pausas y cruce 191→192.»
S2 «Medir dónde se pierde el tiempo» — separate clock, preparation, render and presentation if reproduced.
S3 «Corregir solo la causa demostrada» — regression test where deterministic, preserve export.
S4 «Repetir la medición y verificar el flujo existente» — Pause, stepping, cut and saved corrected shot.
S5 «Validar con un artista sin guía» — time, errors, assistance, lost edits.

## Tasks
T1 S1 · worker · done · 778f667
T2 S2 · profiling release startup hold · running · commit —
T3 S3 · conditional correction · pending · commit —
T4 S4 · verification · pending · commit —
T5 S5 · human validation · pending · commit —

## Log
L1 «planificame como lo vas a realizar y corregir esos cambios»
L2 Run all play-release-validation approved. Existing debug case: PID 30840, global 190→206 in 10.31 s, paused at 206; previous artifacts under /tmp/trazempo-gui-evidence.jmZgkLJ9/. Use isolated clean copies, no personal data.
