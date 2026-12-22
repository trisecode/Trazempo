# Trazempo v0.14 · Verificación nativa de Play (T4 / S4)

**Veredicto S4: flujo verificado; candidato no conforme por una regresión de reproducción en debug.** En el montaje silencioso, `2afece2` acorta el arranque frente a `2f54637` en ambos perfiles. Release conserva la cadencia en el mismo tramo con movimiento. Debug pierde cambios visibles y se congela **1,45–3,13 s después del corte en las tres pasadas**: el contador también se queda quieto y luego salta. Ni el mejor arranque ni el mayor global final compensan esas pausas. Se verificaron Pause, paso en ambos sentidos, corte y reapertura de la copia con el agarre corregido. No se cambió producción.

## Medición comparable con T1

Se recompilaron los dos ejecutables AppKit (debug y release) de cada revisión con el lockfile y el caché local de Skia. Tres procesos nuevos por perfil y revisión: **seis pasadas del candidato y seis del pre-fix**, alternando el orden por pareja. Se reanalizaron también las seis capturas archivadas de [T1](v014-play-measure.md); no se usaron sus binarios para la nueva matriz. En todos los casos: Mac17,3 arm64, macOS 27.2.1, mismo monitor lógico/físico de 1920×1080 a 75 Hz, ventana 1180×782 en (−1550, 147), captura 1× y recorte de 812×456. El montaje A6 silencioso (1920×1080, 24 fps) se copió sin cambios; se verificó contra el original antes y después. Se tomaron referencias pausadas en 191, 192 y 190 antes de pulsar Play en 190.

El intervalo común de **10,60 s** empieza con la primera captura donde se ve «Pause». La latencia de arranque se mide aparte, desde la solicitud de pulsación AX de «Play» hasta el primer cambio visible que supera el umbral, no desde el botón «Pause» ni desde un clic físico. Un cambio cuenta cuando ≥371 píxeles cambian ≥4 niveles en al menos un canal RGB; la tasa posterior al corte excluye el cambio del corte. La meseta es tiempo entre muestras sin otro cambio de ese tamaño, no un tiempo continuo certificado de pantalla estática. La columna «Mayor meseta» incluye el arranque dentro del intervalo común. «Avance» es el último global muestreado menos 190; el contador puede saltar.

| Revisión / pasada | Play→lienzo (s) | Global (avance) | Cambios contador / lienzo | Lienzo/s tras corte | Mayor meseta (s) | Meseta tras corte (s) | Corte capturado |
|---|---:|---:|---:|---:|---:|---:|---|
| `2f54637` debug 1 | 2,541 | 392 (+202) | 100 / 99 | 10,99 | 1,620 | 0,616 | 191→193 |
| `2f54637` debug 2 | 2,530 | 407 (+217) | 107 / 106 | 11,80 | 1,645 | 0,074 | 191→193 |
| `2f54637` debug 3 | 2,536 | 413 (+223) | 110 / 109 | 11,77 | 1,372 | 0,071 | 191→194 |
| `2f54637` release 1 | 1,801 | 409 (+219) | 219 / 217 | 23,91 | 1,510 | 0,038 | 191→192 |
| `2f54637` release 2 | 1,792 | 409 (+219) | 219 / 217 | 23,93 | 1,475 | 0,038 | 191→192 |
| `2f54637` release 3 | 1,800 | 410 (+220) | 220 / 218 | 23,90 | 1,457 | 0,036 | 191→192 |
| `2afece2` debug 1 | 0,768 | 431 (+241) | 53 / 48 | 4,53 | 3,131 | 3,131 | 191→192 |
| `2afece2` debug 2 | 0,757 | 430 (+240) | 66 / 62 | 5,88 | 1,988 | 1,988 | 191→192 |
| `2afece2` debug 3 | 0,790 | 441 (+251) | 105 / 99 | 9,46 | 1,448 | 1,448 | 191→193 |
| `2afece2` release 1 | 0,244 | 444 (+254) | 254 / 242 | 22,90 | 0,413 | 0,413 | 191→192 |
| `2afece2` release 2 | 0,275 | 444 (+254) | 254 / 242 | 22,99 | 0,444 | 0,444 | 191→192 |
| `2afece2` release 3 | 0,270 | 444 (+254) | 254 / 242 | 22,96 | 0,414 | 0,414 | 191→192 |

- **Arranque.** En T1, la misma métrica desde la solicitud AX dio 2,531–2,556 s en debug y 1,695–1,791 s en release. En la matriz nueva, la ganancia de mediana del candidato frente al pre-fix fue 1,77 s en debug y 1,53 s en release. «Pause» visible→primer cambio bajó de 1,406–1,678 a 0,202–0,208 s en debug y de 1,492–1,545 a 0,069–0,101 s en release.
- **Regresión debug.** Los tres peores tramos del candidato, desde «Pause» visible, fueron 1,577–4,708 s (global 225; siguiente muestra 301), 2,843–4,831 s (255→304) y 3,747–5,195 s (277→313). Pre-fix debug 1 no fue perfecto: tuvo una meseta de 0,616 s al final de la ventana en 392; las otras dos fueron ≤0,075 s después del corte. T1 debug tuvo 11,71–11,97 cambios/s poscorte y mesetas poscorte de 0,070 s. Si se limita la comparación a `welcome` desde su primera exposición capturada hasta la última ≤390, los tres pre-fix dan 11,71–11,76/s y los tres candidatos 4,79, 5,80 y 9,69/s: no es un efecto de llegar a material distinto. No se midió la causa interna de esos bloqueos.
- **Release.** La tasa poscorte global baja respecto del pre-fix y de T1 (23,51–23,93/s); no se oculta en el promedio. El candidato llega antes al segundo corte y su peor meseta recorre global 421–431 **con el contador avanzando**. Al pisar 419→433 cuadro a cuadro con los dos binarios release, cada cuadro fue idéntico entre revisiones: de 421→422 a 430→431 hubo 0–139 píxeles sobre el delta RGB (por debajo de 371), y 368 815 en 431→432. En el tramo común hasta ≤390 las tasas fueron 23,88–23,93/s (pre-fix) y 23,84–23,91/s (candidato). La meseta más larga de release en la ventana común corresponde a una pose casi estática ya presente antes, no evidencia de un bloqueo nuevo.
- **Corte y Pause.** Se cruzó `arrival`→`welcome` en las doce pasadas nuevas. En las que capturaron 192, su lienzo coincidió exactamente con la referencia pausada; si se capturó 193/194 en su lugar, esto no demuestra que 192 no se presentara. Tras solicitar Pause, «Play» reapareció en 125–164 ms en el candidato (152–257 ms pre-fix); los globales AX del candidato fueron 456/430/457 (debug) y 455/457/457 (release), estables tras 450 ms. La petición de Pause queda fuera del intervalo común, no usar ese global final para calcular la tasa.

### Muestreo y límites

ScreenCaptureKit solicitó un cuadro cada 1/30 s y solo capturó la ventana identificada por PID. PTS de captura y llegada al callback se guardaron por separado; OCR del contador se ejecutó después. El probe solo sondeó el botón al arrancar y AX al preparar y confirmar Pause, no el global durante la ventana medida. Hubo 307–310 muestras completas por pasada nueva; mayor hueco 39–43 ms, p95 de trabajo en callback 0,97–1,22 ms, máximo 4,42 ms y peor demora PTS→callback 11,12 ms. T1 tuvo 295–313 muestras y un hueco aislado de 238 ms (debug 3). El muestreo puede saltar cuadros; no explica las mesetas de varios segundos en debug con muestreo regular. No se aisló el coste del compositor ni se midieron fps internos.

Cada proceso probó su primer Play, pero abrió el montaje, dibujó y navegó en pausa antes de medir. No hubo reinicio del equipo, purga de cachés ni reinicio del dispositivo de audio. La matriz es de procesos nuevos con preparación previa, no una prueba de arranque totalmente en frío, desarrollo sostenido, otros equipos, otras rutas de audio ni todos los montajes.

## Flujo nativo y copia corregida

Con release candidato, se abrieron copias limpias de la evidencia previa de `grip-39-80`. Los botones de paso llevaron **190→191→192→191→192** en pausa. AX mostró `arrival` local 191 y `welcome` local 0; el corte cambió 331 668 píxeles RGB exactos. Las dos capturas de 191 y las dos de 192 fueron idénticas entre sí.

Se seleccionó `welcome`, se adoptó el plano previamente corregido `shot02-edited` mediante «Replace Source» y se guardó con «Save Copy». Se cerró y abrió el montaje guardado en otro proceso. No se recreó el dibujo del agarre. AX confirmó `Source: shot02-edited` al reabrir y el manifiesto solo cambió la referencia de `welcome`; los planos guardados coincidieron con sus fuentes en la copia de trabajo. Comparando el lienzo de `shot02` con el corregido, los globales **230 / 231 / 251 / 271 / 272** (locales 38 / 39 / 59 / 79 / 80) cambiaron **0 / 154 / 152 / 140 / 0** píxeles. La imagen adoptada y la reabierta fueron idénticas en los cinco puntos: conserva el intervalo [39, 80). La fuente previa no se modificó.

## Secuencia con audio sintético

Una pasada adicional de release por revisión con otra copia de A6 y una pista estéreo PCM sintética de 48 kHz, con tonos distintos por cuadro, desde antes de 190 y a ambos lados del corte. Ruta de salida por defecto observada: Bluetooth. Se guardaron audio digital de la aplicación por PID (bloques de 20 ms, continuo), PTS y estados AX. No se capturó micrófono. Esto comprueba señal digital del transporte, **no** sonido de auriculares/altavoces, latencia acústica ni sincronía audiovisual calibrada.

| Release | Play→primer bloque con señal / reinicio | Primer tramo: tonos / global pausado | Reinicio: tonos / global pausado |
|---|---:|---|---|
| `2f54637` | 1,714 / 1,705 s | 190→218 / 215 | 215→235 / 232 |
| `2afece2` | 1,678 / 1,697 s | 190→219 / 216 | 216→236 / 232 |

En ambas revisiones, Pause antes del arranque dejó el global en 190 sin señal digital hasta volver a pulsar Play; el transporte luego cruzó a 192, pausó sin seguir moviendo el lienzo y retomó desde la exposición retenida. Los buffers completos en pausa no superaron RMS 0,005. El último bloque con señal del candidato cruza la marca AX final en ~4 ms y faltan 30–31 ms al final del muestreo. El último tono identificable supera al global que queda en pausa por **3–4 cuadros** (en pre-fix, 3); al retomar puede repetirse ese fragmento. No se acredita una pausa de audio exacta a nivel de muestra ni se concluye una regresión audible por una única pasada por revisión.

## Registros

Todo queda en `target/v014-play-t4/` (ignorado por Git). `baseline/` copia scripts, ejecutables, entradas y evidencia de T1 desde `/tmp/trazempo-v014-play.IckWaOy1/` (no se copió su caché de compilación). `*-build-{debug,release}.log`, `bin/`, `binaries.sha256`, `host.txt` y `provenance.txt` identifican las compilaciones y el origen. Para `2f54637` se extrajeron `apps/viewer` y `crates/trazempo-pose` de ese commit a `pre-source/`; para `2afece2` se comprobó que las fuentes de esos directorios coincidían con el commit. Con `CARGO_TARGET_DIR` dentro del scratch, `DEVELOPER_DIR` de Xcode y el archivo local de Skia de T2 en `SKIA_BINARIES_URL`, se ejecutaron en cada árbol:

```sh
cargo build --locked --offline --manifest-path apps/viewer/Cargo.toml --bin trazempo-editor
cargo build --locked --offline --manifest-path apps/viewer/Cargo.toml --bin trazempo-editor --release
```

- `matrix.py` reutiliza el probe de T1 con sus referencias y geometría; `matrix-1/` conserva PTS, coste, acciones, configuración, hashes, deltas, ppm, OCR y CSV derivados por pasada. `comparison-with-spans.csv` incluye T1 y ambas revisiones; `hold-comparison-final.txt` documenta cuadros nativos del segundo corte y el control con el mismo tramo de `welcome`.
- `grip-3/` y `grip-3.log` registran paso, adopción, guardado y reapertura; `grip-1/` y `grip-2/` preservan intentos excluidos (localización del campo AX y selección del plano al reabrir, respectivamente). `audible-1/`, `audible-pre-fix-1/` y sus `*-final.log` conservan PCM, tiempos, tonos y análisis; `audio-canvas-pause.txt` registra los seis intervalos pausados sin cambios RGB ≥4. Los intentos de análisis preliminar no son evidencia de conformidad: no distinguían el buffer que cruza el instante de Pause ni el margen final sin captura.
- No se reejecutaron las suites de producto ni se volvió a medir exportación en esta pasada nativa. Esta documentación no cambia comportamiento ni tiene un RED de implementación aplicable. S5 (validación con artista) no forma parte de esta verificación.
