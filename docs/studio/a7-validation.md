# Trazempo A7 · Resumen de validación

**Informe listo para revisión del dueño; A7 sigue abierta y v0.14 no se inició.** Ver el [informe integral](../../exports/trazempo-a7.F2JmixY2/review/README.md), los [56 casos y decisiones](../../exports/trazempo-a7.F2JmixY2/review/Casos.csv) y las [huellas del índice](../../exports/trazempo-a7.F2JmixY2/review/SHA256SUMS).

| Criterio | Resultado verificable |
| --- | --- |
| B0/T7 | Inventario A0–A6: 3.707/3.707 entradas históricas en 12 manifiestos y 433 rutas congeladas. T7 independiente: 8/8 casos en base y candidato. |
| E1–E3 | Aprobados en sus alcances: E1, 1.008 cuadros legacy y límites del grafo; E2, backend nativo con 114 IDs conservados y paridad de exportación 8/8; E3, 2.030 cuadros congelados y tres pruebas de fallo, sin volver a renderizar. |
| E4 | **Parcial, sin pase:** 34.560 evaluaciones y 2.016 renders de muestra con binarios archivados. En A6 el mayor máximo de lote pasó de 52,358 a 468,973 ms; el diagnóstico separado registró 1.259,226 ms de intervalo de entrega RGBA en v0.13 cartoon. No hay causa aislada, prueba de reproducción ni presupuesto aprobado. |
| P1/S8 | **Parciales:** seis pasos técnicos, 13 min 10 s de agente y ninguna edición perdida; no hubo tiempos de artista ni comparación de autoría por estilo o herramienta. La aserción raster sigue fallando: 131 píxeles fuera del rectángulo; la adenda explica el contorno saliente sin alterar el veredicto. |

El [2026-12-21](../../exports/trazempo-a7.F2JmixY2/review/Art-Limits.md#decisión-del-dueño--2026-12-21) el dueño confirmó el alcance artístico y aceptó toda la deuda explícita: subtítulo de Oro, fonemas sin marcas silábicas, minutos A6 faltantes en anime y minimalista, identidad no evaluada en A4, historial nativo de escenario y cobertura de E4/P1/S8. No se infiere un pase, una validación del público ni autorización de cierre o inicio de v0.14.

**Pendiente:** revisar el informe con el dueño (S12) y registrar su decisión explícita antes de cerrar A7 (S13). La preparación comprobó enlaces y huellas del índice, sin reejecutar benchmarks ni modificar evidencia previa.

## Closure

Owner approved the report and closed A7 with debt. E4/P1/S8 remain partial; failures and missing human evidence are retained. v0.14 is eligible for planning, not started.
