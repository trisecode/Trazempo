# Trazempo v0.14 · Reproducción nativa (T1 / S1)

**Veredicto: S1 cumplida.** Release mostró alrededor del doble de cambios de lienzo que debug después del corte (23,5–23,9/s frente a 11,7–12,0/s), aunque el contador global terminó en rangos parecidos. Release no eliminó la pausa visible de arranque: el lienzo pasó **0,823–1,497 s** sin un cambio significativo después de que apareció «Pause», frente a **1,596–1,666 s** en debug. El caso anterior de apenas 190→206 en 10,31 s no se reprodujo en estas seis pasadas. Hay evidencia para investigar el arranque y el cruce en S2, no para atribuir una causa ni corregir el motor todavía.

## Comparación

A/B de perfiles del mismo candidato `55e5b4ba9c079a3f2b984872dadb5ece46654425`. El anterior `db5d63b6c3506a82ca522ad051e3a3fb6ae32b5a` es referencia de procedencia, no otro binario medido. Mac17,3 (arm64), macOS 27.2.1; mismo monitor 1920×1080 a 75 Hz, ventana AppKit de 1180×782 al mismo origen, montaje 1920×1080 a 24 fps y recorte interior de lienzo de 812×456 píxeles. Copia aislada de `/tmp/trazempo-v014-T4.wrofKR9F/artist-start`: el manifiesto apunta `welcome` a `shot02` y el corte es `arrival` local 191 → `welcome` local 0. `diff -qr` no encontró cambios entre la fuente y la copia antes ni después.

Tres pasadas por perfil, alternadas debug/release, cada una en un proceso nuevo. Se tomaron referencias en pausa en 191, 192 y 190 antes de pulsar «Play» en 190. Solo se reprodujo una instancia de prueba a la vez. Las ventanas se verificaron en pausa antes de cerrar las primeras cinco; release-3 quedó en «Play» (pausado) en global 436, PID 43117.

| Pasada | Global en 10,60 s (avance) | Cambios del contador / lienzo | Mayor meseta de lienzo | Corte observado (s desde «Pause») | Global al pausar (AX) |
|---|---:|---:|---:|---|---:|
| Debug 1 | 407 (+217) | 109 / 108 | 1,596 s | 191 a 1,596 → 194 a 1,630 | 413 |
| Debug 2 | 406 (+216) | 106 / 105 | 1,666 s | 191 a 1,666 → 193 a 1,698 | 418 |
| Debug 3 | 408 (+218) | 108 / 107 | 1,598 s | 191 a 1,598 → 193 a 1,633 | 425 |
| Release 1 | 410 (+220) | 219 / 217 | 1,479 s | 191 a 1,479 → 192 a 1,515 | 412 |
| Release 2 | 410 (+220) | 220 / 218 | 1,497 s | 191 a 1,497 → 192 a 1,529 | 426 |
| Release 3 | 425 (+235) | 235 / 229 | 0,823 s | 191 a 0,860 → 192 a 0,892 | 436 |

- El intervalo común empieza en la primera captura que muestra «Pause» y termina a los 10,60 s; la tabla usa la última muestra dentro del intervalo. De la orden «Play» a «Pause» visible pasaron 0,833–0,923 s en debug y 0,179–0,932 s en release, fuera del intervalo. La orden de pausar llegó a los 10,669–11,264 s de reproducción visible; 0,163–0,322 s después volvió a verse «Play». AX confirmó el global final, estable tras 450 ms.
- El cambio de plano se vio en las seis pasadas: cambiaron 330 976–330 978 píxeles del recorte al entrar en `welcome`. En release se capturó el par de posiciones 191 y 192, y el lienzo de 192 coincide con su referencia en las tres pasadas. En debug se observó `191 → 193/194`: **192 no se capturó**, lo cual no prueba que nunca se presentara. La mayor meseta posterior al corte fue 0,070 s en debug y 0,172 s en release.

## Método y límites

ScreenCaptureKit capturó solo la ventana de la instancia por PID, a escala 1×, sin cursor, con intervalo solicitado de 1/30 s. El contador y el botón se leyeron por OCR de sus recortes; el OCR del contador y la escritura de datos se hicieron después de cada pasada. AX se usó para navegar, accionar el transporte y verificar Pause, no para sondear el contador durante los 10,60 s. En ese intervalo hubo 295–313 muestras completas por pasada; p95 del trabajo del callback 1,05–1,13 ms (máx. 5,93 ms), con 1,6–14,6 ms de peor demora de entrega según pasada. El mayor hueco entre muestras fue 39–41 ms, salvo 238 ms justo al inicio de debug-3. No se midió el coste de captura del compositor por separado.

Un cambio de lienzo cuenta si al menos 371 píxeles (~0,1 %) cambian ≥4 niveles en algún canal RGB respecto a la captura anterior. Los cambios exactos BGRA también se guardaron: 107–110 en debug, 221–235 en release. La meseta es el tramo observado entre la primera y la última muestra sin un nuevo cambio que cumpla el umbral; no es una medida continua ni excluye cambios pequeños o cuadros entre muestras. Eso distingue el avance del contador (que puede saltar) de los cambios de imagen capturados, sin convertirlos en fps del renderizador. La prueba tampoco mide reloj de audio, tiempo interno de preparación, render ni presentación por separado.

## Comandos y artefactos

Desde la raíz del repo se usó un `CARGO_TARGET_DIR` fuera del árbol, en el directorio persistente de evidencia, con el caché de Skia local (`SKIA_BINARIES_URL=file://…`) y `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer`:

```sh
cargo build --locked --offline --manifest-path apps/viewer/Cargo.toml --bin trazempo-editor
cargo build --locked --offline --manifest-path apps/viewer/Cargo.toml --bin trazempo-editor --release
```

Evidencia: **`/tmp/trazempo-v014-play.IckWaOy1/`**. `build-debug.log` y `build-release.log` registran ambas compilaciones; `final-run.log` y `summary.txt` registran las seis pasadas. En `final/{debug,release}-{1,2,3}/` están `samples.csv` (PTS, entrega y coste del callback), `actions.txt`, `probe.log`, `stream-geometry.txt`, los recortes PPM y referencias 190/191/192, `ocr.tsv`, `derived.csv`, `canvas-sha256.txt` y `canvas-pixel-delta.txt`. `setup/`, `debug-1/`, `release-1/` y `debug-2/` en la raíz son ensayos excluidos: geometría no estabilizada o ventana AX no disponible al relanzar.

Desde ese directorio de evidencia, los comandos del probe y del análisis son:

```sh
swiftc -O -parse-as-library -module-cache-path "$PWD/swift-cache" probe.swift -o probe
python3 -u run.py final      # usá otro nombre de directorio para repetir sin sobrescribir
for d in final/{debug,release}-{1,2,3}; do
  ./probe ocr "$d"/label-*.ppm "$d"/button-*.ppm > "$d/ocr.tsv"
done
python3 analyze.py final
```

Para repetir, cerrá primero la instancia pausada de la medición anterior. El lanzador activa cada ventana por PID con `osascript` y comprueba la geometría antes de reproducir. No se modificó código ni se ejecutó profiling.
