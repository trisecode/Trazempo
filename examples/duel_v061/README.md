# Salt duel · v0.6.1

The earlier takes remain separate. `duel_v061.py` builds a new editable 1920×1080, 24 fps, 8 s v3 scene; `duel_v061_motion.py` holds the exposure score and `duel_v061_art.py` dresses the study contours. The rust Courier carries a wind pennant; the jade Bearer carries the two-handed hammer. The camera holds the ground plane, using the v0.5 basin without contact flashes or trails.

| Exposure | Beat |
| ---: | --- |
| 0–38 | Both close; the Courier runs up, then checks the advance on the front heel. |
| 39–53 | The Bearer raises and drops the hammer. The Courier evades back, and steel touches the salt at 48. |
| 54–91 | The Courier steps back in, transfers weight, lands a straight punch on the breastplate at 84, and recoils. |
| 92–147 | The Bearer recovers into a shorter follow-up; the Courier ducks under it with the rib cage centered over the feet at 139. |
| 148–191 | They rise and step apart into moving guards. |

From the repository root, use the existing native validator and renderer:

```sh
umask 077
export PYTHONPATH=sdk/python:examples
python3 -B examples/duel_v061.py OUTPUT --validator target/debug/examples/validate_graph
python3 -B -m unittest discover -s examples -p test_duel_v061.py -v
python3 -B examples/duel_v061/prove.py
python3 -B examples/duel_v061/prove.py --media
```

`OUTPUT` and the optional `target/v061/duel-proof` must not already exist. The proof samples the native graph at 16 ticks per exposure and repeats sampling in reverse order. It checks heel/toe windows from `contacts.tsv`, rigid grip, joint reach and bend, wrist and ankle orientation, padded actor paint bounds, hammer floor clearance, the two evasion windows, and punch timing. The bundle includes `duel.mp4`, `half-speed.mp4`, both contact sheets and `metrics.txt` (sheet frame numbers are row-major). The dodge and slam clearance measurements bound the painted control hulls in those windows; they are not a scene-wide collision simulation. No GUI or rebuilt native binaries are required.
