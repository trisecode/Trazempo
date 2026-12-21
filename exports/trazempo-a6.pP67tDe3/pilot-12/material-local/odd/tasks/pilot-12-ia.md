# Lecturas independientes del piloto 12
Ubicación en AnimationAgent: exports/trazempo-a6.pP67tDe3/pilot-12/material-local/odd/tasks/pilot-12-ia.md
Objetivo y alcance autorizado: contestar el CSV mediante un agente por video. Separar interpretaciones de IA de sesiones humanas para preservar los datos originales. Solo local, sin clave, sin atribuir experiencia a la IA. Muestra muda cronológica, sin equivalencia con reproducción normal.
- [x] T1 Delegada por preparación y petición expresa. Verificar 12 archivos y obtener tres respuestas literales por agente tras ver su único clip.
- [x] T2 En línea, transcripción mecánica a moderacion/respuestas_ia.csv. Comprobar encabezado, códigos, estratos, orden, campos y plantilla intacta con python3 y csv.
Sin TDD configurado en la carpeta de datos ni runner de proyecto aplicable. Verificación funcional. RDD disabled/unmanaged por clone_local. Rama feat/trazempo-pose. Entrega ask-on-risk, previsión 30 líneas, acumuladas 26 con cierre, sin PR.
T1 2da18f4 verificada. 12 ZIP coincidentes de 4,917 s, 12 agentes aislados, 36 respuestas. Cada agente recibió una secuencia muda a 8 muestras por segundo y luego las preguntas. Engram 2963. T2 5540b64 verificada con python3 y csv, 12 filas en orden y 36 campos contestados, SHA-1 de plantilla sin cambios. Finalizado sin sesiones humanas.
