# Trazempo v0.14 · Arranque de Play en montaje (T3 / S3)

En el [perfil de T2](v014-play-profile.md), reducir la antelación del dispositivo de 1,50 a 0,75 s adelantó el primer envío de imagen ~0,75 s en el montaje silencioso. En vez de reducir el margen de las secuencias audibles, Play omite el WAV de preview y el reproductor si el pico de la mezcla completa es exactamente cero. Una vez preparado el primer cuadro futuro, un reloj monotónico mantiene el cursor absoluto de 48 kHz desde el punto de inicio. Si el pico no es cero, aunque el tramo inicial sea silencioso, toda la sesión conserva el reloj de `AVAudioPlayer` y su margen de 1,50 s. No cambia la mezcla, la cola de cuadros ni el código de exportación.

## Evidencia

- **Regresión reproducida:** la prueba nueva, adaptada solo a la firma anterior e instalada en la copia de `4806575` con el código de producción intacto, falló al abrir una salida para el montaje silencioso (`silent sequence opened an audio output`, salida 101, 1 fallo). No es un registro del RED original.
- **Pruebas enfocadas:** 7 de montaje y 9 de transporte pasaron. El reloj inyectado verifica inicio desde un cuadro distinto de cero, cruce del corte en el sample 4000, Pause/reinicio sin sumar tiempo pausado y fin exclusivo. La mezcla sintética con samples no nulos a ambos lados del corte sigue el cursor del dispositivo simulado, incluida la espera sin avanzar y la cancelación (`Halt`) antes de que termine esa espera.
- **Diferencial con `4806575`:** los 9 tests de transporte no secuencial y el test de política `Immediate`/`Contact` dieron el mismo código de salida, stdout (salvo la duración) y stderr.

Desde la raíz, con el caché local de Skia y la copia base ya preparados:

```sh
export CARGO_TARGET_DIR="$PWD/target/v014-play-t3/cargo"
export SKIA_BINARIES_URL="file://$PWD/target/v014-play-t2/runs/skia.tar.gz"
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
cargo test --locked --offline --manifest-path apps/viewer/Cargo.toml --test montage_playback --test audio_transport
python3 -Bu target/v014-play-t3/differential.py
cargo test --locked --offline --manifest-path target/v014-play-t3/base-jrk4vjld/apps/viewer/Cargo.toml \
  --test montage_playback silent_mix_advances_without_opening_audio_output -- --exact
```

Registros locales (ignorados por Git): `target/v014-play-t3/{focused,differential,red}.log`. Estas pruebas no miden latencia de presentación, cancelación en hardware ni sincronía acústica. La matriz nativa de seis pasadas y la comprobación del flujo de edición y exportación quedan para S4.
