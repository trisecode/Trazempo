# Trazempo v0.15 · S1 — Control A6 y presupuestos propuestos

**Referencia medida; opción B aprobada antes de medir el corto largo.** Esto mide el A6 silencioso, no el corto largo. Hay cuatro pasadas nativas útiles de Play y cuatro exportaciones publicadas; hubo además una exportación que no publicó antes del límite del sondeo. No se declara un resultado de rendimiento para v0.15.

## Entrada, equipo y estados de caché

- Control: [montaje cartoon A6](../../exports/trazempo-a6.pP67tDe3/film/README.md), `film/resultado/proyecto` según `film/resultado/SHA256SUMS` (`de27432a0dfb3c5da4aba9ce95a43ac124a3df8121a7a30e0cff4b5ba235bcf5`). Se copiaron solo los **11** archivos del proyecto a `target/v015-base/proyecto/`: `sequence.json`, seis grafos y cuatro archivos de contactos. Coincidieron con el manifiesto en origen y copia antes y después; también se cotejaron los hashes del MP4 de referencia, `plan.json` y `evidencia.json`. No se volvió a verificar el lote histórico de PNG ni se tocó el original.
- Lienzo **1920×1080**, **24 fps**, **1.440** cuadros, **60 s**. Inicio global de cada plano: `0 / 192 / 432 / 672 / 960 / 1200`; el primer corte es `arrival` local 191 → `welcome` local 0 (`shot02`). No hay `audio.json` en el montaje ni en los planos; el MP4 de referencia es H.264 sin pista de audio. La exportación de la aplicación en cambio incluye AAC silencioso.
- Host: **Mac17,3**, Apple M5 **arm64**, **10 núcleos CPU**, **24 GiB** de RAM, macOS **27.2.1**. Captura nativa en pantalla 1920×1080 a **75 Hz**, ventana 1180×782 y lienzo recortado **812×456** a 1×. Sin números de serie, nombres de máquina, audio privado ni datos de participantes.
- Código: `1e105e1b9b0f0cd8784bfa216e5998ee70854b9d`, extraído con `git archive` en `target/v015-base/source/` (218 archivos comprobados contra los blobs de Git). Se compiló `trazempo-editor` en **release** con Cargo/rustc **1.100.1**, Skia **0.159.0** de un archivo binario local y FFmpeg/ffprobe **9.0.2**. SHA-256 del ejecutable: `c63a79ee1138a706c4f5ab981ee52f64bbbb627c99e424691cf6895e2509f6f4`. El ejecutable auxiliar de etapas tiene su propia huella; no reemplazó al editor.
- **Frío = proceso nuevo**, primera pasada sobre la copia. Para Play se mide por separado lanzamiento → primer estado pausado leído por AX (0,741 / 0,271 s; incluye latencia de sondeo, no es primer píxel). Antes de medir Play, ambas pasadas se posicionan en 191, 192 y 190 y se dejan estabilizar en pausa. Por tanto, primer Play **no** es abrir desde cero ni leer un disco frío. Para exportación fría se pulsa «Export MP4» al abrir, sin reproducir antes; el cronómetro no incluye la apertura.
- **Caliente = segunda pasada en el mismo PID** y sin editar ni reabrir. Se conservan las cachés que naturalmente queden en el proceso y el SO, **no** se fuerza un hit de caché: Play crea otro worker/prefetch, y ambas exportaciones lanzan un FFmpeg nuevo. En el auxiliar de etapas la segunda pasada conserva proceso y manifiesto abierto, pero vuelve a cargar cada grafo y a armar el mix. No se purgaron cachés del SO, ni se controlaron arranque del sistema, temperatura o carga global. El orden siempre fue primera/repetición; no se deduce causalidad por diferencias pequeñas.

## Play visible (editor release)

AX acciona solo el PID de la prueba. ScreenCaptureKit toma solo su ventana, solicita 30 Hz; OCR lee contador y botón después de la pasada (la detección inicial de «Pause» sí ocurre en vivo). Cambio de imagen: ≥371 píxeles con delta ≥4 en algún canal RGB respecto a la captura anterior. Arranque = solicitud AX de Play → primer cambio de imagen; la ventana de recuento dura 10,60 s desde el primer «Pause» visible, y el tramo móvil comparable es global **192–390**. Una meseta observada va de la primera a la última muestra sin otro cambio significativo; no es una medición continua.

| PID de prueba / pasada | Arranque (ms) | Final; cambios contador / lienzo | Cambios/s en 192–390 | Peor meseta móvil (ms) | Peor meseta tras primer corte (ms) | Muestras; mayor hueco (ms) |
|---|---:|---:|---:|---:|---:|---:|
| 1 / frío | 244 | 444; 253 / 241 | 23,66 | 67 | 442 (421–431) | 309; 67 |
| 1 / caliente | 258 | 444; 254 / 242 | 23,81 | 68 | 408 (421–431) | 311; 39 |
| 2 / frío | 252 | 444; 254 / 242 | 23,79 | 68 | 433 (421–431) | 307; 56 |
| 2 / caliente | 272 | 445; 255 / 243 | 23,88 | 38 | 451 (420–431) | 308; 41 |

En las cuatro pasadas se observó 191→192 y la imagen en 192 coincidió con su captura en pausa; se confirmó Pause al final. La meseta larga se da con contador avanzando cerca del segundo corte; coincide con el tramo casi estático caracterizado en T4. No se usa como peor meseta del tramo móvil. Los huecos de captura pueden ocultar cuadros: los cambios/s no son fps internos, y las diferencias entre contador y cambios visibles no son un recuento de drops. Muestreo cerca de los dos primeros cortes, **no** cadencia visible de los 60 s completos. El máximo RSS de vida por PID (dos Plays más apertura y pausa), vía `wait4`, fue **242,9 / 242,3 MiB**; no se midió su pendiente durante Play.

**Control histórico separado:** [T4 final v0.14](v014-play-final.md), `c8fdd12`, tres primeros Plays release en procesos nuevos ya abiertos y preparados; **250–260 ms** de arranque, **23,81–23,90 cambios/s** y **36–72 ms** de peor meseta en 192–390. La meseta poscorte más larga fue **406–450 ms** en 421–431. Contexto comparable de geometría/umbral, no repetición nueva, ni evidencia de audio, render interno o exportación.

## Evaluación, raster y audio del control

El auxiliar release abre el manifiesto y llama al preflight nativo. Para cada plano usa el grafo de presentación de `OpenedProject` como `Renderer`: reserva e inicializa RGBA, mide `Graph::sample`, luego `graph_stage::editor::render_at`. Esta última cifra incluye trabajo de formas/efectos que ocurre dentro del raster; no es un cronómetro de Skia puro. Son los **1.440 cuadros en orden por pasada**, sin AppKit, encoder, colas ni saltos. p50 = mediana; p95 = rango más próximo (`ceil(0,95 × n)`); máximo observado. Las etapas no equivalen a presentar un cuadro ni a medir su latencia de UI.

| Trabajo por cuadro (ms, p50 / p95 / máximo) | Frío | Caliente |
|---|---:|---:|
| Buffer RGBA | 0,032 / 0,035 / 0,899 | 0,032 / 0,034 / 0,074 |
| Evaluación `Graph::sample` | 0,024 / 0,030 / 0,102 | 0,024 / 0,029 / 0,044 |
| Raster `render_at` | 14,291 / 17,889 / 36,010 | 14,268 / 17,856 / 20,212 |
| Suma por cuadro (entera, antes de calcular percentiles) | 14,349 / 17,948 / 36,064 | 14,326 / 17,914 / 20,273 |

Trabajo acumulado de esas tres etapas: **19,450 s / 19,326 s**; no incluye parseo u otra espera. Abrir el manifiesto: **22,945 ms** una vez. Preflight de seis planos: **17,171 / 15,085 ms**. La carga individual de grafo/workspace: **1,306–1,728 / 0,755–3,875 ms**. Auxiliar completo: **39,16 s** de pared y **37,5 MiB** de RSS máximo.

`Sequence::audio_mix`: **0,085 / 0,044 ms**, una lectura por estado. Construcción de `AudioTransport::for_sequence`: **375 / 208 ns**, por debajo de 0,001 ms; una lectura corta por estado, no una estimación robusta. El mix tuvo pico **0** y **2.880.000 muestras estéreo a 48 kHz**: usa reloj monotónico, no dispositivo. No se midieron decodificación de medios audibles, preparación del dispositivo, latencia hasta altavoz, carga de audio con tracks, ni sync A/V. Esa ausencia no vale como cumplimiento de ningún presupuesto de audio futuro.

## Exportación nativa y memoria

En dos procesos nuevos, dos «Export MP4» en el mismo PID, sin Play en paralelo. Tiempo desde la solicitud AX hasta la primera observación del MP4 publicado atómicamente. El intervalo va de la última observación negativa a la primera positiva (sondeo ~0,2 s). La operación real incluye preflight, preparación y escritura PCM, render, H.264/AAC y publicación, sin atribuir tiempos parciales al encoder.

| Proceso / pasada | Intervalo de publicación (s) | RSS máx. muestreado editor / FFmpeg / suma simultánea (MiB) | Medianas de RSS sumado: 2–8 / 10–18 / 20–27 s (MiB) |
|---|---:|---:|---:|
| 1 / frío | (28,337; 28,563] | 143,0 / 258,2 / 400,7 | 399,8 / 392,9 / 383,6 |
| 1 / caliente | (28,525; 28,752] | 135,1 / 258,0 / 392,9 | 392,4 / 392,5 / 354,9 |
| 2 / frío | (28,437; 28,658] | 142,8 / 258,1 / 400,5 | 399,7 / 396,8 / 358,3 |
| 2 / caliente | (28,457; 28,680] | 134,8 / 266,4 / 400,9 | 391,9 / 392,6 / 392,8 |

128 muestras por exportación, `ps` de editor y su proceso FFmpeg. La suma puede contar páginas compartidas; no cubre WindowServer/GPU y puede perder picos entre muestras. `wait4` devolvió **258,2 / 266,4 MiB** al recoger cada proceso tras dos exportaciones. Coinciden con los picos muestreados de FFmpeg de cada sesión, por lo que no se atribuyen al editor solo; el pico aislado del editor se reporta únicamente como muestra de `ps`. Los cuatro tramos válidos no muestran crecimiento sostenido del RSS combinado; no prueba ausencia de fugas. Los cuatro MP4 publicados se validaron con ffprobe (1.440 cuadros **decodificados**, 24 fps, 1920×1080, 60 s, H.264/AAC 48 kHz estéreo). FFmpeg decodificó **2.880.000** muestras estéreo por archivo, todas cero. Los cuatro MP4 tuvieron SHA-256 idéntico; no se comparó fidelidad de píxeles con el MP4 histórico, que usa otra codificación.

**Intentos sin tiempo de publicación:** `export-1` abortó al comparar dos relojes con distinto origen; dejó staging y no es una lectura temporal. `export-2`, ya con reloj común, seguía sin MP4 publicado al llegar a **125 s**. La última muestra con FFmpeg fue a 124,91 s. Después de terminar el editor se observó un MP4 de 60 s en staging; eso no prueba que la exportación se hubiera publicado ni fija el instante en que terminó el encoder. La causa no se aisló; es evidencia de variabilidad o incidencia, no un resultado que se pueda descartar al fijar fiabilidad. Las corridas `export-3` y `export-4` sí publicaron con verificación AX y salida normal. No se modificó ni limpió el staging incompleto.

## Para decidir antes de S3 — no son límites aprobados

Mantener 1080p/24 en el equipo de referencia. Explorar **tres** procesos nuevos por caso, cada uno con repetición inmediata en el mismo PID. Valorar todos los intentos: un timeout reproducido o sin explicación no se convierte en éxito por excluirlo del promedio. Congelar tramos móviles antes de medir (A6 192–390; en el corto, tramos con movimiento declarado y comprobado contra las imágenes de referencia), y registrar también cortes, huecos de captura y tramos estáticos por separado. Solo aplicar cambios/s a los tramos con cambio de imagen casi por cuadro; si hay animación deliberada a doses, comparar con la cadencia prevista de ese tramo y no con 24 cambios/s. Verificar cobertura/avance del reloj por separado y no llamar «perdido» a un cuadro que pudo caer entre capturas.

| Métrica (frío / caliente, cada intento) | Opción A — margen estrecho, prioriza interacción | Opción B — margen mayor para composición/audio |
|---|---:|---:|
| Play: orden → primer cambio | ≤0,50 / 0,40 s | ≤0,75 / 0,55 s |
| Tramo móvil a unos: cambios/s, mínimo | ≥23 / 23 | ≥22 / 23 |
| Peor meseta móvil muestreada | ≤125 / 100 ms | ≤170 / 125 ms |
| Evaluación + buffer + raster, p95 | ≤25 / 23 ms | ≤33 / 28 ms |
| Evaluación + buffer + raster, máximo | ≤42 / 42 ms | ≤65 / 55 ms; exige pasar Play visible igual |
| Preparación de audio (mix + construir transporte, no salida; propuesta a confirmar con tracks representativos) | ≤200 / 100 ms | ≤500 / 250 ms |
| A6 exportación completa | ≤38 / 35 s | ≤53 / 45 s |
| Cuatro minutos exportación completa | ≤150 / 140 s | ≤210 / 180 s |
| Exportación: máximo RSS combinado muestreado A6 / cuatro minutos | ≤600 / 900 MiB en ambos estados | ≤750 / 1.200 MiB en ambos estados |

Además del cap de memoria, para S3 informar medianas en ventanas 15–30 y 90–105 s del mismo recorrido, por proceso; una subida >128 MiB (A) o >256 MiB (B) merece diagnóstico incluso si el máximo pasa. Si una exportación dura menos, usar ventanas de igual duración tomadas al 10–25 % y 70–85 % del tiempo. Es señal de investigación, no diagnóstico de fuga sin controlar contenido/caché. Registrar también pico propio del editor y tendencia por tramo en Play. Presupuestar la preparación con audio sintético/representativo del montaje futuro antes de aplicar la cifra como puerta de calidad; no usar A6 sin pistas como medida sustitutiva. Si 125 s sin publicar vuelve a ocurrir en A6, ambas opciones lo rechazan; repetir no lo da por explicado.

**Escala a cuatro minutos:** 5.760 cuadros (4×). Con composición y encode de complejidad similar, las corridas publicadas de ~28,3–28,8 s dan **~113–115 s** por regla lineal y ~77–78 s de trabajo acumulado de buffer/evaluación/raster del auxiliar. No son pronósticos: apertura fija no escala 4×, preflight depende de planos y grafos únicos, y el coste por cuadro cambia con capas, deformación, transiciones y encode. El tiempo por cuadro para reproducción sigue siendo **41,67 ms** a 24 fps; no se cuadruplica. Un PCM s16 estéreo 48 kHz de 240 s ocupa **46,08 MB** si se materializa completo (11,52 MB en A6); RAM no escala 4× por eso: exportación escribe bloques, Play audible puede materializar audio y la retención de medios/caché depende de las fuentes. La referencia silenciosa no estima ese coste. A da margen sobre la proyección sin diluir la meta interactiva; B compra margen medible para contenido más costoso. También se puede **aplazar** la elección y no evaluar el corto hasta revisar los presupuestos.

## Repetición y evidencia local

Ejecutar desde la raíz, con un directorio de evidencia nuevo si se quiere preservar estas corridas. `target/v015-base/` está ignorado por Git. Selección de comandos usados (valores absolutos de `base` para compilación y sonda):

```sh
base="$PWD/target/v015-base"
git archive HEAD apps/viewer crates/trazempo-pose Cargo.toml Cargo.lock | tar -xf - -C "$base/source"
# Mismas variables para ambos builds:
export CARGO_TARGET_DIR="$base/cargo"
export SKIA_BINARIES_URL="file://$PWD/target/v014-play-t2/runs/skia.tar.gz"
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
unset FORCE_SKIA_BINARIES_DOWNLOAD FORCE_SKIA_BUILD
cargo build --locked --offline --manifest-path "$base/source/apps/viewer/Cargo.toml" --bin trazempo-editor --release --features skia-safe/no-compile
cargo build --locked --offline --manifest-path "$base/source/apps/viewer/Cargo.toml" --example v015-stages --release --features skia-safe/no-compile
python3 -B "$base/fixture.py" copy
swiftc -O -parse-as-library -module-cache-path "$base/swift-cache" "$base/probe.swift" -o "$base/probe"
python3 -B -u "$base/native.py" playback-1 play
python3 -B -u "$base/native.py" playback-2 play
python3 -B -u "$base/native.py" export-3 export
python3 -B -u "$base/native.py" export-4 export
/usr/bin/time -l "$base/cargo/release/examples/v015-stages" "$base/proyecto" > "$base/stages-1.csv" 2> "$base/stages-1.time"
python3 -B "$base/summarize.py"
python3 -B "$base/verify.py"
```

- `build-release-local.log`, `build-stages.log`, `environment.txt`, `editor.sha256`, `stages.sha256`, `source-commit.txt`: procedencia. `build-release.log` conserva el intento fallido (101): al forzar búsqueda de hash de Git para Skia no se seleccionó el binario local, su build script intentó obtener fuentes y terminó sin `ninja`. Los builds de medición usaron archivo local y `skia-safe/no-compile` para impedir ese fallback.
- `playback-{1,2}/{first,repeat}/`: PTS, deltas, hashes de lienzo, OCR y acciones AX. `stages-1.csv`: 2.880 filas de cuadro y 14 filas de preparación/carga. `export-{3,4}/`: RSS, estados AX; sus logs raíz incluyen los intervalos y el pico de vida. `export-1/`, `export-2/` y los directorios de staging corresponden a los dos intentos no publicados.
- `reference-media.json`, `movie-{1,2,3,4}.json`, `summary.txt`, `verification.txt`: comprobación de metadatos, cálculos, identidad de fuentes y binarios, y referencia silenciosa. Esto es verificación de una medición, no un cambio de comportamiento ni una prueba RED/GREEN.

Decisión: el usuario seleccionó B con todos los límites de la tabla. El intento sin publicación en 125 s sigue sin explicación; no se descarta.
