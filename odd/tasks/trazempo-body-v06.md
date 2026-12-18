# Trazempo v0.6 · Full-body action
Base f33673732459fc69ac8e956ac558ab47fa5c92ea · trazempo-v06 v2 Run all. Preserve earlier cuts.

## Specs
S1. «Conservar la v0.5. Aislar los 2 s del primer ataque (48 cuadros). Dibujar las poses clave de preparación, ataque, esquiva, impacto en el suelo y recuperación sobre blanco. Comparar a velocidad normal y en pausa.»
S2. «Crear controles reutilizables en Python y evaluarlos en Rust. Probar un giro de cuerpo entero: la cadera inicia el movimiento, el torso lo transmite y el brazo lo termina. Mantener los proyectos anteriores sin migración.»
S3. «Reutilizar el cálculo de dos segmentos para rodilla y tobillo. Probar cambios de peso y pasos. Meta: deriva del punto de apoyo ≤1 px en 1080p mientras esté plantado. Indicar cuándo un objetivo queda fuera de alcance.»
S4. «Vincular el agarre al arma durante el giro sin estirar los brazos. Medir la distancia mano–empuñadura en cada cuadro de contacto (meta ≤1 px). Verificar que la esquiva despeje el golpe y que el martillo llegue al suelo.»
S5. «Probar vistas de perfil y tres cuartos, escorzo y cambios de superposición en el ataque. Ajustar duración de anticipación, aceleración, impacto y rebote. Comparar el gesto con y sin deformación breve de velocidad.»
S6. «Editar cadera, pie y mano con los apoyos activos. Comparar original y edición, deshacer, guardar copia y regenerar desde Python. Comprobar que las correcciones se conservan y coinciden con el render.»
S7. «Extender el gesto probado a la pelea completa: ataque, esquiva, contraataque y recuperación. Revisar primero sobre blanco y después restaurar salinas, reflejos y efectos existentes. Conservar la versión anterior para comparar.»
S8. «Exportar el duelo de 192 cuadros en 1080p24 y comparar con v0.5 a velocidad normal y en detalle. Repetir pruebas de reproducción en frío y en caliente en los tres cortos, registrar saltos e intervalos, medir tamaño y código, y verificar las referencias anteriores. Dejar la aprobación artística en tus manos.»

## Tasks
T1 · S1 · worker + parent · done · 0d52083 · target/v06/study/ 48 frames, 14 poses, 68–80 px gap
T2 · S2 · engine/SDK · done · 5553afb · 24 native samples and 384 raster positions
T3 · S3 · engine/SDK · done · b8be4c1 (review-35c63b4c5f3deacf) and b7685ce · 0 px planted drift, 2976 prior frames matched
T4 · S4 · choreography · done · db49353 · 753 samples; 70.83 px clearance, second grip authored, not live
T5 · S5 · art · done · d11b8ca · target/v06/art; clean default; smear only f28–29
T6 · S6 · editor · done · fe35d9c review-6df346aa3b7aeebe · target/v06/edit-proof 96 pixel checks, 48 PNG and MP4 parity
T7 · S7 · example · done · 6bf67c2, eb2793e (review-226efc0a1936b6a2), f000136 · 192 frames and 9 tests
T8 · S8 · parent verification · technical checks done · docs/showcase-v06.md · 1,440/1,440 native updates, 2,976 previous frames, human evaluation pending

## Log
L1. hazme el plan par ala sigueinte fase
L2. Run all: «1 · Probar la coreografía en siluetas» (trazempo-v06 v2).
