# Editor v0.4 raster baseline (S1)

Run `python3 -B apps/viewer/tests/check_editor_baseline.py` from the repo root
with prebuilt debug `graph-frames`, `scout-frames`, and `validate_graph`. The
checker authors cartoon, chart and stickman and copies all three Scout fixtures
in temporary directories. It does not read the original exports or update this
fixture. Byte-exact raster comparisons target the baseline macOS Apple Silicon
platform and toolchain.

- Graph references: `exports/trazempo-v03/{cartoon,chart,stickman}/png/000.png`
  through `095.png`, decoded to top-down, tightly packed RGBA8 (1920×1080).
  The decoded bytes matched the premultiplied output of `graph-frames`. Frames
  are in presentation order, sampled at `index / 24` seconds. The owl retains
  every frame's SHA-256; other styles retain the SHA-256 of the ordered ASCII
  per-frame digests, with one LF after each lowercase digest, including the last.
- Owl metadata: `exports/trazempo-v03/cartoon/project`. The fixture lists all
  node IDs and effective pivots, including the default `[0, 0]` when not authored.
  `graph-edits.json` is absent, distinct from a present file with no adjustments.
  Wing group IDs are `wing--1` (left, `[-127, -230]`) and `wing-1` (right,
  `[127, -230]`), both children of `owl`. Pivots are node-local pixels, not
  canvas positions. Positive X goes right, positive Y down; positive rotation
  is clockwise in degrees. Parent transforms compose after the local transform.
- Scout references: counts and aggregate SHA-256 values from
  `odd/tasks/scout-raster-baseline.md` (`d5d930c`), with the same digest ordering.
