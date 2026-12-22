# Trazempo v0.14 · Guardar y reabrir desde el montaje (T4 / S4)

## Pasos en el editor

1. Abrí una copia de trabajo del [montaje cartoon A6](v014-baseline.md), nunca el export original. Desde la raíz del repositorio, ejecutá `apps/viewer/target/debug/trazempo-editor /ruta/a/la/copia-del-montaje` (la carpeta que contiene `sequence.json`). En **Timeline** elegí **2 · welcome**. En **Shot Inspector** comprobá **Source: shot02**, **In (inclusive): 0** y **Out (exclusive): 240**.
2. Hacé clic en **Open Shot**. El editor de `shot02` se abre en otra ventana; el montaje queda abierto. Corregí la mano en el editor del plano y pulsá **Save Copy** allí. Anotá la carpeta que informa **Copy saved** (`shot02-edited` si ese nombre está libre), cerrá ese aviso con **OK** y volvé a **Sequence Editor — Trazempo**. **Source** todavía dice `shot02`: guardar el plano no cambia el montaje.
3. Elegí **2 · welcome** y avanzá con **›** 34 cuadros (global `226`, local `34`). En el campo **Paste the saved shot folder path**, escribí el nombre de la nueva carpeta, o pegá la ruta completa que informó **Copy saved**. Hacé clic en **Replace Source**. Ahora **Source** muestra el plano corregido, sin cambiar el cuadro, el trim, el orden ni los 24 fps. Avanzá 25 cuadros más a global `251`, local `59`. Para la prueba con el plano ya corregido en T2/T3, el nombre a escribir es `shot02-edited-edited-edited`.
4. En la ventana del montaje pulsá **Undo**: vuelve `shot02` y se ve el original en el mismo cuadro. **Redo** restaura el plano corregido sin mover el cabezal. No confundas este historial de la referencia con **Undo / Redo** de los ajustes de la mano en el editor del plano.
5. Dejá activo el plano corregido y pulsá **Save Copy** en el montaje. Abrí la carpeta indicada por **Last saved copy** con `trazempo-editor`, no la del plano ni la del montaje original. Seleccioná **2 · welcome**, comprobá **Source** y repetí la comparación en global `226` y `251`. El nuevo montaje conserva la referencia y el trim, no el cabezal ni el historial de la sesión anterior. Abrir el montaje de trabajo original sigue mostrando `shot02`.

La carpeta de reemplazo tiene que estar dentro del montaje abierto. Debe ser un proyecto válido, con el mismo lienzo y fps, y contener todo el trim existente. En caso de error, corregí la ruta sin tocar `sequence.json`; no se aplica ningún cambio ni se agrega un paso al historial. Guardar una copia del montaje incluye solo las fuentes efectivamente referenciadas, no todos los planos hermanos disponibles para reemplazo.

## Evidencia nativa

La comprobación usó controles AppKit en una copia aislada y capturó el lienzo real. **Open Shot** abrió `shot02`; **Save Copy** del plano creó `shot02-edited` sin redirigir `welcome`. Una primera copia del montaje siguió referenciando `shot02` y no incluyó los planos no adoptados. `../shot02` se rechazó y **Undo** no encontró ningún cambio. Después se adoptó explícitamente la corrección de T2/T3; el único cambio del manifiesto guardado fue `welcome.project`.

| Global / local | Píxeles RGBA distintos en el lienzo AppKit (816×460) | Undo | Redo y reapertura |
|---|---:|---|---|
| `226` / `34` | 532 | Igual al original | Iguales al lienzo corregido |
| `251` / `59` | 152 | Igual al original | Iguales al lienzo corregido |
| `272` / `80` | 0 | Igual al original | Iguales al original |

Artefactos locales: `/tmp/trazempo-v014-T4-adopt.EypMY5ta/native.txt` y `run-3/` bajo ese mismo directorio (`original-f34.png`, `adopted-f34.png`, `undo-f34.png`, `redo-f34.png`, `reopened-f34.png`, y sus equivalentes f59 y f80). El export público A6, las evidencias previas y `/tmp/trazempo-v014-T4.wrofKR9F/artist-start` quedaron intactos. Para T5, duplicar ese `artist-start` limpio, no usar la copia con el plano ya adoptado. Esta verificación no mide tiempos, ayuda, errores, ediciones perdidas ni E2/P1 de una sesión con artista; tampoco certifica sincronía audible (A6 es mudo).
