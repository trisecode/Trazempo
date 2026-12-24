# Trazempo v0.12 — Escenas y secuencias
Base: 78af528. Local development only. Checklist trazempo-v012 v2.

## Specs
S1. «Preparar un montaje de referencia» — «Dos planos de 3 s a 1080p24. Fijar imágenes, poses y audio esperados a ambos lados del corte entre los cuadros 71 y 72.»
S2. «Definir el proyecto de secuencia» — «Proponer sequence.json v1 y autoría Python. Cada plano tiene ID, proyecto de origen y recorte. Validar rutas, rangos, resolución y fps; abrir proyectos anteriores sin migrarlos.»
S3. «Resolver el tiempo global en Rust» — «Mapear cada cuadro global a su plano y cuadro local. Probar cortes, recortes, repeticiones, saltos hacia atrás y fin exacto sin duplicar ni omitir cuadros.»
S4. «Mantener la continuidad entre planos» — «Vincular identidades y transferir explícitamente poses, expresiones, apoyos y agarres. Cambiar de cámara sin mover el mundo. Comprobar manos, pies y objetos en los empalmes.»
S5. «Implementar cortes y fundidos» — «Corte directo, fundido a negro y disolvencia. Definir duración y solapamiento en cuadros; rechazar solapamientos imposibles. Verificar el inicio, el punto medio y el final de cada transición.»
S6. «Sincronizar audio y diálogo en el montaje» — «Combinar sonido local con música o ambiente global. Recortar voces y marcas labiales juntas. Verificar impulsos a ambos lados del corte, sin silencios ni duplicaciones imprevistas.»
S7. «Editar la secuencia sin alterar los originales» — «Mostrar tiempo global y local. Reordenar, recortar, ajustar transiciones, deshacer, rehacer y guardar una copia. Reabrir y comparar el montaje y las correcciones.»
S8. «Reproducir y exportar el montaje completo» — «Preparar el plano siguiente sin cargar toda la película en memoria. Comparar reproducción, render y MP4. Probar recursos faltantes, cancelación, compatibilidad y recuperación sin sobrescritura.»
S9. «Validar “El paquete equivocado”» — «Propuesta: 60 s, 3 escenas, 6 planos, 1.440 cuadros y 2.880.000 muestras por canal. Entregar MP4, proyecto editable e informe de cortes, contactos y sincronización. Prueba visible con autorización.» 1920×1080, 24 fps; 8/10/10/12/10/10 s: Pip arrives carrying a parcel, Vela opens and receives him, both enter and talk, Oro receives and opens the parcel, they discover the mistake, Pip runs out. ≤1 px sampled contacts, no joint violations, no missed pictures, absolute offset <2000 samples at 48 kHz.

## Tasks
T1 S1 · reference fixtures and independent cut oracle · Python examples · done · 0637d78
T2 S2 · sequence v1 manifest and Python authoring · SDK + native loader · done · 4a5eb2f, e55f78b
T3 S3 · global clock and local frame resolution · Rust · done · ec73d99
T4 S4 · explicit continuity bindings and samples · SDK + native evaluation · done · 6073117, 23eb1fd
T5 S5 · transitions and overlap · Rust + SDK · done · 3d3ca8d, 5011b5b
T6 S6 · local/global sound and marks · Rust + SDK · done · 61d11ea, 503d916
T7 S7 · non-destructive sequence editor · viewer · done · 67d8058, 794397c, 42649e2, 4c41525, 09f6a36
T8 S8 · playback and export · viewer · done · 3af9038, e218b0d, eb734e6, 5dbf574
T9 S9 · original short and evidence · examples · done · 48f8cce, 5e25427, 222700c, a0d732f, d7940f7

## Log
L1. «hazme el plan para la sigueinte fase»
L2. Checklist trazempo-v012 v2: «ran the plan from step 1 “1 · Preparar un montaje de referencia”» (mode: all).
L3. T1: target/v012/cut-reference/{boundary.json,71.png,72.png,pair.jpg}; 5 tests passed, 144 native frames, stereo impulse pair 143999/144000, constant hinge. T2 contract: {version:1,canvas:{width,height},fps,shots:[{id,project,in_frame,out_frame}]}; half-open local frames, relative project directories.
L4. T2: 200 SDK tests, 145 Rust, 7 cross-language cases, independent verification of static project paths and source preservation. Concurrent file swaps not covered by Rust validation.
L5. T3: 12 sequence tests, 146 workspace tests. Checked 148 frames in both directions including cuts, single exposure, repeats, trims and EOF.
L6. T4: 205 SDK tests; native cut oracle at f97 detected 86.875 px parcel drift and 47.603/58.508 px grip gaps before transfer, 9/9 checks zero after transfer. Independent check of both soles and both wrists under two lenses. T5: optional incoming shot transition {kind: dissolve|fade_black, frames: N}, absent = cut. Both overlap N frames with inclusive endpoints.
L7. T5: 211 SDK, 158 workspace, 6 RGBA comparisons, 7 legacy differential checks. Serde object-like transition kinds rejected after RED and independent recheck. T6: sequence-root audio.json for global tracks, existing shot audio.json for local. During visual overlaps switch local audio/marks at incoming midpoint, global tracks uninterrupted.
L8. T6: 217 SDK, 165 Rust; corrected fractional 29 fps duplicate/drop and held marks, independent recheck passed. 1116000 stereo frames exact, 6 standalone differential mixes unchanged.
L9. T7: 172 Rust, 224 viewer, 55 reference hashes. Hidden AppKit sessions moved, trimmed, dissolved, undid/redid and saved; identical f67 after reopening both 123-frame copies. Independent 7/7 including eight concurrent saves and case aliases after fixing EEXIST via opened directory identity. 12 loader and 7 editor CLI comparisons unchanged. Risk: items 3, 4 (shared validation and exclusive concurrent publication).
L10. T8: 239 viewer tests; 537 preview/reference pictures, exact PCM and queued images with fake clock. 414 MP4 pictures, minimum PSNR 48.46 dB, six stereo-channel checks at zero lag. Hidden cancel and retry verified. Fixed late missing graph, stale FIFO/symlink, opaque export, independently reverified. 55 hashes intact. Risk: items 3 and 4 (transport, queue and export). Device timing remains S9.
L11. S9: rejected take.H4aog7 (wrong local ankle height and Vela framing). Corrected take.ukvMM6 exported to exports/trazempo-v012, 1440 pictures, PSNR >=36.85 dB, 2880000 sample frames and 30 AAC checks at zero lag. 39168 native limb samples, zero clamps; 7452 contacts <=0.253490 px. 15 short tests, 217 SDK. Visible trial requires fresh authorization.
L12. «Sí, reproducir ahora» — single authorized visible run target/v012/render/live-48f8cce/trial.uXrBiB passed: 1440/1440, no missing pictures, worst submission offset +882 samples (18.375 ms) at f1130, native EOF 2880000. First positive sample after 2848.767 ms, 23.995 fps over credited span. AppKit submissions vs native cursor, not physical display or speaker latency. Desktop released; no publication. Risk: none for S9 production examples.
