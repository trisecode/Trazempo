# Trazempo v0.14 · Sustitución de una mano (T2 / S2)

## Repetir en el editor

1. Abrir el [montaje A6 de referencia](v014-baseline.md) desde una copia aislada. Localizar `welcome` / `shot02` (global `[192,432)`) y abrir esa carpeta de plano con `trazempo-editor`.
2. En pausa y en **Edited**, seleccionar `vela--near_hand-fist` en **Layers**. Es el contorno del puño de Vela, no el grupo de la muñeca ni `vela--near_palm`.
3. Abrir **Character → Swap Hand Drawing…**, verificar el ID y escribir `39` y `80` en **First local frame** y **End (not included)**. Dejar el dibujo **Rounded Grip** que ofrece el diálogo y pulsar **Apply**. Se conserva la unión a la muñeca, la pintura y la animación del plano.
4. En local `59`, alternar **Compare: Edited / Original**. Comprobar también `38` y `80`. **Undo / Redo** retira o restaura toda la sustitución de una vez. **Save Copy** guarda un plano hermano sin modificar el plano original ni redirigir `sequence.json`.

Para otros contornos se puede pegar el array JSON `commands` de un path en coordenadas locales. El sidecar v3 `graph-edits.json` admite opcionalmente `wrist_path: {"start":39,"end":80,"commands":[…]}` en la fila del nodo; una segunda aplicación reemplaza ese dibujo e intervalo. Los sidecars anteriores no requieren migración. Un tramo vacío o fuera del plano, un path inválido o un nodo incompatible se rechazan sin cambiar el dibujo, el historial o los archivos.

## Comparación medida en A6

La prueba ejecutó la misma acción de espacio de trabajo que invoca el editor, sin automatizar clics en AppKit. La aplicó a una copia del proyecto cartoon A6, sin modificar sus 11 archivos originales. La captura **Original** y la imagen previa a Apply son idénticas en local `59`. Se comparó el montaje sin cambios con otra copia de verificación que referencia `shot02-edited` solo en `welcome`; se usó el renderer del montaje a 1920×1080, con el mismo reloj y los mismos trims.

| Global | Plano / local | Píxeles RGBA distintos |
|---:|---|---:|
| 191 | `arrival` / 191 | 0 |
| 230 | `welcome` / 38 | 0 |
| 231 | `welcome` / 39 | 720 |
| 251 | `welcome` / 59 | 725, todos en la caja inclusiva `(1198,434)–(1256,468)` |
| 271 | `welcome` / 79 | 724 |
| 272 | `welcome` / 80 | 0 |
| 432 | `corridor` / 0 | 0 |

Pip aislado en `251` conserva el raster RGBA byte a byte. En ese cuadro el raster de exportación coincide con el del editor. Deshacer restaura la imagen anterior; rehacer y abrir la copia guardada restauran la nueva. `graph.json` quedó byte a byte igual y se conservaron los registros de contactos; **Save Copy** solo normalizó su orden. No se evaluaron audio audible (A6 es mudo), calidad artística ni tiempos de un artista.

Artefactos locales de esta ejecución: `/tmp/trazempo-v014-T2-4hlh7dd1/evidence/` (`f0251-hand-before-left-after-right.png` contiene el detalle antes/después; también hay imágenes completas y capas aisladas de Pip). Continuar T3/T4 en `/tmp/trazempo-v014-T2-4hlh7dd1/montage/shot02-edited`. El manifiesto en `montage/` permanece apuntando a `shot02`; `comparison-montage/` contiene la referencia editada usada solo para medir. Ambos son temporales del sistema, no nuevos originales.
