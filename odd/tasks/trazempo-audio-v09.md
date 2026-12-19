# Trazempo v0.9 · Audio y sincronización
Base c31ec7ff5161013d5bfc01f53f31d858e91ad592 · trazempo-v09 v2 · Run all

## Specs
S1. “Conservar las tres tomas de v0.8.1. Marcar apoyos, frenada (f108) y golpe (f185). Preparar una prueba con destellos y clics al inicio, en el medio y al final.”
S2. “Importar WAV y MP3, preparar audio a 48 kHz y conservar los originales. Detectar archivos faltantes o dañados, permitir volver a vincularlos y abrir proyectos sin audio.”
S3. “Separar ambiente, música, efectos y voz. Ubicar clips por tiempo o cuadro, recortar sin modificar el original y guardar las referencias al copiar o regenerar el proyecto.”
S4. “Vincular pasos a contactos reales, roce a la frenada y golpe al contacto, no al corte de cámara. Cambiar la duración de la carrera y verificar que se actualicen los sonidos vinculados sin mover los clips independientes.”
S5. “Ajustar volumen, silencios, solo y fundidos. Escuchar una narración sobre música y ambiente. Usar la misma mezcla para previsualizar y exportar; detectar picos y evitar distorsión.”
S6. “Probar inicio, pausa, salto, reinicio y reproducción repetida. Medir desfase y deriva en una prueba de tres minutos. Evitar sonidos duplicados o pendientes después de saltar.”
S7. “Mostrar formas de onda y marcadores. Mover, recortar y ajustar clips a cuadros o eventos. Verificar deshacer, rehacer, guardar una copia y reabrir sin modificar las fuentes.”
S8. “Generar MP4 con audio AAC y mezcla WAV. Verificar el archivo decodificado, el inicio y final de las pistas, y la opción sin audio. Conservar los 206 cuadros por toma y comprobar que un error no deje una entrega incompleta.”
S9. “Diferenciar zapatillas, botas de cuero y botas reforzadas. Entregar tres proyectos editables y dos videos por personaje: efectos y ambiente solos, y mezcla completa con música y narración. Revisar sincronía, claridad y rendimiento a 1080p24.”
Acceptance: “Desfase audiovisual máximo objetivo de un fotograma (41,67 ms a 24 FPS)”. “Funcionamiento sin conexión.” “Conservación de todos los proyectos anteriores.”

## Tasks
T1 S1 · reference and sync fixture · running · commit pending
T2 S2 · asset import and relinking · pending · commit pending
T3 S3 · Python tracks and project copies · pending · commit pending
T4 S4 · event bindings · pending · commit pending
T5 S5 · shared mixer · pending · commit pending
T6 S6 · playback and three-minute measurement · pending · commit pending
T7 S7 · timeline editing · pending · commit pending
T8 S8 · MP4 and WAV export · pending · commit pending
T9 S9 · cast soundtrack and verification · pending · commit pending

## Log
L1. “si me gusta agregar esas fases, hazme la planiacion para la sigueinte fase”
L2. trazempo-v09 v2 · [{"op":"run","mode":"all","item":"baseline"}]
L3. Architecture: keep graph.json untouched. Optional audio.json v1 uses stable track/asset/clip IDs and integer 48 kHz stereo sample-frame offsets, half-open ranges and one shared Rust mixer. At 24 fps each exposure covers 2,000 sample frames. Store portable prepared PCM16 WAV copies inside the project, preserve external originals. Use installed offline FFmpeg for WAV/MP3 preparation; no decoder needed for prepared playback. Keep missing sources diagnosable and relinkable; never silently export an incomplete mix. Measure the audio clock separately from visible presentation.
