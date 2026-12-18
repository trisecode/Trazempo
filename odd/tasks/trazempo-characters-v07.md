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

## Tasks
T1 S1 · baseline · running · pending commit
T2 S2 · SDK instances · pending commit
T3 S3 · rig · pending commit
T4 S4 · poses · pending commit
T5 S5 · motions · pending commit
T6 S6 · retarget · pending commit
T7 S7 · expressions · pending commit
T8 S8 · editor · pending commit
T9 S9 · persistence · pending commit
T10 S10 · showcase and evaluation · pending commit

## Log
L1. “creame el plan par ala sigueite fase”
L2. trazempo-v07 v2 · Run all · “Caminar → correr → frenar → agacharse → levantarse → golpear → recuperar la postura.”
