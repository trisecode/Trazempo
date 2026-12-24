# v0.15 · Rendimiento y corto de 3–5 minutos
A6 is the control, not the long-film deliverable. Freeze budgets before measuring the long short. Local work units, ask-on-risk if publishing is requested; split by evidence/behavior (forecast >400 lines).

## Specs
S1 «Fijar referencia y presupuestos de rendimiento» — «Usar A6 como control. Registrar equipo, compilación release, resolución, fps y definición de frío/caliente. Acordar límites antes de juzgar resultados.»
S2 «Preparar un corto original de 3–5 minutos» — «Guion y animática primero; después planos, montaje y audio. Congelar una versión reproducible con manifiesto por plano y marcas de cortes y señales sonoras.»
S3 «Medir el corto completo en frío y con caché» — «Separar evaluación, dibujo, preparación de audio, reproducción visible y exportación. Registrar p50/p95/máximo, memoria por tramo, pausas y cuadros perdidos.»
S4 «Probar navegación, cancelación y recuperación» — «Saltar cortes, recorrer hacia atrás, reproducir, cancelar exportación, reabrir y exportar de nuevo. Verificar que una salida previa queda intacta.»
S5 «Verificar imagen y audio exportados» — «Decodificar el archivo final y comparar cortes, señales de audio, principio y final contra el montaje previsto. Separar calidad visual de sincronía.»
S6 «Corregir cuellos de botella demostrados y decidir cierre» — «Repetir los casos afectados y el control A6. Publicar resultados locales separados para fidelidad (E3), rendimiento (E4) y flujo largo (P2), con artefactos y límites.»

## Tasks
T1 S1 · baseline measurements and budget agreement · done · bd2a056
T2 S2 · original film frozen · done · 13ecdef
T3 S3 · measurements complete, B not met (startup, warm audio and moving holds) · e7b202f
T4 S4 · native navigation, cancellation and recovery passed · 1b8d448
T5 S5 · E3 passed on cold/warm published exports · 4febd10
T6 S6 · closed by explicit owner exception, not an E4 pass · E3 and tested P2 passed; see docs/studio/v015-long-trace.md.

## Log
L1 «hazme le plan para la sigueinte fase»
L2 User ran all steps in v015-rendimiento-corto. Prior v0.14 validation applies to silent A6 only. No numeric v0.15 budgets agreed yet.
L3 «B · Margen para composición y audio (recomendado)» approved before measuring the long film.
L4 «Cerrar v0.15 con excepción documentada». Option B unchanged; intermittent startup/cadence debt accepted, not resolved. No release published.
