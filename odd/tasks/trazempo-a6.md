# Trazempo A6 · Cinematography
feat/trazempo-pose · exports/trazempo-a6.pP67tDe3/ · A4 exports/trazempo-a4.TNFSr4w9/ and A5 exports/trazempo-a5.f7ZxURde/ read-only.
Local copies only. No live audio, distribution, recruitment or full film without separate authorization.

## Specs
S1 · «Verificar las fuentes y fijar la versión de referencia». «Trabajar sobre copias. Distinguir qué dibujos y actuaciones de A4 y A5 ya están integrados en el corto y cuáles son estudios separados. Conservar la sorpresa 02 de Pip como referencia artística.»
S2 · «Dibujar el mapa de los seis planos». «Llegada 0–8 s, entrada 8–18, pasillo 18–28, entrega 28–40, sorpresa 40–50 y vuelo 50–60. Marcar punto de atención, miradas, dirección de movimiento, cortes y siete subtítulos.»
S3 · «Definir cómo se juzgará cada cambio». «Fijar qué tiene que entenderse en cada plano y qué sería un fallo. Comparar una variable por vez. Conservar una copia intacta y otra con un error deliberado para verificar que los controles lo detecten.»
S4 · «Probar el paso de la entrega a la sorpresa». «Empezar por el corte de los 40 s en cartoon. Comparar el original y la revisión 02 con la misma puesta en escena; después mantener la actuación y variar por separado encuadre, contraste y luz. ¿La vista va al pato o a la lámpara?»
S5 · «Elegir con vos la composición en imágenes fijas». «Mostrar ambos lados del corte en miniaturas grises y luego en color. Revisar la mirada de Pip, la posición del paquete y el espacio para subtítulos. Esperar tu aprobación antes de animar la propuesta.»
S6 · «Revisar los cinco cortes entre planos». «Comparar los últimos y primeros cuadros de cada plano. Seguir posiciones, escala, eje de cámara, miradas y recorrido del paquete. Mantener apoyos, agarres y tiempos de diálogo.»
S7 · «Comparar luz y color en los tres estilos». «Probar exterior cálido, taller más frío y canal luminoso en cartoon, anime y minimalista. Revisar 18 combinaciones en gris y color sin perder caras, manos ni siluetas.»
S8 · «Comprobar los siete subtítulos». «Verificar texto completo, contraste y márgenes durante entrada, permanencia y salida. Detectar si tapan caras, manos o el pato. Conservar los tiempos originales.»
S9 · «Probar cámara y pausa cómica en fragmentos». «Comparar cámara fija y movimiento motivado por la acción. Probar la pausa antes de la reacción sin mover los eventos obligatorios. Ver primero a 24 fps sin audio; usar cámara lenta solo para diagnosticar.»
S10 · «Revisar con vos los clips antes y después». «Mostrar el corte entrega–sorpresa y los demás fragmentos propuestos. Elegir qué conservar o corregir antes de preparar la prueba con espectadores.»
S11 · «C1: comprobar dónde mira el público y qué entiende». «Acordar antes participantes, grupos, mínimos y pérdida admisible frente al control. Mostrar clips individuales sin pistas ni sonido. Preguntar qué vieron primero, qué sintió Pip y cómo interpretaron la pausa. Sin respuestas, registrar no evaluado.»
S12 · «E3: verificar la exportación de fragmentos». «Comparar vista previa, cuadros sin pérdida y video decodificado para cada tratamiento. Revisar cortes, primer y último cuadro y sincronización de audio sin reproducirlo. Probar cancelación, fallo y destino existente en copias aisladas.»
S13 · «Decidir si renderizamos el minuto completo». «Pedir autorización específica antes de generar el corto completo. Si se aprueba, verificar los 1.440 cuadros a 24 fps por versión autorizada. Si no, dejar la validación integral pendiente. Sin publicar ni reproducir audio.»
S14 · «Entregar comparativas y decidir el cierre de A6». «Reunir láminas, clips, copias editables y resultados C1 y E3 por estilo. Separar aprobación artística, percepción del público y fidelidad técnica. Esperar tu decisión sin iniciar A7.»

## Tasks
T1 S1–S3 · controls and map · done · 1e68d62
T2 S4–S5 · stills and owner review · S4 verified (5 tests, 6 graphs), S5 approved · fe91eb3
T3 S6–S8 · continuity, light and captions · audited, S8 hand overlap flagged · b5ccb17
T4 S9–S10 · clips and owner review · selected with limits · 439544b
T5 S11–S12 · audience and export checks · C1 passed: duck 6/6 both, surprise 4/6 control vs 6/6 candidate · commit pending
T6 S13–S14 · separate film decision and closure · pending · commit pending

## Log
L1 · «hazme el plan para las sigueinte fase»
L2 · trazempo-a6 v2: {"op":"run","mode":"all","item":"controls"}
L3 · S1 verified 448 A4 and 298 A5 entries, 46 picture copies, 20 native graphs and 50 control hashes. v0.13 sequences are authoritative. A5 surprise-02 is separate; its before is not film shot05.
L4 · «05 · Luz (recomendada)». Cartoon stills only. Check light continuity at f959/960.
L5 · S6: 15 cut pairs inspected. Cartoon 05 Luz adds −31.78 Y′ at right lamp core and −15.00 by Pip vs original cut. S7 compare matched lighting; reserve motion judgement for S9.
L6 · S7 verified locally after worker timeouts: 185 hashes, 5 tests, 14 plates. Matched lamp core delta −0.001 Y′; halo +0.011. Candidate only.
L7 · S8: 21 windows, 63 samples. f1020 lower hand edge occluded in cartoon. Earlier impression superseded. «continua»
L8 · S9 verified 5 silent clips × 118 frames. Camera hold f980–988, gesture f989, peak f994. 05 Margen recovers an 8 px strip, not 8 px of clearance. S10 pending owner review.
L9 · «Igualar las lámparas» / «Cámara fija» / «Usar el recorte y verificarlo con la cámara elegida». 05-margen checked over 57 caption frames: residual hand overlap and accent above plate.
L10 · «Preparar el piloto de 12 personas». Cartoon 01-escalon vs 05-margen stripped of captions, same acting and fixed camera, 6 per arm, 3 artists and 3 inexperienced each. One anonymous silent excerpt per viewer. Free responses. Candidate ≥4/6 duck first and ≥4/6 surprise, each no worse than control minus one. Pause descriptive only. Owner administers locally.
L11 · Owner attested 12 distinct individual sessions. resultados.csv frozen before key; evaluar.py joined by codigo. C1 pass per L10. E3 active.
L12 · E3: 590/590 identical frames, 3 isolated failure checks. S13 awaits owner film decision.
L13 · «Solo cartoon con los cambios aprobados». Commands approved; 1440/1440 verified. S14 index pending.
L14 · «Cerrar A6 con los límites documentados». 343 entries verified. A7 not started.
