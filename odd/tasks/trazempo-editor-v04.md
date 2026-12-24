# Trazempo v0.4 · Visual editor
Base dac5f42 · feat/trazempo-pose · macOS, offline, isolated copies.

## Specs
S1. “Registrar los 96 cuadros del búho, sus IDs, pivotes y ajustes. Verificar los tres estilos y las referencias de Scout. Trabajar sobre copias.”
S2. “Abrir un proyecto v3 con lienzo central, capas a la izquierda, inspector a la derecha y timeline abajo. Reutilizar el render actual. Verificar redimensionado, zoom y encuadre sin alterar la exportación.”
S3. “Sincronizar selección entre lienzo y árbol de capas. Resolver solapamientos según el orden de dibujo. Poder elegir un ala del búho aunque su grupo esté rotado. Ocultar y bloquear capas solo en el editor.”
S4. “Arrastrar el cabezal, reproducir, pausar y avanzar cuadro a cuadro. Mostrar pistas por propiedad y distinguir claves generadas de ajustes manuales. Verificar el rango 0–95 a 24 fps.”
S5. “Mover, rotar y escalar con controles en el lienzo alrededor del pivote existente. Editar también X, Y, rotación, escala y opacidad desde el inspector. Crear una clave de ajuste en el cuadro actual. Una acción por arrastre, Esc para cancelar, deshacer y rehacer.”
S6. “Comparar original y versión editada. Guardar en una carpeta nueva, reabrir y verificar las poses. Probar regeneración, reordenamiento, duración doble y aviso por objeto ausente. No sobrescribir originales ni perder ajustes.”
S7. “Agregar, mover y borrar claves manuales. Evitar reemplazos silenciosos al coincidir dos claves. Editar interpolación lineal, escalonada, suavizada y Bézier. Verificar que las curvas y el historial coincidan con el motor al reabrir.”
S8. “Exportar PNG y MP4 sin controles ni guías a un destino nuevo. Mostrar progreso y errores sin bloquear la edición. Comparar los PNG con el render sin interfaz y verificar duración, FPS y cuadros del MP4.”
S9. “Sin escribir código: rotar un ala en el cuadro 48, conservar la pose original en 36 y 60, suavizar el movimiento, guardar, reabrir y exportar. Comparar antes y después, verificar los 96 cuadros y medir fluidez y memoria. Repetir una edición en el stickman y otra en el gráfico.”

## Tasks
T1 · S1 · done · worker · 8b20bec (816 frames, 307 unchanged files, three mismatch probes; review-0d132819b59aec59 approved)
T2 · S2 · done · worker · 1c19b62 (4 tests including resize and pixel parity; live owl zoom 38→47→38%, foreground unavailable for live maximize)
T3 · S3 · done · worker · d55febf (45 tests, 816 frames, real owl controller at +40° picked wing-feathers--1 → wing--1; lock/hide verified. Native click, highlight and scroll unverified due to focus.)
T4 · S4 · done · worker · 67b8819 (8 focused tests, 3 offscreen AppKit checks; live transport 94↔95. Live selection change not reproduced in isolation, cause unknown.)
T5 · S5 · done · worker · 04d06a1, cb6ddc5, 148f7ae (59 core, 54 viewer; independent verification and review-07a2ad1fbfd714b9 approved; live inspector, offscreen gestures, Esc and history)
T6 · S6 · done · worker · 5f1380b (16 focused tests, live Save Copy from Original produced identical graph and adjustment bytes; SDK reorder/retime 48→96, orphan recovery)
T7 · S7 · done · worker · 57a02d5, 163b335, fd53567, e30cf90 (63 core, 22 editor tests; review-b6e54b641acc5435 approved; 96 poses after reopen, live wing pick/highlight/auto-scroll/parent and panel verified. History: 32 each way, 4 MiB.)
T8 · S8 · done · worker · e10c96a, 1878119 (native export 96/96 exact PNG, 96 exact timestamps; independent concurrent and cancellation checks; review-481f60de9c897ac7 approved after preserving CLI help)
T9 · S9 · done · parent · 1878119 verified (evidence in closing commit). Native AppKit offscreen automation on three copies, no scripted scene edits. Saved, reopened, exported via controls. Frame 48: wing--1 40.766341→70°, far-arm +20°, bar-2 Y −24 px. Ease In-Out; only 37–59 changed, 36/60 exact. exports/trazempo-v04/{cartoon,stickman,chart}-edited-export/graph.mp4: 288 exact PNGs and H.264 timestamps, minimum SSIM 0.998564/0.999087/0.998571. Inspected frame-48.png. Single offscreen debug owl run: 93/96 updates in 4.015 s, peak 231686144 B; with export 92/96 in 4.019 s, peak 249233408 B; export 4.548 s. Not display FPS. 63 core, 66 viewer including isolated chart, 20 SDK passed.

## Log
L1. hazme el plan para la sigueinte fase
L2. [{"op":"run","mode":"all","item":"baseline"}] · trazempo-v04 v2
