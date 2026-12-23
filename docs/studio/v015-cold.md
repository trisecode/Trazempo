# Trazempo v0.15 · T6/S6 — arranque frío y Play completo

**B sigue sin cumplirse.** El candidato de inicio directo pasó el arranque de este par completo, pero la cadencia visible caliente no pasó y faltó cobertura en diez ventanas. Los nuevos ensayos no explican ni revocan los arranques fríos de **2.953,5 ms** (candidato) y **790,8 ms** (marcado) de [inicio directo](v015-start-fix.md). No se cambió producción ni el presupuesto.

## E4 · Arranque: qué bloqueó y qué no sabemos

Mac17,3/M5, 24 GiB, macOS 27.2.1. Base `e7e93e4` con el cambio local de inicio directo de secuencia. Para el diagnóstico se usó el release marcado ya retenido en `target/v015-start/cargo/`; para el recorrido y A6, el candidato sin marcas de `apps/viewer/target/release/`. Ambos se cotejaron con las huellas anteriores. Copias de 51 archivos del corto congelado y 11 de A6 idénticas al manifiesto antes/después. Frío = primer Play del PID, no SO, disco ni dispositivo recién iniciados; caliente = segundo Play en el mismo PID, sin reabrir ni editar. No hubo otros trabajos de medición en paralelo.

Tres parejas captura on/off **por posición** (0 y seek a 5580), 12 PID nuevos, un solo Play cada uno. Se intercalaron posiciones y condiciones (`on/off/off/on`, `off/on/on/off`, `on/off/off/on`), pero dentro de cada posición quedó el mismo orden en las tres parejas: on primero en 0, off primero en 5580. No se puede separar efecto de orden de efecto de captura. On = ScreenCaptureKit de ventana y audio digital de ese PID, sin OCR de arranque ni escrituras de imágenes durante la ventana medida; off = sin stream. Ambos usan el mismo camino AX, seek y espera pausada de 650 ms. Se midieron despacho AX, entrada del comando, preparación, llamada síncrona, primer avance del cursor y primera entrega, con el mismo reloj uptime.

| Pareja / inicio (on / off, ms) | `prepareToPlay` | `play` | Orden → primera entrega | Orden → primer cambio visible (on) |
|---|---:|---:|---:|---:|
| 1 / 0 | 40,9 / 42,4 | 25,7 / 34,6 | 352,2 / 387,0 | 371,4 |
| 2 / 0 | 52,3 / 39,7 | 24,5 / 25,4 | 376,0 / 358,7 | 406,3 |
| 3 / 0 | 43,7 / 42,9 | 31,5 / 26,3 | 366,7 / 386,8 | 370,6 |
| 1 / 5580 | 42,7 / 36,0 | 23,2 / 25,8 | 359,4 / 335,0 | 392,6 (bytes) |
| 2 / 5580 | 43,9 / 49,5 | 24,7 / 27,2 | 356,6 / 415,5 | 383,5 (bytes) |
| 3 / 5580 | 35,5 / 41,8 | 24,5 / 27,2 | 347,0 / 343,1 | 374,6 (bytes) |

AXPress comenzó a 0,7–2,2 ms de la petición, tardó 102,0–104,1 ms y el comando entró a 104,5–107,7 ms. Mix + construcción del transporte: 57,9–115,1 ms, todas lecturas **frías**; preflight 9,2–14,5 ms, espera de `prime` ≤2,3 ms, inicialización nativa ≤3,9 ms. El primer cursor avanzó a 290,8–370,0 ms. En el seek tardío el primer delta fue 192 píxeles, por debajo de 371; esos tres tiempos de bytes no puntúan B visual. Off no mide primer píxel. Los huecos completos on hasta el cambio observado no superaron 39,6 ms.

La salida **por defecto** que Core Audio reportó antes y después fue siempre Bluetooth (`blue`), 16 kHz nominales, búfer 320 cuadros (20 ms), latencia declarada 160 cuadros (10 ms), offset de seguridad 0 y dispositivo ya activo (`running=1`). Son propiedades nominales y observaciones puntuales, no medición de la cola Bluetooth, del dispositivo efectivo de este proceso ni del instante de salida física. No se cambió la ruta. El vigilante sólo podía muestrear el PID lanzado si `prepareToPlay` o `play` seguían abiertos tras 350 ms; **no se disparó ninguna muestra** (máximos 52,3 y 34,6 ms). No hay pila con la cual distinguir espera de AVFAudio, servicio/ruta o planificación del hilo. Tampoco se conoce la ruta de los extremos históricos.

**Decisión:** no se justifica parche scratch de backend. Las colas marcadas anteriores (480,2/933,0 ms) sí estaban dentro de `play`, no en AX ni en el mix, pero la nueva serie no reproduce la demora ni constata un coste evitable del editor dentro de esa llamada. La espera síncrona del editor está acoplada al reloj de audio: ejecutarla en otro hilo podría liberar la interfaz, no adelanta por sí sola el primer cuadro. La latencia de arranque de ruta/servicio no puede darse por explicada ni por irreducible en otras rutas con estos datos. La limitación actual es que el candidato depende del retorno de una llamada nativa sin cota demostrada; no sumar nuevos intentos para reinterpretar el extremo, cambiar de reloj, precalentar en secreto ni relajar B. Si se autoriza otro experimento causal, necesitaría orden contrabalanceado, ruta verificada y evidencia contemporánea de la llamada lenta, no sólo otro arranque corto.

## E4 · Recorrido completo y control

Un par de 5.760 cuadros, 1080p/24, desde 0 hasta EOF automático, con el probe y el resumen de [T3](v015-measure.md): pantalla 1920×1080/75 Hz, ventana 1180×782, recorte 812×456, captura solicitada a 30 Hz. Igual umbral (≥371 píxeles con delta RGB ≥4), ventanas por plano [4,10) s con referencia móvil y cobertura >100 ms tratada como en T3. Alineación por AX, no por audio; RSS muestreado, no memoria de GPU/WindowServer. Primer y último lienzo coinciden entre pasadas y difieren entre sí.

| Play completo | Petición → primer cambio / EOF | Muestras completas / cambios de contador | Mín. móvil / peor intervalo cubierto | Pico RSS; mediana 15–30 → 90–105 s |
|---|---|---:|---|---|
| Frío | 343,5 ms / 240,454 s | 6.852 / 5.710 | 23,67/s; 82,0 ms (`release`) | 328,8 MiB; 238,2 → 222,4 MiB |
| Caliente | 318,3 ms / 240,534 s | 5.432 / 4.691 | **15,83/s (`quay`)**; 123,0 ms | 318,6 MiB; 231,2 → 221,9 MiB |

- **Frío:** las 14 ventanas elegibles puntúan, pasan ≥22/s y ≤170 ms. En los planos enteros `tiller` y `narrows`, las mayores retenciones de lienzo + contador bajo captura completa continua fueron 36,7 y 37,0 ms, sin huecos >100 ms en esos planos. No se repitieron los 879,6/213,1 ms confirmados en T3 en esta pasada. Un par no demuestra corrección.
- **Caliente:** fallan `watch` (21,83/s), `ratchet` (22,50/s) y `quay` (15,83/s) entre cuatro ventanas puntuables (B ≥23/s). Diez sin cobertura suficiente: `answer`, `teeth`, `break`, `mirror`, `mooring`, `load`, `release`, `path`, `tiller`, `narrows`. No se vio retención equivalente en las muestras continuas de los dos últimos (máximos 36,3/36,0 ms), pero sus huecos de hasta 1.458/1.625 ms impiden descartarla. En `path` faltaron 1.746,5 ms de captura con AX avanzando ~5 cuadros por lectura: no es un bloqueo de 1.746,5 ms del editor. En `load` sí se repitieron lienzo **y** contador durante **172,8 ms** (122,380–122,553 s, 5/5 exposiciones móviles esperadas, fuera del límite caliente 125 ms). AX en torno a esa retención avanzó de 2936 a 2942; el sondeo no permite separar la entrega del editor, la composición y la captura. Se conserva como retención visible, aunque la ventana completa `load` no puntúa. No se deducen drops exactos de los cambios no observados.
- Los dos arranques de este par pasan 750/550 ms; sin señal de subida de RSS >256 MiB. El control A6 con el probe original de T1, seek a 190 y tramo 192–390, dio 275,6/276,8 ms, 23,73/23,51 cambios/s y mesetas móviles 39,4/67,3 ms; corte 191→192 con imagen igual a la referencia pausada. A6 pasa esas puertas, no se midió el minuto completo ni exportación. No se repitieron etapas offline ni preparación de audio caliente en este lote: los fallos calientes de T3 sí se corrigieron en el [ensayo previo de preparación WAV](v015-preparation-fix.md) (32,6–34,2 ms caliente), pero el dato frío de arriba no es una nueva medida caliente. Sigue pendiente también la exportación A6 de 125 s de T1.

## E3 · Fidelidad; P2 · Flujo largo

**E3:** desde 0 los tres ensayos on detectaron los bloques digitales de título a 297,4–316,7 ms de la petición y viento exactamente 6.000 ms después; desde 5580 se observó el primer bloque de `home-morning` a 785,9–810,9 ms, entre 1,1 y 15,7 ms antes de la estimación por cursor +500 ms (resolución de bloque 20 ms). Sólo se guardaron pico/RMS y tiempos digitales, sin PCM ni micrófono. No prueba salida acústica ni sincronía exacta; el Play de 240 s no capturó audio ni volvió a validar la fidelidad del MP4 de [T5](v015-fidelity.md).

**P2:** ambos recorridos alcanzaron EOF y el PID cerró normalmente; las tres parejas desde 5580 verificaron seek y el final en seis procesos. No se repitieron las pruebas de navegación exhaustiva, cancelación, reapertura, recuperación o exportación de T4. No se cierra S6.

## Recibos

`target/v015-cold/status.tsv` conserva los códigos. `paired.log` confirma 12/12 ensayos; `p*/` contiene marcas del PID, acciones, ruta, AX, resúmenes digitales sólo on y el recibo de pila no disparada. `play-1/` y `playback-1/` contienen los pares del corto y A6. `summary-full.log`, `summary-a6.log`, `summary-short-2.log` y `summary-holds-2.log` reúnen las métricas. `summary-short.log` conserva el primer análisis fallido (`StopIteration` al exigir delta ≥371 en seek 5580); se corrigió sólo el análisis, sin repetir Play. `swift-build.log` conserva el aviso de activación de AppKit; compilación correcta. `run.sh` guarda fases, comandos y resultados; no reutilizar nombres de recibos para una corrida nueva. `fixture-after.log` y `binary-after.log` confirman entradas y ejecutables intactos.
