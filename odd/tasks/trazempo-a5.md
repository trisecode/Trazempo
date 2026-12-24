# Trazempo A5 · Movement and acting
feat/trazempo-pose · exports/trazempo-a5.f7ZxURde/ · A4 exports/trazempo-a4.TNFSr4w9/ read-only.
Preserve originals. Silent local excerpts only; no publication or recruitment.

## Specs
S1 · «Fijar controles y tiempos obligatorios». «Verificar A4, conservar turn-02, door y handoff. Trabajar sobre copias. Registrar la secuencia de 206 cuadros, el plano 05, contactos, apoyos y tiempos de diálogo.»
S2 · «Definir cómo se mueve cada personaje». «Probar una Vela decidida, un Pip impulsivo y un Oro de movimientos más pausados. Diferenciar cómo preparan, ejecutan y terminan una acción sin cambiar los eventos compartidos.»
S3 · «M1: animar una primera prueba de frenada». «Comparar a los tres personajes en cartoon y un mismo perfil. Mostrar antes y después a 24 fps, sin audio, con poses clave de carrera, frenada y recuperación.»
S4 · «Revisar con vos la actuación antes de extenderla». «¿Se distingue quién frena de golpe, quién absorbe el peso y quién recupera antes el equilibrio? Ajustar las poses y esperar tu decisión.»
S5 · «M1: completar la secuencia de 206 cuadros». «Caminar, correr, frenar, agacharse, subir, golpear y recuperarse. Dibujar poses intermedias, anticipación, reacción y asentamiento para cada personaje.»
S6 · «Probar los tres estilos y ambos perfiles». «Revisar 18 combinaciones. Graficar cadera, pies y muñecas sin cámara. Comparar zancada, compresión y recuperación; seguir el pie físico y señalar alcances imposibles.»
S7 · «Comprobar peso, apoyos y agarres». «Contrastar carga liviana y pesada a igual instante de entrega. Medir cada contacto a 96 Hz con el límite de 1 px. Revisar dedos, mangas y muñecas libres al soltar.»
S8 · «M2: aislar la mirada y la sorpresa en el plano 05». «Comparar la toma original con otra donde solo cambia cuándo se adelanta la mirada. Ocultar texto y sonido; mantener gesto, cámara y diálogo en sus tiempos originales.» «Corregir la sorpresa y revisar el video». «Preparar una comparación antes/después de Pip sin cambiar los tiempos. No repetir el piloto ni cerrar A5 todavía.»
S9 · «Acordar y realizar la prueba ciega de peso e intención». «Antes de recoger respuestas, acordar con vos participantes, grupos y criterios. Presentar variantes sin etiquetas, alternar el orden e incluir controles. Registrar peso, emoción, objetivo de la mirada y cuándo se percibe la reacción. Sin respuestas: no evaluado.»
S10 · «M2: comprobar bocas y sincronización del diálogo». «Restituir la pista de diálogo en la copia sin reproducir audio. Comparar formas y cierres de boca con las marcas de voz; señalar sílabas perdidas y separar sincronización de reconocimiento fonético.»
S11 · «M3: trabajar movimiento secundario por capas». «Activar de a una trenza, manga, accesorio, polvo o impacto. Revisar reposo, arranque, pico y asentamiento. Corregir distracciones, cruces y contactos tapados.»
S12 · «Revisar la actuación completa a velocidad normal». «Comparar la misma toma antes y después con todas las capas. Verificar que se lean la acción, el peso y la emoción sin texto ni audio, y que no se desplacen los eventos fijos.»
S13 · «E2: editar, deshacer, guardar, reabrir y exportar». «Combinar muñeca corregida, cambio de orientación, diálogo y manga enlazada. Exportar sin audio con Original activo. Verificar la edición guardada, el otro actor, contactos por ID y fuentes intactas. Probar que eliminar un punto editado produzca un conflicto sin perder correcciones.»
S14 · «Comparar resultados y decidir el cierre de A5». «Entregar clips silenciosos, láminas, gráficas, copias editables y resultados M1, M2, M3 y E2. Separar fallos técnicos de decisiones artísticas y pruebas no evaluadas. Esperar tu aprobación sin iniciar A6.»

## Tasks
T1 S1 · worker · done · controls, e28abf1
T2 S2–S4 · acting pilot and owner review · done · 0bc91b3
T3 S5–S7 · movement studies · done · 1a093ee
T4 S8–S10 · gaze, blind trial and dialogue · S8 expressive revision approved d01f7f1, original surprise failed · 87c2099
T5 S11–S12 · secondary and combined motion · done · 30c9212
T6 S13–S14 · editor and owner review · accepted with limits · closing commit

## Log
L1 · «haz me el plan para la sigueinte fase»
L2 · trazempo-a5 v2: {"op":"run","mode":"all","item":"controls"}
L3 · S1 verified A4 448/448, A5 controls 196/196; 58 native graphs. SHA256SUMS 5b465a183317d6f692faa44e74b73afcd0b9d73dca0b29b897ca4916df28d6a8.
L4 · S2–3 acting/Beats.csv and pilot/M1-Brake-Before-After-24fps.mp4, right cartoon f090–127 twice. Four tests passed, 60 contact windows, max 0.053283 px. Await S4.
L5 · «Aprobar y continuar». «Extender la actuación a los 206 cuadros, los tres estilos y ambos perfiles.»
L6 · S5–7: 36 score graphs, 6 silent clips, 6 tests passed. Maximum drift 0.143409 px; weight 12 takes, max 0.169101 px. See docs/studio/a5-acting.md for limits.
L7 · S8 gaze/ verified: seven tests, only iris pixels changed, arrival f50 → f34. S9 awaits protocol; no responses.
L8 · «Hacer el piloto con los criterios propuestos». 6 art + 6 non-art, one gaze and two matched weight clips per session. Weight ≥9/12; surprise and target each ≥4/6 per variant. Descriptive onset.
L9 · «esas son las repuestas». «Las 12 se completaron sin incidencias». All 12 assignments matched pilot-12/moderacion/asignaciones-respuestas-Res.csv; original preserved.
L10 · «Los anoté por separado para cada persona». Moderator confirms individual responses despite matching text. Weight 12/12, surprise 0/6 both, target 2/6 control and 4/6 early. Neither gaze variant passes both criteria.
L11 · S10: six sample-exact mixes, 73 envelope keys per graph, three tests passed. No playback; phoneme recognition not evaluated. M2 surprise failed.
L12 · S11–12: 8 isolated and 9 combined tests passed. Vela cartoon left 206 frames, five layers, max 0.143409 px. Three silent 24 fps comparisons. No new audience test.
L13 · E2: 206 Vela + 8 fixture frames matched reopened edits. Removed landmark preserved correction, not stale undo history. S14: 280 manifest entries verified. Await owner decision.
L14 · «Corregir la sorpresa y revisar el video». «Preparar una comparación antes/después de Pip sin cambiar los tiempos. No repetir el piloto ni cerrar A5 todavía.»
L15 · surprise-02/ reviewed f34 and f47. 5 tests passed. Only f29–46 differ; no new perception test. Await artistic review.
L16 · «esta muy bien». «Sí, cerrar A5 con los límites documentados». Pip revision 02 approved artistically. No repeat pilot or A6.
