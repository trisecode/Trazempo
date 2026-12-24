# v0.14 · Corrección de una mano desde el montaje
A7 closed with debt. Use an isolated copy of the cartoon A6 montage; keep original material untouched.
Delivery: local work units, ask-on-risk for publishing. Forecast: 400–800 authored lines, split baseline, swap, timing, persistence and validation.

## Specs
S1 «Fijar el plano de prueba y su referencia en el montaje» — «Registrar actor, mano, fotogramas, dibujo, eventos de contacto, audio y plano referenciado antes de editar.»
S2 «Corregir una mano sin cambiar el personaje compartido» — «Seleccionar plano, actor y mano; sustituir el dibujo solo en el tramo elegido. Comparar con el original y verificar que otro plano y otro actor no cambian.»
S3 «Ajustar el movimiento entre poses» — «Ver los fotogramas vecinos, mover una pose intermedia y ajustar su curva. Mantener los instantes de agarre y suelta y la sincronía con el audio.»
S4 «Probar deshacer, guardar y reabrir desde el montaje» — «Verificar qué plano reproduce el montaje; guardar una copia no debe redirigirlo por sí solo.»
S5 «Validar el flujo con un artista y decidir el cierre» — «Sin scripts ni intervención del agente: corregir, comparar, deshacer y reabrir. Registrar tiempo, errores, ayuda y ediciones perdidas. Informar E2 y P1 por separado.»

## Tasks
T1 S1 · worker · done · commit a43f6dd
T2 S2 · editor · done · commits baf8b81 + 31e4587 (native swap verified; independent help byte comparison and parent tests passed)
T3 S3 · editor · done · 587f9fd
T4 S4 · done · f80eae9 · native preview/undo/redo/reopen passed; full suites 490 passed, 1 ignored. Initial independent logs vanished; user-requested independent run returned 7 + 27 passed, exit 0 for both. Evidence: /tmp/trazempo-v014-evidence.AR0kEc6f/. Agent proxy: 2:56, pose correction (not drawing substitution), reopened corrected shot; no human P1.
T5 S5 · complete (human self-report): hand drawing changed and compared without guidance; corrected montage reopened without lost work. «no hubo dudas». Duration not reported; no timing benchmark.

## Log
L1 «hazme el plan para la sigueinte fase»
L2 User ran the full plan-v014 checklist starting with base. The current A6 sequence points welcome to shot02 after 192 frames; verify against its own files, not the older v0.12 montage.
