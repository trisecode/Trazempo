# Trazempo v0.6 · Duel comparison

Generate the new choreography without replacing the original:

```sh
PYTHONPATH=sdk/python python3 -B examples/duel_v06.py NEW_PROJECT --validator target/debug/examples/validate_graph
```

Add `--silhouette` for the white cut. The two-second `examples/duel_study.py` also supports `--smear` to compare a two-frame speed deformation. The full cut uses the clean head silhouette.

## Watch the contacts

Local videos in `exports/trazempo-v06/duel/`: `duel.mp4` is the new 1080p24 cut. `comparacion.mp4` shows v0.5 on the left and v0.6 on the right. `detalle.mp4` shows center crops at half speed. Both comparisons align by elapsed time, not by action: the first strike moved from frame 44 to 32.

- Frames 32–34: the courier drops back rather than crossing the hammer. The head rests flat on the salt.
- Frame 96: the palm meets the bearer's chest.
- Frames 143–145: the second strike lands after a tighter dodge. All ten skid origins were checked against the landing feet.

The support hand slipped at most 0.333 px in the sampled sequence. Its motion is authored, not constrained to follow arbitrary edits to the other hand. Reflection tracks are also separate: when changing a pose or hiding an actor, check the reflection separately. See [body controls](characters/body-controls.md) and [planted feet](characters/leg-controls.md).

## Cost

The new graph uses 870,729 bytes against 505,299 in v0.5. The five new example modules (including the study and shared rigs) total 991 physical lines and 48,317 bytes, excluding tests. They reuse the existing 646-line `duel.py` for artwork. This version prioritizes full-body control, not smaller source or graphs.

## Verification

Debug raw render: 1.20 s, 29.25 MB peak RSS; encode: 1.055 s. Minimum SSIM 0.998425. All 192 timestamps matched the 24 Hz grid. All 2,976 earlier frames matched.

Correction: the playback harness copied the v0.5 duel (SHA-256 prefix `23b65059`), not the v0.6 duel (`a3a77297`). These figures do not establish v0.6 duel playback coverage. One visible native editor run per scene, cold/warm seconds and maximum update intervals (ms): v0.5 Duel 8.011/8.011 and 90.60/53.37; Swing 10.010/10.013 and 87.68/53.71; Rain 12.011/12.010 and 75.03/54.38. All 1,440 scheduled bitmap updates were covered. This does not measure physical presentations or guarantee uniform cadence. Logs: `target/v06/playprobe/run-visible/`.

A later run with the v0.6.1 editor verified the actual v0.6 input (`a3a77297`) before launch. It covered 192/192 cold and warm, in 8.011 and 8.012 seconds respectively. Logs: `target/v061/control06/run-visible/`. This is not a measurement of the original editor build.
