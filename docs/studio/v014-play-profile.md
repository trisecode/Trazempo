# Trazempo v0.14 · Perfil del arranque de Play (T2 / S2)

**S2: la espera programada del dispositivo de audio explica la mayor parte del arranque lento en release.** Al cambiar **solo** la antelación de `Timing::Sequence` de 1,50 a 0,75 s, el primer avance del reloj y el primer envío de imagen se adelantaron unos 0,75 s, con o sin captura y tanto antes del corte como dentro de `welcome`. El lienzo capturado también cambió antes. Queda latencia de despacho y preparación, pero el primer cuadro ya estaba renderizado antes de llamar a `playAtTime:` en las 24 pasadas. No se cambió código de producción.

## Comparación causal

Mismo binario release instrumentado, de `55e5b4b`, en Mac17,3 arm64 / macOS 27.2.1. Copia del [montaje aislado de T1](v014-play-measure.md), 1920×1080 a 24 fps, sin pistas de audio en el proyecto (el transporte igual arranca el reproductor con la mezcla silenciosa). Ventana 1180×782, recorte de lienzo 812×456; cada pasada abrió un proceso nuevo. Tres repeticiones por combinación de inicio (global 190, o global 251 / `welcome` local 59), captura por PID (apagada o encendida) y antelación (1,50 o 0,75 s); se alternó el orden entre rondas. En ambos modos se llamó a `prepareToPlay` y `playAtTime:` y se conservó la espera del reloj hasta el plazo solicitado. No se forzó el reloj ni se saltó el primer render.

Medianas en ms. **Compuerta**: desde `playAtTime:` hasta que el loop observó cumplido el plazo del dispositivo. **Cursor**, **envío** (retorno de `preview.present`, tras entregar la imagen a la capa) y **píxeles** (PTS del primer cambio significativo capturado) se miden desde la entrada a `sequenceControl:` para Play. Las flechas comparan 1,50 → 0,75 s.

| Global | Captura | Compuerta | Cursor | Envío | Píxeles |
|---|---|---:|---:|---:|---:|
| 190 | No | 1500,9 → 750,6 | 1698,1 → 946,5 | 1744,3 → 993,7 | — |
| 190 | Sí | 1500,3 → 750,7 | 1702,5 → 948,7 | 1750,1 → 995,7 | 1814,6 → 1039,9 |
| 251 | No | 1501,0 → 750,5 | 1707,7 → 955,2 | 1755,9 → 1001,5 | — |
| 251 | Sí | 1500,8 → 750,3 | 1714,7 → 959,9 | 1763,5 → 1007,7 | 1773,8 → 1030,9 |

- **Despacho y preparación.** Con 1,50 s, de la solicitud AX a la acción nativa transcurrieron 0,19–0,54 ms; de la acción al despacho del comando, 103–106 ms. De la acción a la llamada de programación pasaron 181–229 ms: incluye refresco del cuadro actual (25–46 ms), preflight (7–14 ms), mezcla silenciosa (<1 ms), espera del primer cuadro en la cola (5–14 ms), preparación del reproductor (31–41 ms) y otros pasos. Algunos se solapan con el worker. La propia llamada a `playAtTime:` tardó 150–294 ms **dentro** de los 1500–1501 ms de compuerta, no además de ellos. Al retornar `audio.resume()` todavía quedaban 1205–1350 ms hasta la apertura de la compuerta. El título «Pause» se asignó a los 357–505 ms desde la acción; ese evento no certifica cuándo apareció en pantalla. El despacho medido es del camino AX, no de un clic físico.
- **Render y envío.** Con 1,50 s, el worker tardó 12–21 ms en el primer cuadro futuro, que quedó listo a los 146–187 ms desde Play. Incluso con 0,75 s quedó listo 783–789 ms antes de que se abriera la compuerta. Tras el primer avance del cursor, pasaron 45–50 ms hasta el primer envío (incluye alcanzar el siguiente límite de cuadro, cercano a 42 ms a 24 fps); el envío propiamente dicho tomó 4–9 ms con la configuración original. Desde 190 se enviaron 191 y luego 192 en las 12 pasadas, separados por 37–41 ms; desde 251 el primer envío fue 252 en las 12. No indica un bloqueo por cargar el corte en este arranque.
- **Presentación observada.** El primer cambio significativo capturado llegó 9–73 ms después del primer envío, considerando ambas antelaciones. Entre captura encendida y apagada, la diferencia de medianas del primer envío fue de 2–8 ms según combinación, frente a 751–756 ms de efecto al reducir la antelación. El p95 del callback por pasada fue de 0,37–0,80 ms; la peor demora de entrega registrada fue 6,83 ms. La captura no explica la espera; esta muestra no permite estimar con precisión el coste que la captura impone al compositor.

## Límites y siguiente paso

Las marcas nativas usan `mach_absolute_time`; el probe usa el reloj host de CoreMedia. ScreenCaptureKit solicita 30 Hz, registra PTS y llegada por separado, y cuenta un cambio cuando al menos 371 píxeles varían ≥4 niveles RGB respecto a la captura completa anterior. El primer cambio observado puede perder cuadros entre muestras: no mide el instante físico de presentación ni confirma que los cuadros enviados 191 y 192 se mostraron ambos. Sin captura solo se observó el envío. Tampoco se midió el sonido de salida ni sincronía audiovisual. T1 partía del «Pause» visible, no de la acción nativa; no comparar esos intervalos directamente. Procesos nuevos no garantizan un dispositivo frío ni cubren otras salidas.

**Cambio mínimo candidato para S3:** reducir únicamente el margen de `Timing::Sequence` en `apps/viewer/src/audio_transport/macos.rs:142`, sin tocar el cursor absoluto, la cancelación de un inicio programado, `Contact`/`Immediate`, la cola, el renderer ni la exportación. **750 ms es una intervención de diagnóstico, no un valor listo para entregar:** en esta matriz `playAtTime:` tardó como máximo 311 ms, pero la nota del código registra 708 ms en frío. Antes de adoptar un margen, comprobar arranque en frío, sonido y sincronía con una pista audible, y Pause antes del plazo. Actualizar `reserve_sequence_lead_at_zero_and_after_seek` para fijar el valor aceptado en cero y tras seek; conservar `preserve_immediate_graph_and_zero_only_contact_start`. Usar el dispositivo falso de `apps/viewer/tests/montage_playback.rs` para fijar que no se presenta otro cuadro mientras el reloj espera y que el avance cruza el corte en el sample correcto. En S4 repetir el flujo nativo y comprobar exportación por separado.

## Evidencia y reproducción

Dentro de `target/v014-play-t2/runs/`, `matrix-20261222-043549-779062/summary.csv` contiene las 24 pasadas. Cada subdirectorio conserva `editor.log` (marcas nativas), `probe.log`, `actions.txt` y, cuando hubo captura, `samples.csv`. `matrix-20261222-043454-649192/` conserva ocho pasadas de puesta a punto excluidas de las cifras. `build.log` registra la compilación de la copia; `diff -qr` confirmó que el montaje copiado era idéntico al de T1 antes y después. El lanzador comprobó Pause estable y cerró por PID sus propias instancias.

Desde la raíz, con la instrumentación y el caché local de Skia en el directorio ignorado:

```sh
SKIA_BINARIES_URL="file://$PWD/target/v014-play-t2/runs/skia.tar.gz" DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer \
  cargo build --release --locked --offline --manifest-path target/v014-play-t2/source/apps/viewer/Cargo.toml --bin trazempo-editor --target-dir target/v014-play-t2/target
swiftc -O -parse-as-library target/v014-play-t2/probe.swift -module-cache-path target/v014-play-t2/swift-cache -o target/v014-play-t2/probe
python3 -Bu target/v014-play-t2/run.py
```
