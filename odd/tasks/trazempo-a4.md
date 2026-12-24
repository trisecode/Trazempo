# Trazempo A4 · Cast, props and sets
feat/trazempo-pose · local evidence exports/trazempo-a4.TNFSr4w9/ · preserve A3; no publication.
Delivery: ask-on-risk, forecast >400 authored lines; slice by task. Visual assets: render and inspect; behavior: test first.

## Specs
S1 · «Fijar los controles de A3 y de la entrega del paquete». «Verificar los originales y trabajar sobre copias. Registrar los tiempos, apoyos, manos y capas de los planos 02, 03 y 04. Usar la última versión de anime aprobada.»
S2 · «Definir qué distingue a Pip y a Oro». «Comparar sus siluetas con Vela a la misma escala. Marcar proporciones, rasgos asimétricos, hombros, codos, muñecas, cadera y apoyos antes de dibujar la ropa.»
S3 · «Dibujar a Pip y a Oro en los tres estilos». «Preparar seis estudios originales en cartoon, anime y minimalista. Comparar silueta, línea, gris y color con v0.13. La forma debe distinguirse incluso sin pintura.» «Diferenciar más a Oro minimalista».
S4 · «Revisar con vos los seis diseños antes de animar». «Mostrar a los tres personajes juntos y un detalle de cada agarre. Esperar tu aprobación o corregir solo las variantes que no funcionen.»
S5 · «V1: comprobar identidad, estilo y acción por separado». «Preparar láminas sin etiquetas y comparar con el control repintado. Resolver con vos la prueba con observadores. La omisión de A1 no se hereda: sin respuestas, V1 queda sin evaluar.» «Hacer el piloto con 12 personas».
S6 · «Preparar vistas, manos y mangas intercambiables». «Construir ambos perfiles, frente, tres cuartos y espalda de Pip y Oro. Dibujar manos para sostener, recibir y soltar. Verificar pivotes, puños y asimetrías; registrar vistas faltantes.»
S7 · «Adaptar el paquete, sus agarres y la puerta». «Dibujar los objetos en los tres estilos. Conservar identificadores y puntos de contacto. Separar las superficies que quedan por delante y por detrás de los dedos.»
S8 · «Adaptar los escenarios sin cambiar a los actores». «Probar la entrada, el pasillo y el taller. Comparar fondos en gris y color a tamaño chico. Comprobar que manos, caras y paquete se lean sin retocar la actuación.»
S9 · «Probar las nueve combinaciones en ambos perfiles». «Aplicar una misma secuencia de acciones a tres personajes × tres estilos × dos perfiles. Ajustar el alcance a cada anatomía, no copiar coordenadas de muñeca. Mantener los eventos y señalar poses imposibles.»
S10 · «V2: revisar giros, apoyos y profundidad». «Inspeccionar ambos sentidos cuadro a cuadro, descontando la cámara. Seguir el pie físico, la cadera, los brazos y los rasgos asimétricos. Revisar la espalda por separado.» «Corregir primero los giros de espalda». «Preparar las vistas intermedias, medir de nuevo los saltos y comparar los clips antes de cerrar.»
S11 · «V3: comprobar el agarre, la liberación y el saludo». «Comparar con Vela en A3. Medir cada contacto por separado sin relajar la tolerancia. Revisar ambos brazos y la continuidad de la manga; dejar libre la muñeca después de soltar.»
S12 · «V4: animar la entrega de Pip a Oro en el plano 04». «Comparar paquete liviano y pesado en el mismo instante de entrega y repetir en sentido inverso de pantalla. Confirmar que siempre haya sostén, que no salte la caja y que los dedos rodeen el lado correcto.»
S13 · «Probar una escena con estilos mezclados». «Cambiar el estilo de un actor y después el del escenario por separado. Deshacer, rehacer, guardar copia, reabrir y exportar sin audio. Comprobar que no cambien el otro actor, sus ajustes ni los contactos.»
S14 · «Comparar resultados y decidir el cierre de A4». «Entregar láminas antes/después, clips silenciosos a velocidad normal, copias editables y resultados V1–V4 por combinación. Señalar lo no evaluado. Esperar tu decisión sin iniciar A5.»

## Tasks
T1 S1 · inline · done · freeze and audit, 0e7418d (+44)
T2 S2–S4 · art and review · done · revision 02, 6661200 (+19/−3)
T3 S5–S6 · art and review · done by owner disposition · V1 below target, identity unassessed; 80 library files checked, def3e41
T4 S7–S8 · art · done · props and sets, 741720a
T5 S9–S12 · integration · done · motion studies, f32dc6b; rear revision a7afdd2
T6 S13–S14 · editor and review · done by owner disposition · S13 partial; S14 accepted with limits, see closing commit

## Log
L1 · «haz me el plan para la sigueinte fase»
L2 · trazempo-a4 v2: {"op":"run","mode":"all","item":"controls"}. Review at S4 before animation.
L3 · S1: 177 frozen files, 15 projects, six matching audits. Handoff [82,108), worktop at 157, release at 162. S2–S3: 6 original static SVGs (401 paths), 12 foot contacts, 6 visible grips, 4 v0.13 comparison modes. Visual checks instead of behavioral RED. Studies-01.sha256: dcd5fa61e73c7f9e428aa240091bd8fcfbe736344fee322e13d8546e43020a8e. Pending S4 review of plates/Lineup.png and plates/Grip.png.
L4 · «Diferenciar más a Oro minimalista». «Revisar solo su silueta, mantener los apoyos y el agarre, y volver a comparar.»
L5 · revision-02/plates/Oro.png: only vest paths changed. Oro anime vs minimal silhouette XOR / union 0.06085 → 0.09981. Same feet and grip measurements. 45 files verified. S4 pending.
L6 · «Aprobar la nueva y pasar a V1». Use revision-02/studies/ for all six approved drawings. No observer responses.
L7 · «Hacer el piloto con 12 personas». V1/pilot-12: 6 art and 6 non-art sessions, 5 images each, prefilled anonymous assignment, separate key. Criteria proposed, zero observations.
L8 · «Usar los criterios propuestos». Before collection: ≥5/6 on action and each identity, at most one fewer than control on each; ≥4/6 style. Review any A4 cell with two misses on one measure. Await anonymous V1/pilot-12/respuestas.csv. No recruitment or sharing performed.
L9 · «ya estan las repeustas». V1/results/Informe.md: 12 assignments matched in pilot-12/respuestas.csv; action 6/6 for both treatments. Await actual presentation order, style column mapping and portrait selections. Missing data are not misses.
L10 · «Las respuestas sobre el estilo» in left_reference; «No hice esa pregunta» for portraits; «Una por vez, del 01 al 05». Identity not assessed. A4 style 3/6 (anime 2, cartoon 1, minimal 0), below 4/6. Both minimal observers mentioned SVG, a format rather than a unique family. Review minimal line art before expansion.
L11 · «Seguir con los dibujos aprobados». After line review keep revision-02 for S6, no redraw of approved studies. V1 style below threshold, identity not assessed.
L12 · S7–S8: 6 prop and 9 set copies, 67 files verified, 17 plates reviewed. Native audits matched frozen controls; shot04 animated hands not yet replaced.
L13 · S9–S12: 18 profile studies, 36 turn studies, 18 final door studies, 12 handoffs. V2 rear cuts remain (99.27 px wrist jump). V3 max 0.035167 px, V4 max 0.169101 px; no unsupported samples. See docs/studio/a4-cast.md.
L14 · S13 partial: native Pip undo/redo; workshop reversible snapshots only. 288 frames matched, 1,396 contact samples, max 0.169025 px. S14 review/Revision.sha256: 353 entries checked. Await owner decision.
L15 · «Corregir primero los giros de espalda». «Preparar las vistas intermedias, medir de nuevo los saltos y comparar los clips antes de cerrar.»
L16 · S10 turn-02/ verified: 8 tests, 18 drawings, common visible maximum 83.295 → 25.020 px, median 3 → 7.071 px. Preserved control and frame 08 transfer.
L17 · «Ya lo revise y se ve bien». «Cerrar A4 con los límites documentados». Rear revision 02 accepted. 448 entries verified; S5 and S13 remain partial. A5 not started.
