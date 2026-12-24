# Trazempo v0.14 · Play silencioso después del corte (T4a/T4b)

La [verificación nativa de T4](v014-play-verify.md) observó pausas de 1,45–3,13 s después del corte en las tres pasadas debug de `cf1451f`. Para distinguir la entrega de cuadros de la presentación, T4a comparó dos políticas de la cola en una copia instrumentada del mismo candidato. Ambas usaron el montaje A6 silencioso, desde el global 190, con 10,60 s de sondeo tras el arranque. Las trazas separan preparación, reloj, render y decisión de cola.

| Política experimental | Cuadros devueltos por `poll` | Mayor hueco de entrega |
|---|---:|---:|
| Solo el cuadro exacto | 52 | 7,955 s |
| Último cuadro listo no futuro si falta el exacto | 251 | 0,173 s |

La primera pasada descartó 121 cuadros ya renderizados porque el reloj los había adelantado. Pedir al worker que alcance el reloj no basta: si termina justo después del vencimiento del cuadro solicitado, la política exacta puede descartar trabajo útil repetidamente. El A/B muestra ese mecanismo sin AppKit. Los registros están en `target/v014-play-debug/headless-{base,latest}.log`.

**Límite:** un cuadro devuelto no equivale a un cambio visible, y el hueco incluye los extremos de la ventana de sondeo. Es un par instrumentado de un montaje, no una medición del compositor, una distribución de rendimiento ni un resultado del binario corregido. El experimento tampoco aplicaba todas las restricciones de la corrección de producción.

## Corrección y comprobación

- En una mezcla completamente silenciosa, Play prefiere el global exacto. Si no está listo, admite el último cuadro terminado que no supere el objetivo, avance respecto al presentado y pertenezca al mismo tramo de composición. No se reutilizan cuadros de antes de un corte, de antes de un fundido ni del fundido después de terminar. Se presenta el índice que corresponde a los propios píxeles; el cabezal visible no sigue al reloj por separado.
- Las mezclas audibles siguen esperando el global exacto. Se conservan cuadros futuros, se propagan fallos y no cambia el límite de créditos. EOF espera el último cuadro real y cierra la cola. No cambian ni el renderizador ni la ruta de exportación. No se incluye instrumentación ni un selector de política.
- Con entregas controladas, el test unitario reprodujo `None` en lugar del cuadro 7 (objetivo 8); el de integración reprodujo `None` en lugar del cuadro entrante 2 (objetivo 3). Con la corrección, `cargo test --locked --offline --manifest-path apps/viewer/Cargo.toml --bin trazempo-editor --test montage_playback --test montage_preview` pasó 36 pruebas, incluidas sincronía audible, límites de cola, errores, corte/fundido, EOF y guardado de copia.

**Pendiente S4:** repetir la matriz nativa debug/release desde 190 y confirmar cambios reales del lienzo, cruce 191→192, Pause, paso y reapertura de la copia corregida. Las pruebas headless no sustituyen esa verificación.
