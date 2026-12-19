# Trazempo v0.10 · Expressions, dialogue and lip sync
Base 4a044bc07e4e4c07c99ad9072d01d9e1d7cd1712. Local only; preserve earlier projects, media and approved sync.
Approved checklist trazempo-v010 v2, Run all. Target ≤1 frame at verified lip markers; distinguish automatic and corrected results.

## Specs
S1. “Pip, Vela y Oro a 1080p24. Elegir frases completas con pausas, transcribirlas y marcar cierres labiales a mano. Conservar v0.9 como referencia.”
S2. “Neutralidad, alegría, tristeza, enojo, sorpresa y esfuerzo. Probar transiciones y parpadeos sin interrumpir el habla.”
S3. “Reposo, cierre M/B/P, F, A, E/I, O, U y L. Adaptar las ocho formas a los tres perfiles y revisar en cámara lenta.”
S4. “Asociar personaje y clip de voz por ID. Mover y recortar la frase junto con sus marcas sin afectar música, efectos ni otras voces.”
S5. “Generar una propuesta desde texto, duración y pausas. Usar el reloj de 48 kHz. Comparar contra marcas manuales independientes y detectar tramos dudosos.”
S6. “Anticipar vocales, conservar cierres y evitar vibraciones. Volver a la expresión de base en las pausas. Revisar la misma frase con dos intenciones.”
S7. “Abrir con aviso y conservar el archivo (recomendado)” — “Permitir editar la escena sin activar los labios y conservar el archivo intacto en Guardar copia. No exportar diálogo sin advertirlo.” “Seleccionar, mover, cambiar y bloquear marcas. Probar deshacer, rehacer, regenerar, guardar copia y reabrir sin perder correcciones.”
S8. “Una toma continua con turnos, reacción silenciosa y una superposición breve. Sin animar la boca del oyente por la voz ajena.”
S9. “Tres primeros planos y un diálogo editables, cuatro MP4 con audio y una comparación lenta. Medir sincronización final, reproducción a 24 fps y compatibilidad con v0.9.”

## Tasks
T1 S1 · reference closeups and speech · worker · done · dbdc644 3b604e5 review-e3733004d6fdb0bd approved; 2685ed3 · 7 tests, 55 unchanged files, 12 acoustic estimates.
T2 S2 · independent expressions · SDK · done · cf1e2c4 review-b87b25abf43b37ff approved, 134 SDK, refined 18 portraits, 159 paired lower-face comparisons; hand-keyed speech.
T3 S3 · viseme art · SDK · done · c4b46fe · 139 SDK, 24 poses and 108 silent slow frames in target/v010/visemes/final.
T4 S4 · dialogue bindings · SDK · done · 96a83d0 · 6 focused, 145 SDK; non-destructive source-relative marks.
T5 S5 · offline alignment · SDK · done · 944679a · 152 SDK, automatic 9/12 within one frame; empieza +1.320/+1.440/+2.040 frames; 16 uncertain intervals.
T6 S6 · articulation and acting · SDK · done · 8b87d71 review-65c95444518a323a approved, 157 SDK; 753 exposures, automatic 9/12 → corrected 12/12, visible worst 0.640f.
T7 S7 · timeline and corrections · native editor · done · 78e801e restores recognized score content equality; 180 viewer tests, 55 reference hashes, 102 independent observations across three revisions. All eight regressions fixed; ten opaque companions preserved. AppKit canceled export without output and saved an identical draft; modal wording not captured. Historical blocker: bc2106b review-6416ba9e13302e0a terminal stop; 49 tests passed, 10 opaque cases preserved, 8 recognized-score Save Copy/export regressions after touch or identical replacement (e541845 controls approved review-36d9d67b7b198d5d; isolated 03f62a3 rejected review-5fcd5d7d59d4c7a7, malformed/oversize unrelated drafts; graph_playback.rs:128 contradicts return-type claim; preflight unsupported; independent 34/34 suites, 24/26 differential: two trailing-comma drafts silently omitted from Save Copy, originals unchanged) · b1602ca standalone dialogue model (5 tests); 41b0b63 + 9dd4365 protected rebake review-a3eaa17acde636a7 approved, 134 tests, 51 differential cases on shared parser. 5794e24 workspace: 30 tests passed, independent 27 baseline/33 candidate, 63/63 legacy files identical (excludes later correction), review-bf1adeb6efc307b4 correction 4495800 passed 37 tests (simulated device); scope_changed recovery recorded before the historical rejection above. Final verification independent, not a new receipt.
T8 S8 · exchange · examples · done · a307476 · 132 frames, 110 ms overlap, 77 listener frames, target/v010/exchange/preview/pip-vela-exchange.mp4.
T9 S9 · demonstrations and proof · local media · done · 275196d review-e6526d1d71538bb1 approved; startup-01 383/383 within 2000 samples, max 1363, 66 identical differential observations. Original evidence · exports/trazempo-v010/ (local only): 4 projects, 5 videos, 383 frames; 12/16 automatic vs 16/16 decoded corrected MBP landmarks (max 0.64f); 55 locks intact. AppKit 383/383 images; Pip f1 cold +2428 samples (post-raster to submit spike), warm +1257. See playback.txt; no physical latency claim.

## Log
L1. “hazme la planificacion para la sigueinte fase”
L2. “Do step 1 next: "1 · Preparar primeros planos y referencias de voz" (baseline); it is marked running. Then report it with gentle_ui update {patch: {items: [{id: "baseline", status: "done"}]}} (or "failed" with a note), and go on through the next pending steps the same way (mark each running, do it, report it) until none is pending or the user stops the plan.”
L3. “resulvelo o apsa a la sigueinte fase lo qeu veas mejor” — continue independent T8 without changing T7 authority.
L4. “se ve mobien tanto el automatico como el de con correcion, duda seguimso con la sigueinte fase o resolvermos los pasos que no quedaron bien”
L5. “ok cierralas” — finish T7 and T9; preserve approved automatic and corrected media.
L6. target/v010/cold/runs/pip-prewarm-01: 4 focus failures and 5 timing failures. pip-prewarm-02: 9 timing failures, including controls, with reserved desktop. Do not apply experimental prewarm.patch.
L7. “termina lo que flata” — “Abrir con aviso y conservar el archivo (recomendado)” — “Permitir editar la escena sin activar los labios y conservar el archivo intacto en Guardar copia. No exportar diálogo sin advertirlo.”
L8. “terminala” — “Sí, desactivarla solo en este clon y terminar”. Clone-local review off, global on. Preserve earlier rejection. Verify both save and export modes after metadata changes and identical replacement.
