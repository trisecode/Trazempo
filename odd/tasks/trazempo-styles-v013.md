# Trazempo v0.13 — Advanced artistic styles
Base 521a21c · feat/trazempo-pose · local only. Preserve the detached Vela hand corrections.

## Specs
S1. «Usar a Pip, Vela y Oro en el ciclo de 206 cuadros, los giros y las dos tomas corregidas de la puerta. Registrar poses, siluetas, contactos, tiempos y costo de render.»
S2. «Definir roles de pintura y estilos por personaje e instancia. Sin estilo explícito, reproducir la apariencia actual. Rechazar valores inválidos sin alterar la escena.»
S3. «Comparar cartoon moderno, anime con sombras planas y vectorial minimalista en perfil, frente, giro y saludo. Deben distinguirse incluso en escala de grises y mantener la identidad de Vela.»
S4. «Aplicar grosor de línea, rellenos, sombras, luces y textura opcional. Comprobar que los detalles sigan al cuerpo sin parpadeos, costuras ni pintura debajo del suelo.»
S5. «Cubrir las nueve combinaciones de personaje y estilo, incluidos retratos intermedios, expresiones, labios, manos, calzado y vestuario. Mantener las diferencias de silueta y materiales.»
S6. «Estilizar la puerta, el paquete y el taller. Conservar cámara, orden de capas, contraste de subtítulos y visibilidad de manos y bocas. Permitir estilos distintos en una escena.»
S7. «Previsualizar por personaje, comparar con el original, deshacer, rehacer, guardar una copia, reabrir y exportar. Mantener las claves manuales, los contactos y el diálogo.»
S8. «Muestrear a 96 Hz. Comparar articulaciones con la referencia, exigir cero muestras fuera de alcance y error de contacto ≤1 px. Revisar en cámara lenta los codos, las muñecas, los pies, el giro y el saludo de Vela hacia la izquierda.»
S9. «Generar tres copias editables de «El paquete equivocado» a 1080p24, 1.440 cuadros por versión y mezcla PCM idéntica. Verificar render, MP4, sincronización y rendimiento frente a la referencia. Reproducción visible con sonido solo con autorización aparte.»

## Tasks
T1 S1 · baseline · inline · done · 83a32f7
T2 S2 · Python style contract · SDK · done · 967df74
T3 S3 · Vela pilot · native model, rendering and examples · done · c15594d, 6670b6a
T4 S4 · rendering · native · done · 97d78bc, 5f08717
T5 S5 · cast · examples · done · 0b99769
T6 S6 · world · examples · done · d034093
T7 S7 · editor · viewer · partial · 0f7ddaf, 4419c71 · independent recheck logs unavailable
T8 S8 · anatomy · native checks · done · evidence below
T9 S9 · delivery · local export · done · ac71f2a

## Log
L1. «generame el plan para la sigueinte fase»
L2. Checklist trazempo-v013 v2: Run all from «1 · Fijar referencias visuales y de movimiento».
L3. T1 target/v013/base.lLziUt: 61 raw exposures from 2,172 frames. Original sequence median 19.684 ms, p95 73.212 ms (concurrent workload; remeasure paired). Job-127 lacked score.json, regenerated via write_fixtures: six passes. Vela door 0.031196/0.034736 px. 99 hashes.
L4. T2: 224 SDK tests, UserString regression, independent pass. Wire contract docs/styles.md. T3 pilot: public graph::{ArtStyle { preset: StylePreset, texture: bool }, StylePreset::{Cartoon, Anime, Minimal}, PaintRole::{Skin, Hair, Cloth, Metal, Detail, Ground, Prop, Background}}; graph.effective_style(id: &str) -> Option<ArtStyle>, node.paint_role() -> Option<PaintRole>, node.style() -> Option<ArtStyle>. Nearest explicit style wins; linked paint inherits through its visual source when no local override. No change to sampled animation.
L5. T3 target/v013/pilot.oicd9I/portrait: 24 poses in color and grayscale, min 17,768 pixels differing by >20 levels between presets. All 61 legacy frames identical. Both independent checks passed; validate_graph lives in the root package, not trazempo-pose.
L6. T4: 269 viewer, 196 workspace, 61 legacy exposures identical, 768 turn frames repeatable with nothing new below floor. Independent probe caught parent-local weave sliding on skinned sleeves; restricted to rigid cloth, 219/228→0/228. Preview equals sampled export.
L7. T5: target/v013/cast/cast.png, 45 poses across nine combinations. Six shots preserved all ten mouth scale tracks. No new marks under the floor.
L8. T6: target/v013/world/sheet.png. Six corrected shots × four treatments including mixed actors, all accepted. Inspected sixteen views for captions, depth, hand and face visibility. Five focused tests passed.
L9. T7: 201 Rust, 281 viewer, 14 CLI comparisons; independent native review passed. target/v013/editor.QIQlFB: 240 frames, 10 decoded checks ≥48.64 dB, 3 contacts equal by ID, 7680 limbs unchanged. Fixed detached/cross-linked selection after independent rejection; recheck logs unavailable (ENOENT), not counted as approved. Parent job 155 passed all eight checks including real Pip sleeve and cuff.
L10. T8: target/v013/anatomy.e1Pmhz, 42 pairs at 96 Hz, 277056 identical reachable limbs, 12573024 identical transforms/opacity, 27189 contacts ≤0.722863 px. Reviewed frame sheets of 12 fps turn and left door greeting in details.VYpEMt. 361 preserved hashes.

L11. T9: ac71f2a, target/v013/movies.OsOFP5 → exports/trazempo-v013, 271 verified files. Three 1440-frame editable cuts, identical PCM, 90 AAC probes zero lag, minimum PSNR 37.93/38.13/40.82 dB. Median/p95 rendering ms: original 6.837/16.188, cartoon 22.909/30.942, anime 20.824/30.843, minimal 4.217/9.293. Peaks 191–211 ms; not a live playback test. No publication. Only outstanding proof is the independent selector recheck in L9.
