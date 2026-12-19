# Trazempo v0.8 · Cámara y composición cinematográfica
Base 7063589749208d14836d59302cc714dfba6ca23b · trazempo-v08 v2 · Run all

## Specs
S1. “Guardar las huellas de los 618 cuadros de Pip, Vela y Oro. Elegir encuadres para carrera, frenada, golpe y recuperación.”
S2. “Posición, zoom, rotación y punto de enfoque desde Python, evaluados en Rust. Sin cámara o con cámara neutra, los 618 cuadros deben ser idénticos.”
S3. “Seguir al personaje con margen hacia adelante, límites del escenario y cortes exactos. Llegar al mismo cuadro desde cualquier dirección debe dar la misma imagen.”
S4. “Conseguir profundidad con desplazamientos relativos por capa. Mantener los pies sobre el suelo y los rótulos fijos en pantalla.”
S5. “Mostrar encuadre y guías, editar claves, deshacer, guardar y reabrir. Comprobar que se pueda seleccionar y mover la mano correcta con zoom y rotación.”
S6. “Polvo al frenar, líneas de velocidad y sacudida breve al golpear. Controlar duración e intensidad y poder desactivarlos sin alterar las poses.”
S7. “Probar primero con Pip: cámara fija, cámara animada y cámara con efectos. Exportar a velocidad normal y lenta para revisar claridad y peso antes de extender el tratamiento.”
S8. “Reutilizar los mismos eventos de cámara adaptando el encuadre a cada cuerpo. Revisar las manos, los apoyos y el espacio delante del golpe sin reescribir los movimientos.”
S9. “Entregar proyectos editables y videos 1080p24. Verificar 206 cuadros por toma, coincidencia del visor con la exportación y seis reproducciones visibles. Comparar tiempos con v0.7.”

## Tasks
T1 S1 · baseline and shot plan · done · 1cc878f · 618 hashes target/v08/frames.tsv
T2 S2 · camera · done · fd551f9 · 1236/1236 native comparisons
T3 S3 · follow and cuts · done · 7bb5da6 · 206/206 reverse checks; cut f179
T4 S4 · layers · done · 41429b3 · 538 contacts, 206 fixed label crops
T5 S5 · editor · done · 3a000de review-78ef44c845a9fba9 · 104 tests, mounted guides, 8 exact frames and help
T6 S6 · effects · done · 771c300 · 90 tests; 56 active frames, 150 unchanged
T7 S7 · Pip study · done · edb8c8c review-7454a13f8661d0ae · target/v08/pip 206 + 618 frames
T8 S8 · shared direction · done · 9a4648b · 1614 painted contacts; 73.3 px margin
T9 S9 · delivery and performance · done · docs(camera): record v0.8 delivery and visible playback · 9 projects, 15 movies, 1236/1236 updates

## Log
L1. “hazme el plan para la sigueinte fase”
L2. trazempo-v08 v2 · “Run all” · [{"op":"run","mode":"all","item":"base"}]

L3. “continua”
L4. Final evidence: docs/camera-v08.md, exports/trazempo-v08/metrics.json, target/v08/playprobe/parity.tsv and run-visible/.
