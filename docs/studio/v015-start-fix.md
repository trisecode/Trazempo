# Trazempo v0.15 · S6 — inicio directo de secuencia (T6)

**El candidato elimina el adelanto fijo de secuencia, pero no cumple B en frío.** La pasada a 2.953,5 ms se conserva. Otro arranque lento desde 0 se descompuso con marcas internas; `AVAudioPlayer.play`, no `prepareToPlay`, dominó esa espera. Esta evidencia no cierra S6 ni puntúa un recorrido completo.

## E4 · Arranque medido

Corto congelado (5.760 cuadros, 1080p/24, 32 WAV/39 señales), control A6 silencioso; se verificaron 51 y 11 archivos respectivamente antes y después. Mismo equipo y geometría de [T3](v015-measure.md): Mac17,3/M5, 24 GiB, display de 75 Hz, captura de la ventana del PID a 30 Hz solicitados. Release de `153c08d` con el candidato local en `audio_transport/macos.rs`: tras `prepareToPlay`, secuencia usa `play` sin plazo artificial. No se modificó producción en esta investigación. Frío = primer Play en proceso nuevo, no disco/dispositivo purgado; caliente = segunda pasada del mismo PID, sin reabrir ni editar. Pares seriales. Se conservaron PTS, llegada, AX y el umbral de T3 (≥371 píxeles con delta ≥4); no se usa «Pause» como primer cuadro.

| Corto 0→≥185, orden AX → cambio significativo (ms) | Frío (B ≤750) | Caliente (B ≤550) |
|---|---:|---:|
| `direct-play-1` | **2.953,5** | 264,8 |
| `direct-play-2` | 353,3 | 270,2 |
| `direct-play-3` | 545,4 | 267,5 |
| `paired-stock-1` | 373,9 | 294,9 |
| `paired-marked-1` | 362,7 | 323,5 |
| `paired-marked-2` | **790,8** | 295,2 |
| `paired-stock-2` | 472,4 | 166,3 |

Los primeros tres pares son el candidato sin marcas. Los siguientes cuatro son diagnóstico, no mezcla estadística con T3: mismo probe y fixture, orden candidato→marcado / marcado→candidato; cada fila es un PID distinto. `direct-cue-1` (528,5/480,4 ms) sólo tiene vídeo y AX pese al nombre: **no hay `cue.csv`**. La captura digital separada, con el binario candidato (`stock-cue-confirmed`), dio 390,7/332,8 ms visibles. En A6, el candidato dio 195,6/312,7 ms desde 0 y 279,8/266,4 ms desde 190 (primer cambio significativo, corte a 192); ambos pares llegaron a ≥390 y pausaron. Los inicios del control pasan B en estas pasadas; no se repuntuaron cadencia, mesetas ni exportación de A6.

**El extremo original no es un vacío de captura.** Desde PTS −28,5 ms hasta +2.953,5 ms hubo 53 muestras completas, ninguna incompleta, mayor hueco **80,7 ms** y peor retraso PTS→callback **5,7 ms**. Lienzo y contador capturados siguieron en el índice inicial hasta +2.920,6 ms. El botón ya mostraba `Pause` a +2.887,3 ms. La primera lectura AX fue a +2.952,5 ms, respondió en ~0,2 ms en global **1**, y las siguientes dieron **6** y **11** a +3.161/+3.362 s. La serie no consulta AX antes del OCR de `Pause`, no guarda audio digital, ni guarda el primer cuadro cambiado como imagen; no puede adjudicarse retrospectivamente la espera a AX, AppKit o AVFAudio, ni demostrar exactamente cuándo arrancó el sonido. El delta de 499 píxeles coincide con todos los arranques desde cero, no con una animación que hubiese avanzado varios segundos sin verse.

**Descomposición directa (scratch, reloj uptime común):**

| Caso instrumentado | Orden→entrada del comando | Mix + transporte | `prepareToPlay` | `play` síncrono | Primer avance / primera entrega |
|---|---:|---:|---:|---:|---:|
| `paired-marked-1` frío, cuadro 0 | 103,5 ms | 61,0 ms | 33,9 ms | 58,3 ms | 304,6 / 351,5 ms |
| `paired-marked-2` frío, cuadro 0 | 103,5 ms | 59,8 ms | 39,5 ms | **480,2 ms** | 721,8 / 771,0 ms |
| `marked-eof-restart` frío, seek 5580 | 104,3 ms | 66,3 ms | 41,8 ms | **933,0 ms** | 1.197,7 / 1.244,9 ms |

En el segundo par marcado hay un hueco de 599,4 ms entre muestras completas; **no** se interpreta por sí solo como bloqueo. Las marcas, independientes de los callbacks de pantalla, muestran que el primer cuadro se entregó a 771,0 ms, ya fuera de B, y la captura lo mostró 19,8 ms después. `prime` esperó ≤1 ms en esas tres pasadas; `initWithData` ≤0,9 ms. En la sonda extendida se midieron ~1 ms o menos del sello de la petición a `AXPress`, retorno de `AXPress` alrededor de 102–103 ms y entrada al comando alrededor de 103–104 ms; esa latencia previa no se cargó al backend. El seek tardío tiene deltas visuales por debajo del umbral (primer delta de 192), así que sus tiempos de entrega/digital no se puntúan como arranque visual de B. Sí prueba que `play` solo puede consumir más de 750 ms. Un par AX-only, sin stream de captura, dio `play` 27,3/14,7 ms y primera entrega 347,4/296,4 ms. Es un control negativo único: ni reproduce el extremo ni aísla si la captura altera la frecuencia de las colas largas; tampoco mide primer píxel.

## E3 · Inicio de imagen, señales y cursor (no exportación)

- **Señales desde cero:** `stock-cue-confirmed` sí capturó audio digital de la ventana del PID. El primer bloque de `watch-title` tuvo PTS a 308,9/259,4 ms de la orden; `watch-first-wind` llegó 6.000 ms después en ambos casos (288.000 muestras en el manifiesto). Correlación de envolvente RMS con el PCM congelado ≥0,973 para título y ≥0,997 para viento. En los pares marcados con ambos cues el primer bloque del título quedó 6,7–18,3 ms antes del cero estimado a partir de la primera lectura del cursor. Bloques estéreo de 960 muestras a 48 kHz, resolución de 20 ms y sondeo del cursor: no prueba que el sonido se adelante, ni mide latencia a altavoz, sincronía muestra a muestra o ausencia de drops. Sólo se guardó pico/RMS digital, no PCM de captura ni micrófono.
- **Imagen:** las aperturas capturadas desde 0 son idénticas, incluida la del extremo. En `marked-cue-reference-2`, la primera imagen cambiada en cada pasada coincide byte por byte con la captura de la exposición **1** al buscarla en pausa. El cursor avanzó primero a 29/54; al presentar la exposición 1 era **2.015/2.038**, en el intervalo correcto [2.000, 4.000). Primera PTS visible a 431,8/470,4 ms, 17,1/17,9 ms después de la entrega; 78,3/76,0 ms después del primer bloque digital del título, que empieza en la exposición 0, no en la 1.
- **Pausa/reanudación sin seek:** `marked-pause-resume` detuvo un título aún activo. AX solicitó pausa, el editor empezó a atenderla +103,1 ms y terminó el stop +154,1 ms. El último bloque activo termina en PTS +159,5 ms; quedan 300 ms de bloques inactivos de los ~460 ms observados tras la orden. No se promete corte instantáneo al presionar. La imagen pausada en **20** se conservó hasta reanudar; se abrió una sesión en **40.000** (inicio del cuadro mostrado, no la lectura de parada **41.241**), la primera lectura fue 40.027 y el primer cuadro nuevo fue **21** con cursor 42.002. El título parcial corresponde al offset reanudado (correlación 0,986); el viento empezó 5.160 ms después del primer bloque, frente a 5.166,7 ms nominales desde 40.000. No es prueba de pausa sample-perfect ni cubre una segunda orden mientras `play` está bloqueado.
- **EOF/reinicio sin seek intermedio:** desde global **5580**, salida en 11.160.000, primer avance +44 muestras y entrega de **5581** en 11.162.048. `home-morning` se capturó ~500 ms después del avance estimado (error frente a su muestra nominal 11.184.000: +1,1 ms medidos; resolución 20 ms). Se entregó **5759** y el callback nativo de éxito llevó al cursor exclusivo **11.520.000**, estado completado, botón `Play` y último cuadro aún visible. El siguiente Play desde ese EOF volvió a muestra 0. La primera imagen distinta de EOF coincide byte por byte con la apertura pausada en 0 (es el reset, no el primer avance); luego se presentó cuadro 1 con cursor 2.053 y reaparecieron los dos cues. Esto prueba el tramo final por seek y el reinicio observado, no un pase continuo de cuatro minutos.

## Decisión y siguiente paso

1. No contabilizar los éxitos nuevos como explicación del extremo ni volver al adelanto fijo. Las cifras respaldan retirar el plazo como cambio acotado, no afirmar que el inicio frío ya cumple B. No hay evidencia para modificar prefetch, bajar resolución, cambiar el reloj de muestras ni desplazar el contador antes que el audio.
2. Antes de otro cambio productivo, repetir **la llamada `play` de secuencia** con marcas de entrada/salida emparejadas desde cuadro 0 y seek tardío, alternando captura encendida/apagada, registrando dispositivo/ruta de salida y el despacho AX. Si aparece la cola larga sin captura, tomar una muestra de pila acotada al PID durante esa llamada para distinguir espera de AVFAudio/dispositivo de planificación del hilo. Si sólo aparece con captura, calificar ese observador antes de cambiar el backend, sin descartar el extremo original. La superficie de corrección candidata más estrecha es la preparación/arranque de `Timing::Sequence` en `apps/viewer/src/audio_transport/macos.rs`, no Contact ni graph. Mover la misma llamada fuera del hilo UI podría mejorar capacidad de respuesta, pero no por sí solo el primer cuadro gobernado por audio. Cualquier fase explícita de preparación anticipada o alternativa de salida debe medir su coste también, conservar cancelación, seek/EOF y señales, y pasar B con audio real; no usar precalentamiento oculto ni una pausa artificial nueva.
3. **E3:** hay evidencia digital y de imagen de inicio, no revalidación del MP4 tras cambios. **E4:** B frío sigue abierto; falta recorrido completo de cadencia, holds y memoria. **P2:** pausa/reanudación y EOF del sondeo no reemplazan navegación, cancelación, recuperación ni exportación; T4 anterior no se repitió. Pendientes también la exportación A6 y el incidente de 125 s de T1.

## Recibos locales

`target/v015-start/analysis-direct-verified.log` reúne 32 pasadas (8 originales, 22 nuevas con captura, 2 nuevas AX-only). Los directorios de cada pareja conservan `actions.txt`, `ax.tsv`, `samples.csv`, `editor.log` y, cuando se habilitó audio, `cue.csv`. `direct-binaries.sha256` identifica el candidato y el release marcado. `instrument-direct.py` coloca marcas sobre el candidato actual en `direct-source/`; se construyó offline con Skia local (`build-direct.log`). `make-probe-direct.py` modifica sólo la sonda scratch. `marked-cue-reference.log` conserva el intento vencido (se leyó el último token del rótulo AX en lugar del total); la versión corregida está en `marked-cue-reference-2`. Los logs de análisis preliminares conservan errores del auxiliar, no son mediciones adicionales.

La sonda recibe sólo el PID que lanza `native.py`. Repetición sobre copias congeladas, con nombre de salida nuevo, desde la raíz:

```sh
d="$PWD/target/v015-start"
DIAG_CUE=1 START_PROBE="$PWD/target/v015-diagnose/probe-cue" \
  DIAG_EDITOR="$PWD/apps/viewer/target/release/trazempo-editor" \
  python3 -B -u "$d/native.py" stock-cue-new play 0 185
python3 -B "$d/fixtures.py"
python3 -B "$d/analyze-direct.py"
```
