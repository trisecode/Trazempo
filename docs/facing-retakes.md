# Compare the two body-orientation retakes

Keep each source project and its media together. Use **new destinations**: the retakes do not replace `graph.json` in the originals. These examples use the local v0.11 corrected and v0.12 production bundles, not arbitrary scene graphs.

```sh
umask 077
work=$(mktemp -d)
export PYTHONPATH=sdk/python:.
python3 -B -m examples.facing_objects exports/trazempo-v011-corrected/project "$work/objects"
python3 -B -m examples.facing_parcel exports/trazempo-v012/project "$work/parcel"
```

Vela faces the door and Oro faces the parcel from the beginning of their shots. Neither spins during a grip. In the third shot, Vela turns toward the workshop during the stationary opening beat (local frames 1–15), then walks and points forward. For the separate two-way motion study, see [Character profiles and half turns](facing.md).

Export the retakes to new files. To compare an original with its new 1080p24 cut, run:

```sh
python3 -B -m examples.facing_compare v011 exports/trazempo-v011-corrected/take.mp4 NEW_TAKE.mp4 "$work/compare-11"
python3 -B -m examples.facing_compare v012 exports/trazempo-v012/el-paquete-equivocado.mp4 NEW_FILM.mp4 "$work/compare-12"
```

The original is on the **left**, the retake on the **right**. `normal.mp4` keeps the full duration. `slow.mp4` presents two full-height crops at half speed, preserving all 72 exposures per excerpt. `before-after.png` compares the original reference instants (v0.11 frames 240 and 355, v0.12 frames 300 and 759). Comparisons are silent; use the full cuts for sound.
