# Trazempo v0.15 · T6/S6 — último diagnóstico de Play completo

**El par completo con sondas pasó las puertas visibles observadas, pero E4 no se aprueba.** Esta vez sí se conservó todo el estado acumulado desde el cuadro 0. No reaparecieron los fallos históricos de `load`, `quay`, `tiller`, `narrows` ni de arranque. No hay un cuello reproducido que justifique otro parche de Play. **B sigue vigente**: mantener el cierre bloqueado por E4 salvo disposición explícita del responsable sobre las excepciones pendientes. No sustituir las corridas fallidas por este par.

## Un par, sin atajos

PID **94634**: primer Play en proceso nuevo desde 0 y un Play caliente en el mismo PID, sin reabrir ni editar. Para el caliente se volvió de EOF a 0 en pausa, como en el sondeo largo anterior; no hubo seeks ni pausas en ninguno de los dos recorridos. Los dos llegaron a EOF nativo (global 5759 y cursor exclusivo **11.520.000** a 48 kHz); petición → EOF observado por AX **240,749 / 240,835 s**. Cierre por botón nativo, salida 0. Sin cargas paralelas lanzadas salvo los observadores de la medición. No se purgaron cachés del SO ni se controló el estado del dispositivo.

Release nativo offline del archivo Git **`52a191d`** (misma fuente ejecutable que `73156c2`), con marcas sólo en la copia scratch. Mac17,3/M5, 24 GiB, macOS 27.2.1; corto congelado 1920×1080/24, 5.760 cuadros, 51 archivos verificados antes y después. Misma captura ScreenCaptureKit del PID: 1920×1080 a 75 Hz, ventana 1180×782, lienzo 812×456, solicitud 30 Hz sin audio de captura. Las aperturas y finales de las dos pasadas igualan los hashes de los stills retenidos; no es una nueva comprobación de fidelidad de todo el corto.

Mismo reloj uptime para AX, PTS/llegada y etapas nativas. Las marcas gruesas de raster, cola, entrega y contador cubren todo el Play; el sondeo detallado de poll/cursor se limita al arranque y a las zonas prefijadas con margen de prefetch (0–48, 2880–3072, 3840–4632, 5040–5232). Cuatro buffers acotados, **cero registros descartados**; sin escrituras de la traza nativa hasta detener Play. La lectura del cursor es la que ya usa el editor, derivada de `AVAudioPlayer` (posición de medios a 48 kHz), no una medición de salida acústica ni un reloj independiente del dispositivo. CPU es por hilo; pared menos CPU no identifica la espera. `present` registra entrega de la superficie a la capa, no commit del compositor ni píxel físico. El coste de observar no queda aislado en este par.

## E4 · Visibilidad, entrega y reloj

Umbral y ventanas de B intactos: ≥371 píxeles con delta ≥4 en algún canal RGB, 14 ventanas móviles fijas de seis segundos (mínimo 22/s frío y 23/s caliente; excluidos `dark`/`home` por referencia). Se puntúa con alineación histórica por AX, sin puntuar una ventana con hueco completo que se solape >100 ms; para localizar etapas se usan también cruces interpolados del cursor nativo, con brackets de 1,16–1,32 ms en los cuatro tramos. La diferencia entre cambios observados y entregas **no** es un conteo de drops.

| Medida | Frío | Caliente |
|---|---:|---:|
| Petición → primer cambio de lienzo, también significativo (B ≤750/550 ms) | 410,1 ms | 500,5 ms |
| Ventanas móviles cubiertas y dentro de B | 14/14 | 14/14 |
| Cadencia mínima / máximo intervalo entre cambios en esas ventanas | 23,67/s · 79,5 ms | 23,83/s · 73,2 ms |
| Entregas internas / actualizaciones de contador (sin contar apertura 0) | 5759/5759 | 5759/5759 |
| Muestras completas / cambios observados de contador | 6707 / 5754 | 6397 / 5752 |
| RSS editor: pico / medianas 15–30 y 90–105 s (MiB) | 337,6 / 246,2 → 223,9 | 328,8 / 239,0 → 238,5 |

| Tramo (exposiciones [inicio, fin)) | Entregas nativas por pasada | Cambios de lienzo / contador, frío → caliente | Mayor hueco entre completas / mayor hold de ambos bytes, frío → caliente |
|---|---:|---:|---:|
| `load` [2904,3048) | 144/144 | 143/143 → 143/143 | 43,0/37,0 → 68,8/36,0 ms |
| `quay` [5064,5208) | 144/144 | 143/144 → 144/144 | 69,6/37,9 → 69,0/35,7 ms |
| `tiller` [3864,4296), plano entero | 432/432 | 432/432 → 432/432 | 54,0/43,1 → 70,9/38,5 ms |
| `narrows` [4296,4608), plano entero | 312/312 | 312/312 → 312/312 | 53,9/38,7 → 70,0/35,8 ms |

Segunda tabla alineada por cursor. Por la alineación histórica AX, `quay` caliente cuenta **143/143** (23,83/s), en vez de 144/144; las dos lecturas superan B. No se reprodujo el 15,83/s caliente anterior. En `load` caliente, dentro del intervalo del hold histórico de 172,8 ms, el mayor hueco nuevo entre muestras completas fue **68,8 ms** (122,3826–122,4514 s): hubo un callback no completo, dos entregas (2938 y 2939) y AX avanzó 2936→2941 alrededor del hueco. Es submuestreo, no una retención de esos 68,8 ms. No reaparecieron los holds fríos de 879,6/213,1 ms en `tiller`/`narrows`. Los mayores huecos de toda la captura (~347/349 ms) enmarcan el EOF, sobre el último cuadro ya entregado; no se suman a un hold en movimiento.

- **Worker/cola:** el worker rasterizó 5759 cuadros en cada pasada, CPU total 17,90/17,43 s. P95 pared/CPU del raster 4,83/4,59 y 4,23/4,12 ms; los máximos de pared (32,1/30,8 ms) usaron 1,81/1,79 ms de CPU. En los cuatro tramos, ninguna selección pidió un cuadro sin tenerlo; mínima ventaja de envío a extracción **476,1/440,7 ms**. Es tiempo en cola estimado por las dos marcas, no ocupación instantánea. El mayor intervalo entre entregas dentro de esos tramos (56,1 ms en `load` frío, 3024→3025) tuvo 8,8 ms de CPU principal y el cuadro llevaba 511 ms listo antes de extraerlo. El mayor intervalo entre lecturas del cursor en los mismos tramos fue 26,3 ms frío (+1.264 muestras) y 19,6 ms caliente (+940); no se observó un cursor congelado durante sondeo continuado. No se identifica un fallo de raster, de prefetch ni de audio durante estos tramos.
- **Arranque:** entrada al comando a 103,0/103,6 ms de la solicitud; primer avance del cursor a 343,8/439,0 ms y primera entrega (cuadro 1) a 387,9/486,3 ms. Mix + transporte **62,0/57,5 ms**; `prepareToPlay` 48,8/6,2 ms. `AVAudioPlayer.play` fue la mayor fase interna: **88,7/232,9 ms** de pared con **3,8/1,8 ms** de CPU principal. Es una espera localizada dentro de la llamada, no un incumplimiento de B en este par ni una explicación del frío histórico de 2.953,5 ms sin marcas. Tampoco elimina el frío marcado de 790,8 ms ni prueba una causa de dispositivo o planificación. No se propone trasladar la llamada, cambiar el reloj o ampliar la cola: estas medidas no demuestran que ello corrija un caso que exceda B.

## Disposición local del candidato

| Puerta | Resultado y alcance |
|---|---|
| **E3 · fidelidad** | **Pasa para las dos publicaciones nativas comprobadas del corto congelado**: [recibos previos](v015-final.md), 5.760 cuadros y 39 señales cotejadas. El [control A6 posterior al arreglo](v015-a6-activity.md) mantuvo MP4 idénticos al frío retenido. No se reexportó ni se redecodificó nada en este diagnóstico. |
| **E4 · rendimiento** | **No pasa como puerta del candidato.** La guardia de actividad acotada al worker de exportación resolvió los timeouts calientes observados en el control A6 (candidato instrumentado y limpio: 30,738 y 30,589 s calientes, B ≤45 s; dos series, no garantía de fiabilidad). El nuevo par de Play no explica los incumplimientos históricos de arranque, cadencia y holds ni la cobertura que faltaba. Sin parche de Play demostrado: queda disposición del responsable, no más parches especulativos ni cambio de umbral. |
| **P2 · flujo largo** | **Pasa para el flujo ensayado** de navegación, cancelación, reapertura, recuperación y preservación de salidas [ya verificado](v015-final.md). Los recibos del arreglo añaden cancelación, recuperación y cierre en A6. Este par aporta EOF dos veces y cierre normal, no una nueva prueba del flujo completo. |

## Recibos

`target/v015-long-trace/` (ignorado): `build.py`, `trace.rs`, `run.py`, `analyze.py`, `build.log`, `setup.log`, `pair.log`, `analysis.log`, `verify.log` y `status.tsv` (cinco etapas con salida 0). Release marcado SHA-256 `f4821d700b6bd71b22a2d65c960915ff370de8bb67d9773d5d1e93e5f23d3016`. `pair/` conserva los buffers `native-{main,worker}.tsv`, `first/` y `repeat/` con acciones AX, PTS/llegada, deltas de píxeles, geometría, RSS y stills, más el cierre y los sondeos de apertura. `check-0.log` salió 1 antes de que existiera la ventana; `check-1.log` salió 0 antes de Play. No fue un intento de reproducción. Ambos probes y el editor salieron 0. No se repitió A6, no se modificó producción ni se publicó nada.

## Decisión de cierre

El responsable eligió «Cerrar v0.15 con excepción documentada». E3 y el recorrido P2 probado quedan aprobados; E4 queda como excepción aceptada, no como cumplimiento de B. Las dos últimas pasadas completas cumplieron las 14 ventanas cada una, pero no explican el arranque histórico de 2,95 s, los 15,83 cambios/s en `quay` ni la pausa de 173 ms en `load`. Conservar las trazas para investigar si reaparece. Este cierre no publica una versión.
