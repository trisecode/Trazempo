# Trazempo v0.3 · One engine, three styles
Base e5ac1c3 · feat/trazempo-pose · ordered units · offline Cargo, Python, viewer and FFmpeg.

## Specs
S1. “Proteger los proyectos de Scout” — “Registrar poses, cuadros y correcciones de Hello Scout y del salto a 4 y 8 s. Usarlos como referencia para comprobar que v0.1 y v0.2 siguen funcionando sin migración.”
S2. “Definir una escena con objetos y capas” — “Agregar un formato versionado con lienzo, duración, FPS, identificadores estables, jerarquía y orden de dibujo. Rechazar ciclos, IDs duplicados y referencias inexistentes sin modificar archivos.”
S3. “Animar grupos y articulaciones libres” — “Reutilizar las curvas actuales para mover, rotar, escalar y cambiar la opacidad de cualquier nodo. Verificar dos personajes independientes y una cadena de articulaciones de longitud variable.”
S4. “Dibujar el primer personaje desde datos” — “Incorporar líneas, elipses, rectángulos y rutas vectoriales con relleno y contorno. Renderizar un stickman que camina y saluda sin llamar al dibujo de Scout.”
S5. “Crear y reutilizar personajes desde Python” — “Permitir definir grupos, formas, pivotes y pistas en segundos. Instanciar el mismo personaje dos veces con colores y movimientos distintos. Mantener la API anterior.”
S6. “Incorporar texto y gráficos animados” — “Usar una fuente local con licencia compatible y métricas reproducibles. Probar acentos, alineación y un título animado junto a un gráfico de barras, sin esqueleto.”
S7. “Conservar las correcciones manuales por objeto” — “Guardar ajustes separados por ID y propiedad. Reordenar capas, regenerar el guion y duplicar la duración. Verificar que cada ajuste siga en su objeto y advertir si el objeto desaparece.”
S8. “Conectar el visor y la exportación general” — “Abrir las escenas nuevas en el visor y exportarlas sin interfaz. Comparar cuadros equivalentes, revisar controles y encuadre, medir tiempos y memoria frente a la referencia.”
S9. “Producir tres cortos con una sola compilación” — “Fijar los binarios y generar desde Python un stickman, un personaje cartoon vectorial y gráficos con texto. Cada corto: 4 s, 24 fps, 96 PNG y MP4 Full HD. Comprobar los 288 cuadros, revisar visualmente y confirmar que no cambió el motor.”

## Tasks
T1 · S1 · done · worker · eb1e604 (40 tests; 528 frames matched; review-f120ece5ffac438e approved)
T2 · S2 · done · worker · 314d15f (47 tests; review-08f068cee67c964f approved)
T3 · S3 · done · worker · a7bb0cf (54 tests; review-5f9fb3ffa56fd2b7 approved)
T4 · S4 · done · worker · 5364394 (54 core, 27 viewer; 4 raster poses inspected)
T5 · S5 · done · worker · a1cecaf (15 Python, 54 Rust; review-7406e8e89373a505 approved)
T6 · S6 · done · worker · 0fee965 (6 tests including chart preview; 4 samples inspected)
T7 · S7 · done · worker · 4b97ae2 + 963f22a (56 Rust, 20 Python; review-ee1afec4a5a37395 approved after filtering unrelated warnings)
T8 · S8 · running · worker · pending
T9 · S9 · pending · worker · pending

## Log
L1. hazme el plan para lo sigueinte
L2. [{"op":"run","mode":"all","item":"baseline"}] · trazempo-v03 v2
