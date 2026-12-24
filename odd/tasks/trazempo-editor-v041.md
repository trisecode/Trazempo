# Trazempo v0.4.1 · Playback, editing and safe export
Base 7866ce3 · feat/trazempo-pose · macOS, isolated copies, offline.

## Specs
S1. “Usar copias del búho, stickman y gráfico. Medir cinco veces inicio, cuadros omitidos, tiempos por cuadro y memoria, con y sin exportación. Separar arranque en frío de repeticiones y medición en pantalla de pruebas sin ventana.”
S2. “Localizar el costo de los primeros cuadros antes de optimizar. Objetivo en el Mac de referencia: 96/96 actualizaciones sin exportar y al menos 95/96 al exportar en 4 de 5 pasadas. Mantener los 4 segundos y comparar memoria con la referencia.”
S3. “Registrar qué acción recibe cada clic. Probar Play, Pause, avance, retroceso y arrastre con y sin capa seleccionada. Reproducir el cambio observado antes de modificar el código. Separar evidencia nativa visible de pruebas automatizadas.”
S4. “Comprobar el panel de claves, inspector y árbol de capas a 840 × 540 y 1200 × 760. Mostrar qué objeto, propiedad y cuadro se editan. Hacer accesibles los nombres largos y la ruta completa de exportación sin tapar el lienzo.”
S5. “Probar el reemplazo de una clave cerca del límite de 1 MiB sin agrandar pistas ajenas. Si no entra, conservar pose, historial y archivos, y explicar cómo recuperarse. Verificar que borrar la última clave de Y preserve X al reabrir.”
S6. “Crear salidas privadas, coordinar la cancelación con el momento en que aparece la carpeta final y conservar mensajes de error aun sin espacio en disco. Probar cierre durante la exportación, nombres ocupados y dos trabajos simultáneos sin sobrescrituras.”
S7. “Repetir la edición, guardado, reapertura y exportación. Verificar los 816 cuadros de referencia, los 288 PNG editados y los tiempos y píxeles de los MP4 con tolerancia de compresión. Publicar en el informe local la comparación de fluidez y memoria, y las limitaciones pendientes.”

## Tasks
T1 · S1 · done · worker · 3705f45 + 2fee527 (review-494f72f5a906d7f5 approved; 120 passes, 60 movies decoded, see trazempo-v041-measurements.md)
T2 · S2 · done · worker · d20a4a5 (review-c37e6e0b7b8f6e97 approved; 120/120 full coverage, 60 movies decoded)
T3 · S3 · done · worker + parent · b7ac15c (16 actions, 12 scrub events in focused windows; no reproduction)
T4 · S4 · done · worker · 79ad333 (review-e86033502c6b3f7d approved; both sizes offscreen, live at 1200×760, isolated clipboard)
T5 · S5 · blocked · worker + parent · b1acccc + 9a4ed84 (10 tests pass; review-e27aeceb23bf79f8 escalated on normalized time vs seconds; animation.rs:200)
T6 · S6 · done · worker · 5e1a283 (review-defaa19128625c88 approved; 6 tests, live close, simulated write limit)
T7 · S7 · done · parent + worker · d47cca7 (160 tests; 816 reference frames; 288 PNG and MP4 samples; windowed 12/12, offscreen 5/12 groups; combined performance check failed)

## Log
L1. vamos a planificar la sigueinte fase
L2. [{"op":"run","mode":"all","item":"baseline"}] · trazempo-v041 v2
L3. Liberar ese bloqueo · release of review-e27aeceb23bf79f8 committed; rejection stands, no retry. S5 functional checks passed, not review-approved.
L4. acompleta la fase
L5. Final report: trazempo-v041-measurements.md. The initial T2 benchmark passed, but sustained offscreen performance on 5e1a283 remains unresolved. No release approval.
