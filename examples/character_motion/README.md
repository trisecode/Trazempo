# Courier motion study

Run these from the repository root with the Python SDK, cached `trazempo_pose` Rust library, prebuilt `validate_graph` and `graph-frames`, FFmpeg (`libx264`) and ffprobe. Nothing opens a window or fetches dependencies.

```sh
# Generate a single editable v3 scene in a new directory.
PYTHONPATH=sdk/python:examples python3 -B examples/character_motion.py \
  target/v07/motion/project --validator target/debug/examples/validate_graph --study default

# Native checks only, with automatically cleaned system-temp fixtures.
PYTHONPATH=sdk/python:examples python3 -B examples/character_motion/prove.py

# Native checks, rendered comparisons and decoded video checks. Choose a new directory.
PYTHONPATH=sdk/python:examples python3 -B examples/character_motion/prove.py target/v07/motion/recheck
```

`--study` selects `default`, `repeat-walk` (two complete walk cycles) or `retime-run` (36 instead of 22 frames for the run). If the newest cached Rust library does not match your toolchain, supply `prove.py --rlib PATH` with a matching cached library. The validator and renderer are read from `target/debug/examples/validate_graph` and `apps/viewer/target/debug/graph-frames`.

The probe measures the named heel, toe and wrist origins in native `Graph::sample` against each compiled `Contact.point`, including both ends and 63 interior points of every positive-length contact. It also checks reverse seeks, endpoint holds, four-limb reach clamps, floor support, clearance during open flight intervals, and continuity at beat and gait-step joins. The variants must match the default contact and flight phases and the world landmarks after aligning horizontal travel. These checks use finite samples, not continuous collision detection; the contact and floor tolerance is 1 px. The wrist is the semantic hand contact, not the drawn knuckle tip.

The proof directory contains `metrics.txt`, the input graphs and probe manifests, one 1280×700 / 24 fps MP4 per study, and two comparison sheets. Frame indices in the report are zero-based. Read both sheets top to bottom: default, repeated walk, retimed run. Read `actions.png` left to right in score order; read `gaits.png` as first walk cycle, last walk cycle, run stance, first flight, second flight. The sheets follow the courier horizontally; videos retain the fixed canvas and floor ticks.
