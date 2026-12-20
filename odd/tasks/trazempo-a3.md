# Trazempo A3 · Vela
Door to wave, feat/trazempo-pose. Local work units; Python unittest, native graph audit, render comparisons. No publication.
Evidence: exports/trazempo-a3.6Zd4e94w/ (local, not committed). Preserve originals. Stop for pilot review.

## Specs
S1 · «Fijar los controles y trabajar sobre copias» · «Aclarar cómo se mide el agarre».
S2 · «Probar una mano cartoon con el formato actual» · «Decidir si hace falta cambiar el formato». «Usar en una copia solo la mano, la manga y la manija de Vela. Probar agarre, liberación y palma abierta con las sustituciones que ya admite el grafo v3. Medir tamaño y complejidad; no cargar los 120 SVG en cada plano.»
S3 · «Preparar la actuación desde Python» · «Resolver el movimiento y las capas en Rust». «Elegir los dibujos por personaje, estilo, lado anatómico, vista y acción. Mantener separados el dibujo y el color. Conservar los eventos del plano y avisar si falta una variante, sin sustituir una palma por un puño.» «Mantener la muñeca libre después de soltar.»
S4 · «Revisar con vos la primera toma cartoon». «Mostrar original y propuesta al mismo tamaño, con detalle de ambos brazos antes, durante y después de soltar. Revisar los cuadros vecinos y un fragmento corto sin audio a velocidad normal. Esperar tu aprobación o corregir antes de ampliar a los otros estilos.»
S5 · «Aplicar la misma acción a anime y minimalista» · «Comprobar el giro y los apoyos en el plano 03».
S6 · «Probar una corrección local en el editor» · «E1: verificar proyectos anteriores y entradas inválidas» · «E2: deshacer, rehacer, guardar copia y exportar».
S7 · «V3: validar el agarre y el saludo en los tres estilos» · «Comparar resultados y decidir el cierre de A3». «Mejorar el contraste en anime» · «Ajustar solo la lectura de la mano en sombra y volver a comparar, sin cambiar los tiempos ni el agarre.»

## Tasks
T1 S1–S2 · inline · done · controls and v3 fit, 5f50846
T2 S3–S4 · inline · done · pilot and review, 0ed9315
T3 S5 · inline · done · styles and turn, d3d90b1
T4 S6 · inline · done · editing and compatibility, 8d5c6ed
T5 S7 · inline · done · accepted anime revision, 0d1e8ae

## Log
L1 · «haz me el plan para la sigueinte fase»
L2 · 2026-12-20 · trazempo-a3 v2: {"op":"run","mode":"all","item":"baseline"}. No format migration or feature beyond the approved plan.
L3 · 458 frozen files. Identical contact tables and 96 Hz audit on nine copies reproduced old vs corrected scene metrics: 02 = 0.007012 vs 0.031196 px; 04 = 0.166045 vs 0.166026 px. See measure/reconciliation.json. Vela contact [39,80) at 24 fps, hand origin vs handle center (218,-448).
L4 · «Aprobar el piloto y continuar». pilot/cartoon-01, Compare.mp4, 224 SDK + 2 example tests passed. Contact unchanged after bounded correction (100/116/136); a lone key breaks grip.
L5 · 15 hand geometries; unchanged shot03 support floor y=980, horizontal heel span 2.46 px. E1: 45 graph tests, 12 boundary/invalid probes, matching legacy pixels. E2: 50 viewer tests including combined fixture; 240 PNG frames match reopened edit, not Original. Contacts reordered but equal by ID.
L6 · V3: 960 samples/style, 7,680 preserved transforms and 164 grip samples/style, max 0.031196 px. Neighbor frames show attached cuffs; anime fingers have lower contrast at release. 224 SDK + 3 example tests passed. Four silent 132-frame comparison clips in review/, 95 files in Review.sha256, 458 frozen files verified. Awaiting human decision; no A4.
L7 · «Mejorar el contraste en anime». Reopen V3 for the anime glove only. Preserve review/ as the before control.
L8 · 0d1e8ae: anime grip/release front paint only, 16.01 → 25.93 mean luma separation (frames 80–89), 0.031196 px grip; 3,248 samples across reopen. Four example and 224 SDK tests passed. contrast/Compare.mp4 and contrast/Detail.png, 30 files verified. Awaiting revised review.
L9 · «Aprobar el ajuste y cerrar A3». Final comparison: contrast/Styles.mp4. Reopen editor/cartoon-edited, contrast/anime-edited and editor/minimal-edited. A3 closed; A4 not started.
