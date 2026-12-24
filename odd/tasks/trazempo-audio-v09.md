# Trazempo v0.9 · Audio y sincronización
Base 15653b8c1cda88e73460301b47d287e9e9b039d2 · trazempo-v09 v2 · Run all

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
T1 S1 · reference and sync fixture · done · 9ac62db review-58eda056f67cddde · 618 exposures, 108 intervals and three exact file markers
T2 S2 · asset import and relinking · done · 7b1640c review-5ae3c9cc19fb4221 approved; 129 SDK, independent 54 successful operations and 96 safe rejections. Historical block · 2e217fe: 54/54 WAV relinked, 129 SDK, 72 independent probes per revision. review-b4122dc67b1ec8b5 escalated: complete MP3 with padding outside ID3 rejected · new S2 hardening unit requested after disposition, base f30dd66 · prior attempt rejected · 64ff3c5 ddb9c52 · review-a528d7807e505f29 rejected correction: padded MP3 truncation and fd-only compatibility; 111 SDK tests passed; independent RIFF underrun failure. Terminal disposition committed, rejection stands; no further correction.
T3 S3 · Python tracks and project copies · done · 6f99b04 · 5 focused, 116 SDK passed; native Save Copy in T7
T4 S4 · event bindings · done · 9cdae7c review-29149620a168bd74 · 120 SDK tests, nine independent retimes, 14 rejection cases preserved
T5 S5 · shared mixer · done · 21d4f83 review-b50697742effc418; eb57d4f Rust mixer; 8e3839e review-c9e8052018503bdb · 125 Rust, 126 SDK, afplay exit 0 target/v09/mix/play.oIpyd435/mezcla.wav peak 20400. Subjective clarity not established.
T6 S6 · playback and three-minute measurement · done · target/v09/av/runs/{short-03,full-03} foreground 4320/4320 max 1041 samples, marker change 350 samples, clock residual +0.078 ms; no physical output measurement. full-01 occluded, full-02 missed f1819; short-01/02 lacked focus · 80fff14 + 99ab5fd review-c1f49d5bb4464b66 approved, 2 baseline failures and 9 passing; editor 7ce58cf (119 tests, 23 differential CLI probes, 79,560 grid checks), f30dd66 review-658c08891ecbec64 approved, 122 tests, malformed sidecar window opened (alert not captured); target/v09/device.AhfYjKEc/clock.log audio only startup 487.779 ms, change −0.080 ms at 179.75 s (not T1 A/V)
T7 S7 · timeline editing · done · 93491ed review-e791b023e4cabc1e approved; 31 local tests and 107 media/manifest hashes unchanged. Historical block · 125e46c review-80e896a8bbd985ce engine approved; 12 engine and 13 editor tests passed; independent 27/27 loader differentials; fixed scratch isolation (4 RED → 13 GREEN). History 6c2a897 + 40b568a: 20 tests, review-4daf5ded2dd83f5e terminal REG-001 (healthy replacement before initialization mismatches workspace). Lanes e230f05: 24 tests passed, AppKit waves visible, click not delivered. review-193d669ed960adc6 approved 299e6b8 short trims and transient device recovery, 25 tests passed. REG-001 subsequently resolved in L5.
T8 S8 · MP4 and WAV export · done · WAV 59cd3f0 approved review-d443ce3d31e75489, 5 tests, 412000 stereo frames. Independent AAC control target/v09/aac.NkKXP6t0: 8640000 frames, peaks +22/+10/+10 samples. Native MP4 e118fc2 approved review-e1a8a8490d5adaa6. 15 tests, 5 independent probes, 206 frames, 412000 stereo samples, AAC crossings within one sample, 207 graph-only files identical. Checkbox not exercised.
T9 S9 · cast soundtrack and verification · technical checks done · 9588ded · exports/trazempo-v09: three editable projects and six MP4/WAV pairs. 1236 frames, 412000 samples per take. 2 authoring and 5 staging checks passed. Offscreen 224–233 fps; active voice vs bed +5.92/+9.59/+7.34 dB, subjective listening pending. 16 WAVs differ from earlier inventory, all 66 prepared copies match current sources.

## Log
L4. “resuelvela” — T2 after “que paso con la etapa 2”. New work on RIFF boundaries, padded MP3 and FFmpeg compatibility; previous terminal rejection stands.
L1. “si me gusta agregar esas fases, hazme la planiacion para la sigueinte fase”
L2. trazempo-v09 v2 · [{"op":"run","mode":"all","item":"baseline"}]
L3. Architecture: keep graph.json untouched. Optional audio.json v1 uses stable track/asset/clip IDs and integer 48 kHz stereo sample-frame offsets, half-open ranges and one shared Rust mixer. At 24 fps each exposure covers 2,000 sample frames. Store portable prepared PCM16 WAV copies inside the project, preserve external originals. Use installed offline FFmpeg for WAV/MP3 preparation; no decoder needed for prepared playback. Keep missing sources diagnosable and relinkable; never silently export an incomplete mix. Measure the audio clock separately from visible presentation.

L5. “la sincronizacion se hizo bien, ahora resuelve los dos que fallaron” — new T2 and T7 work: accept intact zero-padded MP3 without missing-packet bypass; align session, preview, copy and export when valid audio changes before initialization. T7 disposition committed with user authorization, not approval.

L6. L5 verified: 33/33 editor checks including independent replacement probes; overlapping PCM identical. Existing 8.58 s fixture vs 206 exposures differs by 160 samples (3.33 ms) on both revisions. No new GUI or hardware check. All nine stages technically complete.
