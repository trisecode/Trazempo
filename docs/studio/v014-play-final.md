# Trazempo v0.14 · Verificación nativa final de Play (T4 / S4)

**Veredicto: S4 conforme para el montaje A6 silencioso en este equipo.** En `dacfadb1e319b05021f3d0ffd51b55cad03171ae` no se reprodujo el bloqueo debug de 1,45–3,13 s posterior al corte de [`2afece2`](v014-play-verify.md). Debug recuperó la cadencia del pre-fix en el mismo tramo con movimiento; release conservó la suya. Se verificaron Pause, los pasos en ambos sentidos, el corte y la reapertura de la copia con el agarre corregido.

Se recompilaron debug y release del candidato con `cargo build --locked --offline --manifest-path apps/viewer/Cargo.toml --bin trazempo-editor` (y `--release`), con el caché local de Skia. Tres procesos nuevos por perfil, desde global 190, sobre copias intactas del A6 previo. Misma Mac17,3 arm64, macOS 27.2.1, pantalla 1920×1080 a 75 Hz, ventana 1180×782 en (−1550, 147) y recorte de lienzo 812×456 a 1×. AX por PID y ScreenCaptureKit funcionaron sin errores de disponibilidad ni de permisos en las seis pasadas; no se necesitó la vía alternativa ni se usó evidencia headless.

## Reproducción

Misma métrica de [T4 anterior](v014-play-verify.md): 10,60 s desde el primer «Pause» visible; arranque medido aparte, desde la solicitud AX de Play hasta el primer cambio de lienzo. Un cambio requiere ≥371 píxeles con delta ≥4 en algún canal RGB. La meseta es el tramo **muestreado** sin otro cambio que supere ese umbral. Se obtuvieron 304–308 muestras completas por pasada a ~30 Hz; hueco máximo 42 ms.

| Pasada | Play→lienzo (s) | Global final (avance) | Cambios contador / lienzo | Lienzo/s tras corte | Mayor meseta poscorte (s; globales) |
|---|---:|---:|---:|---:|---:|
| Debug 1 | 0,748 | 441 (+251) | 127 / 121 | 11,58 | 0,452 (421–431) |
| Debug 2 | 0,749 | 442 (+252) | 128 / 123 | 11,72 | 0,386 (422–430) |
| Debug 3 | 0,738 | 442 (+252) | 129 / 124 | 11,86 | 0,384 (422–430) |
| Release 1 | 0,250 | 444 (+254) | 254 / 242 | 22,95 | 0,415 (421–431) |
| Release 2 | 0,259 | 444 (+254) | 254 / 242 | 22,96 | 0,450 (421–431) |
| Release 3 | 0,260 | 444 (+254) | 254 / 243 | 22,99 | 0,406 (421–431) |

- **Mismo tramo móvil de `welcome`**, desde el primer global capturado ≥192 hasta el último ≤390: debug dio **11,97–12,27 cambios/s** y **71–73 ms** de meseta máxima por pasada. `2f54637` dio 11,71–11,76/s y 71–74 ms; `2afece2`, 4,79–9,69/s y 1,45–3,13 s. Release dio **23,81–23,90/s** y **36–72 ms**, frente a 23,88–23,93/s y 36–38 ms en el pre-fix y 23,84–23,91/s y 38–67 ms en `2afece2`. El máximo de 72 ms del primer release abarcó 192–193, con el siguiente cambio de lienzo en 194; no es comparable al bloqueo anterior de debug.
- **Meseta más larga en la ventana completa:** en las seis pasadas el contador siguió avanzando dentro de la pose casi estática que precede al segundo corte. Pisando globales 419–433 en release, cada imagen fue idéntica a las dos revisiones previas: de 421→422 a 430→431 cambiaron 0–139 píxeles con delta ≥4; en 431→432 cambiaron 368 815. Esta pose no es la detención del contador y del lienzo observada antes en el tramo móvil de debug.
- **Arranque:** 0,738–0,749 s en debug y 0,250–0,260 s en release. `2afece2` había dado 0,757–0,790 s y 0,244–0,275 s, frente a 2,530–2,541 s y 1,792–1,801 s del pre-fix. Son primeros Play de procesos nuevos ya abiertos y preparados en pausa, no arranques en frío.

## Corte, Pause y copia guardada

- **Corte:** en las seis pasadas se muestreó `arrival` local 191 → `welcome` local 0, y el lienzo en global 192 coincidió exactamente con su referencia pausada. En debug 3 ya se veía esa misma imagen una muestra (35 ms) antes de que el contador cambiara a 192; una muestra anterior aún mostraba el 191 correcto. No se acredita sincronía exacta entre el contador y el lienzo. En release, los botones hicieron **190→191→192→191→192** en pausa; cada imagen repetida fue idéntica y el corte cambió 331 668 píxeles RGB exactos.
- **Pause:** «Play» reapareció 184–214 ms tras la solicitud en debug y 111–137 ms en release. AX confirmó el global estable tras 450 ms; el contador y el lienzo capturados también permanecieron estables tras la confirmación durante 382–460 ms según la pasada.
- **Agarre:** en release se adoptó `shot02-edited` para `welcome` con «Replace Source», se guardó con «Save Copy» y se reabrió en otro proceso. Solo cambió esa referencia del manifiesto; las fuentes guardadas coincidieron con sus originales. En locales **38 / 39 / 59 / 79 / 80**, el original y el adoptado difirieron en **0 / 154 / 152 / 140 / 0** píxeles exactos y la reapertura conservó las cinco imágenes, consistente con [39, 80). No se recreó la corrección ni se tocó la copia de entrada original.

Registros en `target/v014-play-final/`: `build-*.log`, `binaries.sha256`, `matrix-{1,2}/`, `candidate.csv`, `moving-comparison.csv` y `flow-1/`. No se revalidó audio, exportación ni otros montajes. S5 (validación con artista sin guía) sigue fuera de esta prueba.
