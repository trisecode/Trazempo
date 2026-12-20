# Trazempo v0.12.1 — Orientación corporal y giro de 180°
Base: 1d122a4 · trazempo-v0121 v2 · Local only.

## Specs
S1. «Capturar a Vela y Oro en v0.11 y v0.12, y a Pip como control. Marcar dirección de nariz, pecho, cadera, rodillas y puntas de los zapatos. Conservar los originales.»
S2. «Separar orientación corporal, mirada y desplazamiento. Proponer facing y turn_to con pie de apoyo y duración. Mantener IDs y comportamiento de proyectos sin orientación explícita.»
S3. «Orientar torso, cabeza, cadera, ropa, cabello y extremidades. Adaptar flexión de codos y rodillas, manos, calzado y profundidad sin invertir el escenario ni cambiar la identidad anatómica.»
S4. «Crear poses de perfil, tres cuartos, frontal y perfil opuesto. Transferir el peso y recolocar los pies sin colapsar el cuerpo ni atravesar el suelo. Probar pausas y saltos de tiempo.»
S5. «Probar caminar, correr, frenar, agacharse, levantarse y golpear a ambos lados. Verificar agarres, puerta y entrega de caja. Error de contacto ≤1 px y cero articulaciones imposibles en las muestras.»
S6. «Editar dirección, inicio, duración y apoyo. Verificar previsualización, deshacer, rehacer, guardar copia, reabrir y exportar sin perder correcciones ni alterar originales.»
S7. «Sustituir los trucos de cabeza por orientación corporal. Usar un perfil ya orientado al inicio del plano si corresponde; animar solo los cambios de dirección en escena. Crear copias comparativas a velocidad normal y lenta.»
S8. «Auditar a 96 Hz y revisar imágenes de ambos perfiles y del giro. Comparar versiones anteriores, render y MP4. Con autorización aparte, medir el corto de 60 s: 1.440/1.440 cuadros y desfase absoluto <2.000 muestras a 48 kHz.»

## Tasks
T1 S1 · original frame references · examples · done · 7b93639
T2 S2 · explicit facing contract · SDK · done · 7cffbb3
T3 S3 · profile evaluation · Rust · done · a3b7619, b322e71
T4 S4 · coordinated turn · SDK + rig · done · 8f5610f, 4d55ec2
T5 S5 · bidirectional motion and contacts · examples + tests · done · 08c578a, 57f4ea5
T6 S6 · non-destructive controls · viewer · done · 9a09bbc, 6da2745, 18443fc
T7 S7 · original film retakes · examples · done · 1965d3a, c852767, 7fe0907, 8c46eb2
T8 S8 · anatomy and delivery · verification · done · 1cee3a0

## Log
L1. «algo que estoy viendo es que la cabeza esta mirando asi un lado y el cuerpo para el otro principalmente las personas  cuando miran a la izquieda esto hace que la animacion se rompa o que no mantela el aspecto correcto esto tambien paso en la fase anterior analziamelo y ver como se peude solucionar»
L2. «debe jirar el personaje 180 grados no solo la cabeza»
L3. «me parace bien haz el plan para implementar esa nueva fase»
L4. Checklist trazempo-v0121 v2, Run all from «1 · Reproducir el problema y fijar referencias».
L5. T1: target/v0121/reference/profiles.svg and landmarks.json. Both original SHA-256 hashes preserved. v011 f240/355 full profile faces away from target; v012 f300/759 head left, torso through toes right. Pip controls right. 40 manually marked landmarks, 18 inconsistent with target.
L6. T2: SDK contract in docs/facing.md; optional group facing initial + ordered turns in seconds. 3 focused, 220 SDK tests. T3 owns native acceptance and evaluation.
L7. T3: 179 Rust, 2 Skia, 51 legacy images identical, 55+83 original hashes. Independent probe caught 40px coincident planted knee error. Canonical solve fixed both knee and limited ankle. Independent recheck 11/11. target/v0121/profiles.png.
L8. T4: target/v0121/poses.a4nof0/study.mp4 and mid.png. 96 frames identical after pivot fix, 4,620 reachable samples, 385 reverse seeks. Sole jump 17.016→≤0.075px. Added short landing when support occupies pivot. 187 Rust, 3 Python focused, independent 11/11. Viewer 241 before pivot refinement.
L9. T5 actions: 1,236 offscreen frames, 42 reviewed poses target/v0121/motion.jdcfwz2r/compare.png. Job-94: 20,400 limb checks, 0 clamps/reversals/geometry failures, 13,368 sole checks ≤0.143409px, 84 wrist checks <1e-6px. Object interactions in L10.
L10. Job-95: 13,280 interaction joint checks, 14,406 wrist pairs, 0.046818px max wrist drift, 0.708706px max grip error and 0px planted drift.
L11. T6: 261 viewer and 189 Rust, 138 references intact. target/v0121/edit-study.slxy4t1x 49 preview checks and 7 PNGs byte-identical to edited refs; 96 frames, source preserved. Independent review confirmed fixes for toolbar overlap and stale facing_base resetting unrelated poses. No visible trial.
L12. T7: rejected 430 unreachable limb samples and crossed stance. Vela turns on frames 1–15 of shot03. Original flat plants retained. Rejected case aliases and symlink/.. after three REDs, 11 GREEN and independent recheck 5/5. Reviewed both comparison sheets and corridor exposures. Local bundle exports/trazempo-v0121, 124 hashes verified.
L13. T8 offline: 96 Hz v011.CdkjrZ and v012.7ChYcd, 67,968 limb samples without clamps; 9,063 contacts max 0.722863px; 2,040 pictures min PSNR 39.60/36.85dB. Both PCM mixes identical; 30 short AAC checks lag 0. 220 SDK, 33 focused tests, 138 preserved hashes. No visible trial yet.
L14. «Sí, reproducir ahora» (single authorized trial). Job-118 trial.GTKWLB failed: 1,439/1,440; f672 absent even though the video file is complete. During the f672 cursor interval the editor continued reporting f671. Max absolute submission offset 887 samples on f673; EOF 2,880,000. No rerun under this authorization. All 124 package hashes verified afterward.
L15. Job-119 measured 330.25 ms including pipe overhead at f672 against a 250 ms queue; 35 live polls during f672 still reported f671. This supports a readiness issue, not a direct measurement of worker latency. 1cee3a0: twelve 1080p24 pictures for multi-shot playback (96 MiB budget), six for single shot. Job-120 RED 6 vs 12, job-121 GREEN 263 viewer tests and release editor build.
L16. Independent queue checks 16/16. «Sí, reproducir una vez más»: job-123, target/v0121/liveB.yGFiv9/trial.h3evYW, 1cee3a0. 1,440/1,440 including f672, worst absolute submission offset 560 samples (11.667 ms) at f113, EOF 2,880,000. AppKit submission vs native cursor, not physical scan-out or acoustic onset. All 124 bundle hashes passed afterward. Both trial authorizations consumed.
