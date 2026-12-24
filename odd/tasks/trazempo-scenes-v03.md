# Trazempo v0.3 · One engine, three styles
Base d5d930c · feat/trazempo-pose · ordered units · offline Cargo, Python, viewer and FFmpeg.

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
T1 · S1 · done · worker · c951834 (40 tests; 528 frames matched; review-f120ece5ffac438e approved)
T2 · S2 · done · worker · 967156b (47 tests; review-08f068cee67c964f approved)
T3 · S3 · done · worker · f9a27d1 (54 tests; review-5f9fb3ffa56fd2b7 approved)
T4 · S4 · done · worker · b69bb82 (54 core, 27 viewer; 4 raster poses inspected)
T5 · S5 · done · worker · a48aa86 (15 Python, 54 Rust; review-7406e8e89373a505 approved)
T6 · S6 · done · worker · 09a4a14 (6 tests including chart preview; 4 samples inspected)
T7 · S7 · done · worker · 75f51bd + a6d6bc5 (56 Rust, 20 Python; review-ee1afec4a5a37395 approved after filtering unrelated warnings)
T8 · S8 · done · worker · 3be1b6b (40 viewer tests incl opt-in; chart 0/21/40/95 byte-identical; framing inspected, keyboard tested programmatically only: macOS refused foreground. Debug digest pipeline real s/peak RSS bytes: chart 0.43/25427968, duo 0.04/9437184; 528 matched Scout frames in baseline order 1.25/25739264, 0.39/33980416, 0.77/34111488 vs 1.68/25706496, 0.45/33832960, 0.86/34029568.)
T9 · S9 · done · worker · 9a6b4e8, 8e7404f, 09a4a14 (stickman, cartoon, chart). Local exports/trazempo-v03/<name>/<name>.mp4: 4 s, H.264 yuv420p 1920×1080, 96 timestamps exactly i/24 each. All 288 decoded PNGs matched fresh opaque RGBA renders. Minimum per-frame SSIM vs yuv420p reference: 0.999785, 0.999517, 0.999731. Inspected 12 samples per clip and cartoon at 2.5 s. No rebuild; engine.sha256 checked before/after each: graph-frames b989bb74bd135f5f98194a650a3ab20b8910301947c0dc415177829d8ea76f28, graph-viewer de4b929220eac2e3d1443724969729a96bfdc93094edd8093c49095743d475e8, validate_graph 7201f675480ef9f7921a07aebdada288560c58c04c17ad73e9f21e2dcf60b460.

## Log
L1. hazme el plan para lo sigueinte
L2. [{"op":"run","mode":"all","item":"baseline"}] · trazempo-v03 v2
