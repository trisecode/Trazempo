# Trazempo v0.2 · Keyframes and bones
Base 051b964 · feat/trazempo-pose · dependent slices · offline Cargo, Python, viewer and FFmpeg.

## Specs
S1. “Fijar cómo debe moverse Scout” — “Registrar poses actuales y resultados esperados de una escena de 4 s. Probar 0° → 360°, claves exactas, tiempos fuera de rango y correcciones al cambiar la duración.”
S2. “Generalizar las pistas en Rust” — “Evaluar números y vectores en cualquier instante, sin reproducir desde el inicio. Interpolación lineal y Hold por tramo. Conservar el resultado del brazo actual.”
S3. “Incorporar curvas de velocidad” — “Ease In, Ease Out, Ease In-Out y Bézier cúbica por tramo. Verificar puntos intermedios y extremos, rechazar curvas de tiempo ambiguas.”
S4. “Combinar el movimiento del personaje y los huesos” — “Posición X/Y, rotación, escala y opacidad del personaje. Aplicar correcciones locales antes de componer huesos y transformar el conjunto. Verificar que la mano siga al cuerpo.”
S5. “Guardar pistas y correcciones sin romper proyectos anteriores” — “Leer escenas v0.1 sin reescribirlas. Separar animación y ajustes por destino y propiedad. Comprobar guardado, reapertura, regeneración y cambio de 4 a 8 s.”
S6. “Crear la escena desde Python” — “Nuevas claves en segundos con curva por tramo. Mantener set_rotation con tiempos normalizados. Generar el ejemplo reproducible de Scout.”
S7. “Usar la misma pose en el visor y la exportación” — “Integrar el evaluador en ambos recorridos. Comprobar encuadre, opacidad del grupo, pausa, salto de cuadro y guardado de correcciones.”
S8. “Exportar y verificar el corto de prueba” — “4 s, 24 fps, 96 PNG y MP4 Full HD. Comparar poses del visor y la exportación, inspeccionar el giro y el saludo, y repetir a 8 s para comprobar la corrección.”

## Tasks
T1 · S1 · done · inline · 358968d (2 characterization tests passed)
T2 · S2 · done · inline · c37ebe2 (8 passed)
T3 · S3 · done · inline · d61c815 (10 passed)
T4 · S4 · done · inline · fd293c9 (11 passed)
T5 · S5 · done · integration · 0a4a4be + d3e6074 (38 passed; bounds verified; review-8cc968be5caa1284 approved)
T6 · S6 · done · integration · 530f78a (8 passed; review-74f32f19456b199b approved)
T7 · S7 · done · integration · a847d29 + b6228aa (viewer suite and framing passed; review-8844e64f041078c9 approved; no foreground focus for live key input)
T8 · S8 · done · integration · 5a16cdc (exports/scout-jump/scout-{4,8}s.mp4; 96+192 PNGs and exact timestamps; 96 matching poses; wrist +12° and x +8 at both durations; contact sheets inspected)

## Log
L1. me paparece bien haz el plan apra aplicalo
L2. [{"op":"run","mode":"all","item":"baseline"}] · trazempo-v02 v2. Fade, curved jump, full spin and scale, land and wave.
