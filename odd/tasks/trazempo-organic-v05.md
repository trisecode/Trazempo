# Trazempo v0.5 · Organic animation
Base cae5ac29ff596ec0838ddcbb905bb2adcefaa544 · preserve previous formats, source projects and corrections. Checklist trazempo-v05 v2, Run all.

## Specs
S1. «Fijar las referencias y medir el costo actual» · «Conservar las dos tomas de cada corto. Medir geometría repetida, tamaño, tiempos y memoria. Verificar los 816 cuadros históricos y los 720 de la segunda toma.»
S2. «Resolver un brazo de dos segmentos en Rust» · «Hombro, codo y muñeca. Probar objetivos alcanzables, fuera de alcance y alineados, sin invertir el codo ni alargar el brazo.»
S3. «Crear y guardar controles desde Python» · «Exponer cadenas reutilizables, objetivos y dirección de flexión. Conservar IDs, validación y proyectos anteriores sin migración.»
S4. «Deformar una manga continua en el sorbo» · «Interpolar curvas compatibles y acompañar la flexión con pliegues. Evaluar la silueta y el contacto de taza, mano y labios.»
S5. «Editar la mano sin romper el brazo» · «Mover el objetivo, comparar, deshacer, guardar copia, regenerar y reabrir. Comprobar que el render y la exportación coincidan.»
S6. «Probar velocidad y agarre en la pelea» · «Controlar arcos, anticipación y recuperación. Verificar el agarre del martillo y los reflejos. Medir si la geometría reutilizada reduce el proyecto.» «Reducir al menos un 50 % el tamaño del proyecto de combate.»
S7. «Permitir elasticidad intencional en el cartoon» · «Activar estiramiento solo donde se pida. Conservar ritmo, guantes y calzado conectados. Probar movimiento secundario con desfase.»
S8. «Comparar las tres escenas y decidir el cierre» · «Exportar 720 cuadros en 1080p24. Comparar a velocidad normal y en detalle, medir tamaño, código, memoria y reproducción. Repetir regresiones y revisar el resultado artístico con vos.» «Mantener los 24 fps de reproducción en los tres cortos.» «resuelvelo antes de avanzar»

## Tasks
T1 · S1 · worker + parent · done · 3fe93d8
T2 · S2 · worker · done · d0abae9 (9 focused tests, 75 total)
T3 · S3 · workers + parent · done · a7b3c05, 05038f3
T4 · S4 · workers + parent · done · 5f4a537, 92b2008, 25bb4fa, dafe4a2, a2758a8 (rain: 190,078 B, 490 nodes, 288 frames, rim aligned f65–77)
T5 · S5 · worker + independent checks · done · da54671
T6 · S6 · worker + parent · done · f1cc1e4 (505,299 B, −51.26%, eight controllers, 192 grip and reflection frames)
T7 · S7 · worker + verifier · done · 17f1126 engine and SDK approved review-feb68fd3dfc0a3e5; 88 Rust, 30 Python, 480 unchanged frames, 4×4 glove; 290ac54 swing 426,340 B, 1,440 joins, 240 frames, 82 viewer tests and 2,256 historical frames passed
T8 · S8 · technical verification done · 3f2e7d3 and 1b7ecb1 · exports and comparisons verified; cold before 717/720 then 710/720. After correction: 4,320/4,320 over 18 passes plus 1,440/1,440 after the Back fix. Artistic evaluation pending. See docs/showcase-v05.md.

## Log
L1. ya se ve mejor la anotomia de los personajes flatan detalles pero creoq ue es por las capacidades actuale spero ya hubo mejoras, seguimos con la sigueinte fase para que hagas el plan o seguimos mejorado la animacion
L2. Planificar la v0.5 (recomendado)
L3. Run all: «1 · Fijar las referencias y medir el costo actual» (trazempo-v05 v2).
L4. T1: 816 legacy + 1,440 showcase frames passed. Duel retake 1,036,670 B, estimated duplicate payload 11,924 B. Review review-8170c3331ea14231 approved. Follow-ups: bound checker duration externally and independently check 720 per take.
L5. T3: independent verifier reproduced malformed enum acceptance; fixed and rechecked including numeric inputs. 81 Rust, 24 Python, CLI differential, 2,256 unchanged frames and 24 new wrist frames. review-fe2e8797a7f71171 approved. Preserve existing group IDs separately from new controllers to avoid incompatible rotation/scale sidecars.
L6. R3-001 required rendering the solved sleeve. Two raster tests failed before 92b2008 and passed after. User authorized recovery of review-69d35efcef1fc840 for expanded scope. Corrected engine + renderer approved review-2c27c1c4f6b79be9; editor geometry approved review-8d9f5b441929bc59. 85 engine, 80 viewer, 28 SDK tests, 2,256 legacy frames. Check multiple playhead positions in T5.
L7. T5 review-4c3a787d598d9760 approved. 82 viewer tests, independent two-frame probes, real rain mounted offscreen AppKit Arm Target, f60/72/84, undo/redo, comparison, Save Copy, regeneration and export all passed. 288 PNGs and timestamps exact. Visible canvas input failed focus; not a live mouse proof. Logs: target/v05/tea-final/.

L8. resuelvelo antes de avanzar
