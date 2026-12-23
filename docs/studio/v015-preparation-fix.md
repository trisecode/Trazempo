# Trazempo v0.15 · S6 — verificación WAV en proceso (T6, primera corrección)

En macOS se verifica SHA-256 con `CC_SHA256` de CommonCrypto en vez de lanzar `/usr/bin/shasum` por WAV. La llamada recibe el mismo buffer completo, después de validar ruta, longitud y cabecera y antes de decodificar PCM. Se comprueba la conversión a `CC_LONG` de 32 bits; el límite vigente de 128 MiB no cambia. Se conserva la comparación con el hash hexadecimal del manifiesto, incluso para pistas mudas. Fuera de macOS se conserva el verificador anterior, incluidos sus errores; no se ejecutó en otra plataforma.

## E4 · Preparación release, sin iniciar reproducción

Base `4262b61f20728710ff0475c563af95b3ae4b4688` y candidata en árboles y destinos Cargo separados, con el mismo auxiliar, Rust/Cargo 1.100.1 y Skia local, en Mac17,3/M5, 24 GiB, macOS 27.2.1. Se validaron antes y después los 50 archivos del corto más su lock (1080p/24, 5.760 cuadros, 32 WAV/39 señales) y los 11 archivos del A6 silencioso (1080p/24, 1.440 cuadros) contra sus manifiestos. Tres pares seriales por variante y proyecto; orden base/candidata alternado. Frío = primera preparación en un proceso nuevo ya abierto, después del preflight visual; caliente = segunda en el mismo PID, sin reabrir ni editar. No se purgó la caché del SO. El tiempo es `Sequence::audio_mix` + `AudioTransport::for_sequence`; apertura y preflight quedan fuera. No se llama a Play ni se mide el dispositivo en salida.

| Proyecto / variante | Frío (ms), tres pares en orden | Caliente (ms), tres pares en orden |
|---|---:|---:|
| Corto / base | 347,883 / 322,512 / 326,577 | 308,981 / 324,027 / 323,233 |
| Corto / candidata | 45,937 / 36,435 / 36,841 | 32,556 / 34,227 / 33,858 |
| A6 / base | 0,044625 / 0,050584 / 0,050833 | 0,051209 / 0,056125 / 0,044124 |
| A6 / candidata | 0,040208 / 0,041583 / 0,045042 | 0,047833 / 0,052542 / 0,044583 |

El corto pasa la puerta **500/250 ms** de [B](v015-baseline.md) en los tres pares de la candidata; la base vuelve a fallar las tres pasadas calientes. A6 quedó por debajo de 0,06 ms en ambas variantes, sin decodificar WAV ni construir salida audible: esas diferencias submilisegundo no prueban mejora. No se repitieron arranque visible, cadencia, holds, uso de memoria ni exportación larga. Sigue vigente el diagnóstico del adelanto de 1.500 ms; esta unidad no cambia reloj, scheduling ni holds.

## E3 · Paridad de audio, no revalidación de la publicación larga

- **RED/GREEN:** la prueba pública instala en un hijo aislado un sandbox que deniega fork/exec y comprueba la denegación de `/usr/bin/shasum`. Con la base, el WAV válido fue rechazado (`PermissionDenied`, cargo 101). Con la candidata la prueba pasa: PCM, duración y estadísticas exactos para WAV válidos; alterar un byte en la pista muda devuelve exactamente `prepared audio 'muted': SHA-256 mismatch`, sin entregar mezclador ni modificar archivos. No hay umbrales de tiempo en pruebas unitarias. Pasaron 20 pruebas enfocadas de pose, incluidas edición, preflight y secuencia.
- **Diferencial release:** `mix_pcm` arroja el mismo código, stdout y stderr en los ocho casos. El caso válido coincide con el PCM y estadísticas esperados; siete rechazos (payload audible y mudo, truncado, longitud excesiva, cabecera inválida con huella correcta, ausente, enlace) salen con 1, sin salida PCM parcial y con archivos intactos. Las importaciones de los binarios confirman `CC_SHA256` sólo en la candidata.
- **Corto congelado:** WAV de transporte idéntico (46.080.044 bytes) y ambas decodificaciones FFmpeg coinciden byte por byte con el máster PCM congelado (46.080.000 bytes; 11.520.000 muestras estéreo a 48 kHz, pico 8.190, ganancia 1). Pasaron 19 pruebas existentes de transporte y exportación, incluida paridad WAV/AAC del fixture, preservación de salidas previas y ausencia de publicación o restos ante errores. No se publicaron nuevos MP4 del corto/A6; la fidelidad del MP4 largo sigue respaldada por [T5](v015-fidelity.md) sobre la versión anterior.

## P2 · Flujo largo y decisión

Se cierra sólo la corrección de preparación WAV. No se repitió el recorrido de navegación, cancelación y recuperación de T4, ni se reensayó el timeout de exportación de A6. No equivale a cerrar P2, E4 completo, E3 del MP4 candidato ni S6.

## Evidencia local

`target/v015-preparation/` (ignorado por Git) conserva el runner `verify.sh`, el auxiliar `prep.rs`, los scripts Python, `prep.csv` (24 pasadas), `measure.log` y salidas por PID, `environment.txt`, `candidate.sha256`, logs de compilación, huellas e importaciones de binarios, PCM/WAV y `export-regression.log`. `tdd.txt` registra el resultado de RED/GREEN. El diferencial válido está en `differential.X2ZB2y/`: no se usa el primer resultado (Cargo reutilizó el mismo binario al compartir destino), ni el segundo intento (patrón de símbolo incorrecto); el runner final separa los destinos y exige comprobar la importación. Los scripts usan sólo las copias congeladas y las dependencias offline ya preparadas para el diagnóstico. Para repetir sin sobrescribir mediciones, usar otra raíz local de evidencia y adaptar `d` en `verify.sh`; ejecutar `setup`, `differential`, `export-regression` y `measure` en ese orden, en serie.
