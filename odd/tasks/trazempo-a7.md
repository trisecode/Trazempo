# Trazempo A7 · Integral validation
feat/trazempo-pose · exports/trazempo-a7.F2JmixY2/ · A0–A6 bundles read-only.
No publishing, audio playback, recruitment or v0.14 start without separate authorization.

## Specs
S1 · «Inventariar entregas y congelar la línea base». «Reunir A0–A6: manifiestos, commits, proyectos editables y límites abiertos (subtítulo de Oro, fonemas, estilos sin render completo). Verificar hashes antes de tocar nada.»
S2 · «B0/T7: repetir la verificación independiente de fuentes». «Inventario de hashes originales, Vela corregida y v0.13. Repetir T7 sobre arte desprendido o cruzado, manga/puño real de Pip, fuentes ocultas y bloqueadas, y ciclos. Archivar registros independientes; las pruebas locales verdes no cierran T7.»
S3 · «E1: controles de compatibilidad hacia atrás». «Proyectos legacy sin estilo, solo pintura y reinterpretación. Variantes faltantes, anclas inválidas, ciclos y cada límite del grafo en capacidad y por encima. La serialización legacy y los píxeles de referencia no deben cambiar.»
S4 · «E2: editar, deshacer, guardar, reabrir y exportar». «Editar un actor tras ajuste manual de muñeca, cambio de orientación, diálogo horneado y manga enlazada. Deshacer, rehacer, Save Copy, reabrir y exportar con Original activo. Puntos retirados deben producir conflicto, no descartar correcciones.»
S5 · «E3: revalidar exportación sobre la línea base congelada». «Vista previa, fotogramas sin pérdida y video decodificado del corto cartoon y fragmentos. Cortes, primer y último cuadro, cancelación y destino existente. El audio se comprueba aparte, sin reproducirlo.»
S6 · «E4: medir rendimiento frío y caliente». «Misma máquina y proyecto: minutos de autoría, variantes, tamaño de grafo, tiempos de evaluación/render, p50/p95/máximo, memoria pico, tirones y cuadros perdidos. Comparar con la línea base; investigar los peores picos aunque la mediana mejore.»
S7 · «P1: prueba de flujo de trabajo con un artista». «Editar una mano, intercambiar dibujo, retimar un breakdown, comparar, deshacer y reabrir en un montaje. Registrar tiempo, errores y trabajo perdido; verificar qué plano referencia realmente la secuencia. Requiere tu participación o la de un artista que designes.»
S8 · «Comparar costo de autoría entre estilos y flujos». «Con los datos de P1 y E4: cuánto cuesta corregir un plano en cada estilo y con cada herramienta. Separar medición de gusto; documentar dónde el editor todavía obliga a rodeos.»
S9 · «Consolidar la revisión artística firmada». «Reunir las aprobaciones de A1–A6 con sus fechas y alcances, y los límites abiertos. Tu firma de revisión cierra el criterio artístico; no equivale a validación del público.»
S10 · «Listar limitaciones sin resolver antes de v0.14». «Subtítulo de Oro, fonemas sin marcas silábicas, estilos sin corto completo, identidad no evaluada en A4, historial de escenario. Decidir cuáles bloquean v0.14 y cuáles se aceptan como deuda documentada.»
S11 · «Redactar el informe integral B0 + E1–E4 + P1». «Un documento con veredictos por prueba, evidencia enlazada, métricas y dissent. Distinguir aprobado, fallido y no evaluado; nada de pases inferidos.»
S12 · «Revisar con vos el informe y las comparativas». «Mostrar resultados, picos de rendimiento y límites. Esperar tu decisión antes de cerrar.»
S13 · «Decidir el cierre de A7 y la puerta a v0.14». «Cerrar solo con tu aprobación explícita. Si se aprueba, dejar registrada la entrada a v0.14 (editor profesional) sin iniciarla automáticamente.»

## Tasks
T1 S1–S2 · inventory and independent T7 · done · commit pending
T2 S3–S5 · compatibility, editor and export · E1/E2/E3 passed · commit pending
T3 S6–S8 · performance, artist workflow and cost · active E4 · commit pending
T4 S9–S10 · signed art review and limits · confirmed 2026-12-21 · commit pending
T5 S11–S12 · integral report and owner review · pending · commit pending
T6 S13 · closure decision · pending · commit pending

## Log
L1 · «hazme el plan para la sigueinte fase»
L2 · trazempo-a7 v2: {"op":"run","mode":"all","item":"inventory"}
L3 · S1: 12 manifests 3707 entries, FROZEN 433 (root-relative paths). S2 T7 approved 8/8 cases both commits; parent supplemented v013 271/271 incl 177 WAV. t7/README.md + logs archived.
L7 · S8 partial documented in cost/README.md: no human timings or cross-style authoring comparison. S9/S10 prepared in review/Art-Limits.md, not signed. Await owner decisions.
L6 · Independent P1 completed partially: six steps by native buttons, no lost work; 13m10s agent execution, not artist time. Parent reran Adenda.md: 131 outside pixels in two regions (30/101), only hand geometry changed, cuff/sleeve intact. Original raster assertion remains failed; ruler/shortcuts unverified. Owner chose «Continuar con P1 parcial documentado». S8 consolidation proceeds without human timing; A7 remains open.
L5 · E4 partial: 34 evidence hashes verified; 34560 evaluations and 2016 sampled renders. Full minimal pilot hit 240 s limit. No approved budget; spikes not causally isolated. No performance pass. Owner requested independent execution of Tarea.md; agent times do not represent human authoring.
L4 · E1 approved (legacy 1008 frames, limits exact). E2 approved backend (114 IDs, 8/8 export, landmark conflict). E3 revalidated 2030 frames + 3 failure checks.
L8 · Form trazempo-a7-decisions: «Sí, confirmo el alcance artístico documentado»; «Aceptar todos como deuda explícita, manteniendo E4/P1/S8 parciales»; date «2026-12-21». No historical dates supplied. Closure not authorized.
L9 · «Aprobar el informe y cerrar A7 con deuda». T5 accepted; T6 closed. T3 incomplete coverage retained as debt, not a pass. v0.14 not started.
