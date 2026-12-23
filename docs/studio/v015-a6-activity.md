# Trazempo v0.15 · T6/S6 — actividad y cierre de la exportación A6

**La guardia acotada resolvió el timeout caliente de A6 en los ensayos siguientes; no cierra S6.** La salida `−9` de la [intervención anterior](v015-a6-worker-time.md) fue el `SIGKILL` del runner después de esperar 8 + 5 s tras `SIGTERM`. No hubo petición AX de cierre: el manejador de diagnóstico sólo marcaba un flag y el bucle ocioso podía estar esperando en `distantFuture`. El log ya registra ambos `endActivity` y ambos MP4 publicados. No demuestra que `SIGTERM` no despertara el bucle, pero tampoco demuestra un deadlock de teardown. El mismo binario retenido (mismo SHA-256) salió 0 en 0,438 s al pulsar su botón nativo de cierre en reposo, sin señales, en un PID nuevo.

## Control y candidato

Mac17,3/M5, 24 GiB, macOS 27.2.1; release offline del mismo código base, FFmpeg 9.0.2, misma copia verificada de 11 archivos A6 (1920×1080, 24 fps, 1.440 cuadros), sin Play ni reapertura. Un PID por fila. «Frío» es la primera exportación del proceso, no un vaciado de caché del sistema. «Caliente» es su repetición inmediata. Ensayos en serie; no se lanzaron otras cargas temporizadas. El reloj uptime va de la petición AX a la observación del fichero (sondeo cada 200 ms), no al instante exacto del rename. El shim sólo registra el padre y el PID, luego hace `exec` de FFmpeg con su progreso a disco; en las ventanas temporizadas no se sondearon AX, procesos, stacks, prioridades ni cuadros. Las comprobaciones de salida se hicieron después de publicar o al alcanzar el corte.

| Release | PID | Frío (B ≤53 s) | Caliente (B ≤45 s) | Nueva tras cancelar | Cierre nativo |
|---|---:|---:|---:|---:|---|
| Sin actividad | 81517 | 30,497 s | No publicó a 125 s; AX vio 413 cuadros enviados | — | Activo al corte, salida 0 |
| Candidato con recibos discretos | 83161 | 29,299 s | 30,738 s | 31,262 s | Activo, salida 0 en 0,055 s |
| Candidato sin recibos internos | 83488 | 29,296 s | 30,589 s | 40,738 s | Ocioso, salida 0 en 0,099 s |

- **Cancelación y preservación:** FFmpeg tenía PID hijo verificado y había reportado 12/11 cuadros respectivamente al pedir cancelar. AX mostró `Export stopped: Export canceled` en 0,578/0,467 s desde la orden del runner. No quedó el PID del encoder, directorio temporal ni destino nuevo. Sin reabrir se publicó en el siguiente hermano libre. El cierre activo del candidato con recibos se pidió después de que otro FFmpeg reportase 13 cuadros: `windowWillClose` → inicio de `drop(Transport)` → fin de actividad → fin de `drop(Transport)`; encoder recolectado y sin publicación ni stage. Las tres salidas previas de cada candidato quedaron intactas; `ffprobe -count_frames` y SHA-256 confirmaron 1.440 cuadros, vídeo/audio de 60 s y bytes idénticos al A6 frío retenido. Los archivos fuente también conservaron sus hashes. No se contó ninguna salida forzada como pase.
- **Cambio de producción:** una guardia `NSProcessInfo` por worker de exportación del montaje, desde antes del preflight hasta que salen encoder, renderer y stage. `Drop` termina el token en el mismo hilo, tanto al publicar como al fallar, cancelar o cerrar la ventana. Usa `UserInitiatedAllowingIdleSystemSleep` sin las banderas que inhiben terminación. No hay cambios de energía o QoS globales, ni en la UI, argumentos del encoder, política de publicación o límites de espera. El candidato sin recibos internos no incluye los logs de ventana o actividad de la copia diagnóstica.
- **Prueba:** RED en copia limpia con el test de ciclo de vida (faltaron los pares de inicio/fin); GREEN con la guardia. La prueba recorre los caminos públicos de éxito, errores de preflight y encoder, cancelación y `Drop`, y comprueba que los recibos nativos cierran por grupo antes de que retorne el caso. La suite `montage_movie` completa en release offline pasó 10/10, incluidas las comprobaciones existentes de destino ocupado, fotogramas/audio, errores, cancelación y recuperación.

## Recibos y límites

`target/v015-a6-activity/` (ignorado): `run.py`, `close.swift`, `idle-historical.log`, `control.log` (corte intencional, runner 1; cierre nativo 0), `candidate-{active,clean}.log` (0), sus directorios con `ax.log`, `editor.log`, `encoders`, `*.progress` y `ffprobe.json`, y `red.log` (101) / `green.log` (0). Las publicaciones medidas del candidato respetan el presupuesto local A6; dos series no establecen fiabilidad ni identifican App Nap de forma concluyente. No se probó reposo/batería ni se repitió el corto largo completo.

- **E3 — fidelidad:** se mantiene el pase anterior del corto; los seis MP4 A6 comprobados no cambiaron respecto al control retenido.
- **E4 — rendimiento:** mejora observada en A6, no declaración de pase general. Siguen abiertos el arranque frío y la cadencia/retenciones en el corto; B no cambia.
- **P2 — flujo largo:** se mantiene el pase anterior para el flujo ensayado; los nuevos recibos prueban cancelación, recuperación y cierre en A6, no una repetición completa del flujo largo.
