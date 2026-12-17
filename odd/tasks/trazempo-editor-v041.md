# Trazempo v0.4.1 · Playback, editing and safe export
Base bad08e9 · feat/trazempo-pose · macOS, isolated copies, offline.

## Specs
S1. “Usar copias del búho, stickman y gráfico. Medir cinco veces inicio, cuadros omitidos, tiempos por cuadro y memoria, con y sin exportación. Separar arranque en frío de repeticiones y medición en pantalla de pruebas sin ventana.”
S2. “Localizar el costo de los primeros cuadros antes de optimizar. Objetivo en el Mac de referencia: 96/96 actualizaciones sin exportar y al menos 95/96 al exportar en 4 de 5 pasadas. Mantener los 4 segundos y comparar memoria con la referencia.”
S3. “Registrar qué acción recibe cada clic. Probar Play, Pause, avance, retroceso y arrastre con y sin capa seleccionada. Reproducir el cambio observado antes de modificar el código. Separar evidencia nativa visible de pruebas automatizadas.”
S4. “Comprobar el panel de claves, inspector y árbol de capas a 840 × 540 y 1200 × 760. Mostrar qué objeto, propiedad y cuadro se editan. Hacer accesibles los nombres largos y la ruta completa de exportación sin tapar el lienzo.”
S5. “Probar el reemplazo de una clave cerca del límite de 1 MiB sin agrandar pistas ajenas. Si no entra, conservar pose, historial y archivos, y explicar cómo recuperarse. Verificar que borrar la última clave de Y preserve X al reabrir.”
S6. “Crear salidas privadas, coordinar la cancelación con el momento en que aparece la carpeta final y conservar mensajes de error aun sin espacio en disco. Probar cierre durante la exportación, nombres ocupados y dos trabajos simultáneos sin sobrescrituras.”
S7. “Repetir la edición, guardado, reapertura y exportación. Verificar los 816 cuadros de referencia, los 288 PNG editados y los tiempos y píxeles de los MP4 con tolerancia de compresión. Publicar en el informe local la comparación de fluidez y memoria, y las limitaciones pendientes.”

## Tasks
T1 · S1 · done · worker · eeffd33 + 840e215 (review-494f72f5a906d7f5 approved; 120 passes, 60 movies decoded, see trazempo-v041-measurements.md)
T2 · S2 · done · worker · 3be0e97 (review-c37e6e0b7b8f6e97 approved; 120/120 full coverage, 60 movies decoded)
T3 · S3 · done · worker + parent · 61a1c19 (16 actions, 12 scrub events in focused windows; no reproduction)
T4 · S4 · done · worker · 72d58fc (review-e86033502c6b3f7d approved; both sizes offscreen, live at 1200×760, isolated clipboard)
T5 · S5 · running · worker · pending
T6 · S6 · pending · worker · pending
T7 · S7 · pending · parent · pending

## Log
L1. vamos a planificar la sigueinte fase
L2. [{"op":"run","mode":"all","item":"baseline"}] · trazempo-v041 v2
