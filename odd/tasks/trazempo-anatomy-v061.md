# Trazempo v0.6.1 · Anatomy and mobility
Base 497fbe0 · feat/trazempo-pose · Keep existing takes. Human gate after T7.

## Specs
S1. “Comparar v0.5 y v0.6 a velocidad normal, lenta y cuadro a cuadro. Marcar extremos de flexión, giros, arcos y separaciones. Distinguir fallos de pose, cálculo y dibujo.”
S2. “Probar codos y rodillas en los límites y fuera de ellos. Conservar el sentido de flexión y avisar si el objetivo exige una pose imposible. Perfil humano opcional; preservar el elástico y los proyectos anteriores.”
S3. “Probar el agarre con ambas manos en tres alturas. Controlar ángulo relativo de muñeca, talón, planta y despegue de punta. Verificar orientación además de posición.”
S4. “Animar por ángulos (FK) durante el balanceo y por objetivos (IK) durante el contacto. Igualar poses en los cambios y comparar arcos, velocidad y continuidad al reproducir o saltar de cuadro.”
S5. “Probar un alcance corto, uno que requiere inclinarse y uno que requiere dar un paso. Liberar el apoyo cuando corresponda en vez de forzar la articulación.”
S6. “Revisar pliegues, volumen y uniones en flexión extrema. Mostrar límites y objetivos inalcanzables en el editor. Comprobar deshacer, guardar, regenerar y reabrir.”
S7. “Caminar y correr, agacharse y levantarse, dar un puñetazo y golpear con el martillo. Presentar cuerpo completo y detalles a velocidad real y lenta. Pausar para tu evaluación antes de rehacer la pelea.”
S7b. “Corregir las dos posturas y volver a verlas (recomendado)” — “Enderezar la marcha y la carrera sin perder fluidez, y centrar el torso sobre los apoyos al agacharse y levantarse. Conservar los golpes y dejar los zapatos para después.”
S8. “Solo tras aprobar las pruebas. Exportar 192 cuadros a 1080p24; comparar con v0.5 y v0.6. Comprobar contactos, reproducción y 2.976 cuadros históricos, además de conservar la toma v0.6.”

## Tasks
T1 S1 · diagnostic analysis · done · 9c3b1ea
T2 S2 · joint controls · done · cca18d9 b105226 c35acd6 fcffd4d · reviews review-fd0fd42347747c60, review-5f66b5c3fb7eafd2
T3 S3 · contact studies · done · 238bd5f · 1,920 samples
T4 S4 · FK/IK · done · 29a99fe · 4,100 sample rows
T5 S5 · body compensation · done · 6b68502 · 3,200 native timestamps per mode
T6 S6 · artwork/editor · done · 72abe50 e84ca3e · review-4ff71be152ac408c
T7 S7 S7b · lower retakes delivered 13c7339 · exports/trazempo-v061/posturas · awaiting evaluation · original isolated studies done · 5e52dcc df93325 · exports/trazempo-v061/{normal,seguimiento}.mp4 · 448 frames each
T8 S8 · done · a8aafd9 9bb3718 · review-95f2ed2cadb8f136 · exports/trazempo-v061/duel · 1,440 scheduled updates and 2,976 historical frames checked

## Log
L1. “ok hazme el plan para incoporar esas modificaciones”
L2. “estan esos problemas, adems que las manos y los pies terminan en posicciones imposibles por ejemplo cuando se sotiene el martillo dobla demasiado el codo como si estiviera roto al giaul que la mano no tiene sentido las manos y los pies se abren demasiado en arco”
L3. trazempo-v061 v2 Run all, stop for evaluation at S7.
L4. “Caminar y corre:
ya se ve un movimeinto flujo solo hay detalles con los zapatos pero ese es otro tema en movimiento estan bien lo unico talvez es que tiene muy flexioanda las rodillas camina y correr como si se estubiera agachando al moverse
Agacharse y levantarse:
lo hace bien pero los pies estan un poco defasados del torzo no esta derecho como deberia
Puñetazo:
Este si tiene un buen movimeinto parece respectar el movimeinto
Martillazo:
Es aceptable solo que se ve como si el martillo pesara demasiado peso como si le costara levantalo, que creo que es lo correcto en el movimeitno esta bien”
L5. “Corregir las dos posturas y volver a verlas (recomendado)”
L6. “Ya se ven mejores y se arreglaron los problemas, seguimos con la sigueinte fase o modficamos algo mas” — “Rehacer el duelo y cerrar la v0.6.1 (recomendado)”
