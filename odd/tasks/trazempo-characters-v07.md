# Trazempo v0.7 · Reusable characters and motions
Base aafd43ced991c614004ba641a7ca95085c19e583 · feat/trazempo-pose · trazempo-v07 v2 Run all.

## Specs
S1. “Conservar v0.6.1 y medir el trabajo actual para reutilizar una acción. Definir la secuencia común, los contactos y los límites de comparación antes de cambiar el código.”
S2. “Separar la definición del personaje de cada aparición en escena. Probar dos copias: cambiar ropa, color o pose en una no altera la otra ni el original.”
S3. “Nombrar controles por función. Variar torso, brazos y piernas sin separar el dibujo de sus articulaciones. Conservar límites humanos y elasticidad opcional.”
S4. “Capturar reposo, guardia y agachado. Aplicar solo los brazos sin mover los pies. Al faltar un control, identificarlo y evitar cambios parciales involuntarios.”
S5. “Encadenar caminar, correr, frenar, agacharse, levantarse y golpear. Permitir ajustar duración y repetir ciclos sin saltos, preservando los instantes de apoyo y contacto.”
S6. “Probar una figura baja, una alta y una robusta. Adaptar zancada, alcance y equilibrio. Mantener contactos previstos dentro de 1 px o señalar cuándo hace falta cambiar la postura. Sin reescribir la acción por personaje.”
S7. “Controlar ojos, cejas, boca y mirada. Probar parpadeo, esfuerzo y sorpresa sobre la misma acción sin modificar el movimiento corporal.”
S8. “Seleccionar una instancia, modificar proporciones y apariencia, capturar y aplicar poses, previsualizar movimientos y deshacer. Distinguir cambios locales de cambios en la plantilla.”
S9. “Guardar, reabrir y regenerar con otra duración o proporción. Mantener ajustes por instancia, avisar sobre controles ausentes y verificar que los proyectos anteriores sigan funcionando.”
S10. “Exportar las tres versiones y una comparación sincronizada en 1080p24, normal y lenta. Medir contactos, continuidad, tamaño y reproducción. Revisar anatomía y personalidad con vos antes de dar por aprobada la fase.”

S11. “Brazo trasero al fondo y delantero al frente (recomendado)”

S12. “aplica la recomendacion” — “Conseguir que el brazo trasero se actualice automáticamente al editarlo.”

## Tasks
T1 S1 · baseline · done · a013e72
T2 S2 · SDK instances · done · 1bb93a3
T3 S3 · rig · done · 07c57bc 177807c review-6dc025e5a8ba7189
T4 S4 · poses · done · f52eac1
T5 S5 · motions · done · d49a09a e00d8b1 review-bcfc2fb0d63d4d95
T6 S6 · retarget · done · 047b7d6 6bd58f2 review-2bcc801bd2d782eb
T7 S7 · expressions · done · 9a5519f review-4caba5a47cd08466
T8 S8 S12 · editor · done · cb5d2e4 3724118 4395a0d 8cbdf3c · review-61e99b58d89e9b01-inspector-v07 approved; mounted 9ad2778 review-0bbb09ddf43d25b8; S12 23d61d5 review-a40f3a7a7758de57 and 1792165 review-0375b86860c2426e; 14/14 validator comparisons exact, 3/3 mounted paused edits with isolated rear motion, undo/redo and reopen
T9 S9 · persistence · done · 74e465c review-c67bd68bb200127d · 896 reference frames unchanged
T10 S10 S11 · showcase and evaluation · done · 6c58e8e bb85181 c8080f2 review-b2f77d2bb124cb37 · exports/trazempo-v07-live matches exports/trazempo-v07-depth across 618 exposures and five MP4s · previous evidence · exports/trazempo-v07 · target/v07/playprobe/run-visible 1236/1236 updates across six passes, 8593.948–8594.678 ms each; not compositor timing

## Log
L1. “creame el plan par ala sigueite fase”
L2. trazempo-v07 v2 · Run all · “Caminar → correr → frenar → agacharse → levantarse → golpear → recuperar la postura.”
L3. “ya revise la aniamcione se ven bien el problem que le veo que las manos deben tar hasta en fondo de la capa del cuerpo y no cuando se meuven se ve que estan atravezando los pies algo que no se ve bien revisa el orde de als capras del personajes”
L4. “Brazo trasero al fondo y delantero al frente (recomendado)”
L5. “aplica la recomendacion” — recover inspector, live rear-arm edits and final checks.

L7. Final linked projects: 618 identical native exposures, 1442 decoded frames, 1236/1236 visible editor updates (six passes). Evidence: docs/characters-v07.md and target/v07/live-playprobe/run-visible.
