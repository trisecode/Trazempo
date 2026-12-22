# Trazempo v0.14 · Pose intermedia de Vela (T3 / S3)

En `welcome` (24 fps; global = local + 192), se retocó la **rotación de la muñeca `vela--near_hand`** antes de que Vela agarre el picaporte. El cambio parte del [plano con la mano sustituida en T2](v014-hand-swap.md), no del original. No cambió el grafo base, el contacto ni el manifiesto del montaje.

## Repetir en el editor

1. En una copia aislada del montaje, abrir `shot02-edited`. En pausa y en **Compare: Edited**, seleccionar `vela--near_hand` en **Layers**. No seleccionar el dibujo `vela--near_hand-fist` ni el control del brazo. Abrir **Manual Keys** y elegir **Rotation**.
2. Con el playhead en el cuadro local **24**, pulsar **Add at Playhead**. Repetir en el **38**, antes de cambiar la pose. Son anclas de ajuste cero: por sí solas no cambian la rotación generada y acotan el cambio a la aproximación.
3. En local **30**, el inspector muestra **41.70755°**. Escribir **`53.70755`** en **Rotation (°)** y pulsar **Enter**: se crea una clave manual con ajuste **+12°**. En **Manual key time**, elegir **2 · Frame 30**; escribir **`32`** en el destino y pulsar **Move**. El selector debe pasar a **2 · Frame 32** y mostrar `Manual key moved.`. El cuadro 32 pasó de **40.78866°** con la clave en 30 a **43.78866°** tras moverla. Pulsar **Save Copy** y cerrar su aviso: esta copia es el control **Linear**.
4. Abrir esa copia, seleccionar otra vez la muñeca, **Rotation** y **2 · Frame 32**. En **Outgoing**, elegir **Ease In** y pulsar **Apply Curve**. La curva afecta al tramo de la clave 32 a la siguiente, en 38; no mueve ninguna clave. En 34, pulsar **Back 1** y **Next 1** para ver 33 y 34. En 34 alternar **Compare: Edited → Original → Edited**: **22.78950°** en Original y **33.45617°** al volver a Edited (el control Linear daba **30.78950°**). Guardar con **Save Copy**.

Se ejecutaron los controles del editor AppKit con un probe Swift de accesibilidad dirigido al PID lanzado; para introducir la rotación se usaron pulsaciones de System Events con ese PID en primer plano. Al reabrir el plano final, la interfaz mostraba **2 · Frame 32 / Ease In**, **33.45617°** en 34 y los valores de rotación de referencia **10.3629°** en 39 y **−12.7365°** en 80. No fue una prueba con un artista.

## Antes y después

- **Movimiento y curva:** muestreo de las 240 exposiciones del grafo. Frente a T2, la muñeca y sus descendientes cambian en locales **25–37**. Entre las dos copias guardadas cambia solo la curva saliente de 32; las poses difieren en **33–37**, no en las claves. En local 34/global 226, el render final difiere de T2 en **2 723 píxeles RGBA**, y del control Linear en **2 194**.
- **Agarre/suelta:** los tres registros de contacto son iguales por ID. Agarre **39/231** y suelta **80/272** conservan exactamente las transformaciones muestreadas de la muñeca, la palma y el picaporte, y sus cuadros RGBA son idénticos a T2. También coinciden las exposiciones vecinas locales **38, 40, 79 y 81**. Esto demuestra que el ajuste no desplazó la geometría de referencia; no mide una nueva colisión.
- **Dibujo T2:** el `wrist_path` de **Rounded Grip** es idéntico y se sigue usando solo en **`[39,80)`**. En local 59/global 251, el render final es idéntico a T2 y conserva los **725 píxeles** de diferencia frente al dibujo original.
- **Sincronía de referencia, solo metadatos:** `latch` sigue empezando en el agarre (**78 000** muestras), `opening-hinge` termina y `door-stop` empieza en la suelta (**160 000**). El cue `line-02-vela` conserva `[192000,339600)` y el subtítulo no cambió. Se verificaron los cuatro intervalos y el SHA-256 de los metadatos v0.13 del [control de referencia](v014-baseline.md). A6 es mudo; no se abrió audio ni se evaluó sincronía audible.

## Artefactos locales

Raíz retenida: `/tmp/trazempo-v014-T3.WCSMjWB1/montage/`.

| Ruta relativa a esa raíz | Uso |
|---|---|
| `shot02-edited/` | Entrada T2 intacta |
| `shot02-edited-edited/` | Control con clave movida a 32, Linear |
| `shot02-edited-edited-edited/` | **Plano final reutilizable**, Ease In |
| `t3-f34-T2-linear-ease.png` | Detalle de local 34; T2, Linear y Ease In, de izquierda a derecha |
| `t3-native-move.txt`, `t3-native-final.txt`, `t3-native-reopen.txt` | Lecturas de la interfaz |
| `t3-geometry.txt`, `t3-validation.txt` | Transformaciones, formas, píxeles y metadatos; 84 renders comparados |

`shot02-edited-edited-2/` fue un intento descartado: conserva la clave en 30. No usarlo para continuar. `sequence.json` todavía referencia `shot02` en `welcome`; abrir el plano final por su carpeta. Se verificaron byte a byte los **15** archivos de entrada T2, incluidos los **11** del montaje A6.
