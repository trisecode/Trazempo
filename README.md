# Trazempo Studio

Start with the [documentation index](docs/README.md) to find a guide by topic. For current graph editing and export, see the [viewer guide](apps/viewer/README.md). The greeting workflow below describes the earlier CLI and Python examples, not the full studio.

## Repository map

| Path | Start here for |
| --- | --- |
| [`apps/`](apps/) | Native viewer, editor, and rendering tools. |
| [`crates/`](crates/) | Rust libraries shared by the CLI and tools. |
| [`sdk/`](sdk/) | Python authoring SDK. |
| [`examples/`](examples/) | Runnable scripts and reference scenes. |
| [`tests/`](tests/) | Project-level regression tests. |
| [`docs/`](docs/README.md) | Topic guides for authoring, editing, and export. |
| [`docs/studio/`](docs/studio/README.md) | Studio baseline, roadmap, research, and acceptance tests. Start here when continuing studio development. |
| [`odd/`](odd/) | [Task records](odd/tasks/) for implementation work. |

## Trazempo greeting wave

Save the built-in robot wave, edit its timing or wrist correction independently, and reopen it as an animated SVG.

```sh
cargo run --offline -- save greeting
cargo run --offline -- load greeting > greeting.svg
```

Open `greeting.svg` in a browser. `save` requires a new directory and never overwrites an existing one. `load` leaves the saved files untouched. With no arguments, `cargo run --offline` still prints the original greeting SVG. Run `cargo run --offline -- --help` for usage. Offline runs require the locked dependencies to be in Cargo's local cache.

## Program and retime a wave in Python

Run [the wave example](examples/wave.py) with Python 3.9+ and an existing `pose` executable. The SDK uses only the standard library and never invokes Cargo or a shell.

```sh
scratch=$(mktemp -d)
export CARGO_TARGET_DIR="$scratch/target"
cargo build --locked --offline --bin pose  # Skip if you already have pose.
export PYTHONPATH=sdk/python PYTHONDONTWRITEBYTECODE=1
python3 examples/wave.py --pose "$CARGO_TARGET_DIR/debug/pose" "$scratch/wave"
```

Open `$scratch/wave/preview.svg` to view the 4-second version. `wave-2s` and `wave-4s` are separate projects. Their `edits.json` files are identical, so the wrist correction adds +30° at 1 second in the first version and 2 seconds in the second.

In your own script, import `Scene` and `render_svg` from `trazempo`. This snippet reuses the scratch directory and binary from above:

```python
import os
from pathlib import Path
from trazempo import Scene, render_svg

build = Path(os.environ["CARGO_TARGET_DIR"])
pose = build / "debug" / "pose"
scene = Scene("scout", "wave", [(192, 171), (0, -45), (0, -35)], duration=2)
scene.set_rotation("shoulder", [(0, 50), (0.5, 20), (1, 50)])
first = scene.save(build.parent / "script-2s", pose=pose)
scene.duration = 4
second = scene.save(build.parent / "script-4s", pose=pose, edits_from=first)
svg = render_svg(second, pose=pose)  # SVG bytes from `pose load`.
```

- Set `shoulder`, `elbow`, and `wrist` tracks in any order, using `(normalized_time, degrees)` pairs in increasing time order. Unset tracks stay empty.
- Pass `edits=[...]` using the edit objects below, or `edits_from=previous_project` to copy only its `edits.json` byte-for-byte. If that file is absent, it stays absent in the new version.
- Save into a new directory whose parent already exists. The SDK writes and validates the complete project with `pose load` on the destination filesystem, then publishes it in one atomic rename. Encoding, writing, or validation errors leave no partial destination; `PoseError` carries the renderer's diagnostic.
- A validated save raises `FileExistsError` if the destination already exists, even if it is empty. Publishing requires an atomic no-overwrite rename (macOS, Linux, or Windows); if unavailable, the save fails without publishing.

## Export the Hello Scout short

[The short example](examples/short.py) saves a ten-second Scout wave with a separate wrist correction and exports it at 1920×1080, 24 fps. It needs Python 3.9+, FFmpeg with `libx264` on `PATH`, and the prebuilt `pose` and `scout-frames` binaries. From the repository root:

```sh
scratch=$(mktemp -d)
export CARGO_TARGET_DIR="$scratch/target"
cargo build --locked --offline --bin pose
cargo build --locked --offline --manifest-path apps/viewer/Cargo.toml --bin scout-frames
PYTHONPATH=sdk/python python3 -B examples/short.py \
  --pose "$CARGO_TARGET_DIR/debug/pose" \
  --renderer "$CARGO_TARGET_DIR/debug/scout-frames" \
  "$scratch/hello-scout"
```

If the binaries are already built, skip the build commands and pass their paths instead. The output directory must not exist; the example publishes it only after both exports succeed and never overwrites it. Keep the generated media outside Git.

- `$scratch/hello-scout/project/` contains `scene.json` and the independent `edits.json` wrist correction, which peaks at 7.5 seconds.
- `$scratch/hello-scout/frames/frame-000.png` through `frame-239.png` are the 240 lossless RGBA frames.
- `$scratch/hello-scout/hello-scout.mp4` is the ten-second H.264 movie (`yuv420p`).

## Run without Cargo

The standalone prototype renders the built-in greeting and runs the six original tests. Save and load still require Cargo.

```sh
tmp=$(mktemp -d)
rustc --edition 2024 --test prototypes/pose.rs -o "$tmp/tests" && "$tmp/tests"
rustc --edition 2024 -D warnings prototypes/pose.rs -o "$tmp/pose"
"$tmp/pose" > "$tmp/greeting.svg"
```

## Retime or remove the correction

- In `greeting/scene.json`, change `duration` from `2.0` to `4.0` and load again. The original and corrected panels now loop in 4 seconds. The retimed panel always takes twice as long. The +30° wrist correction still peaks halfway through each corrected loop.
- In `greeting/edits.json`, change the midpoint angle from `30.0` to another value and load again. Replace the edits with `[]` (or move `edits.json` out of the directory) to restore the base movement without changing the scene.

## Saved files

| File | Contents |
| --- | --- |
| `scene.json` | An object with `character` and `action` IDs, `duration` in seconds, three parent-relative `[x, y]` `pivots`, and three `rotation` tracks in shoulder, elbow, wrist order. |
| `edits.json` | Optional array of edit objects. Each has `character`, `action`, a `joint` string (`"shoulder"`, `"elbow"`, or `"wrist"`), and a `rotation` track. Only edits matching both scene IDs affect the wave. |

Tracks contain `[normalized_time, degrees]` pairs with strictly increasing times from 0 to 1 inclusive. Empty tracks contribute no rotation. Numbers must be finite: duration is 0.001–3600 seconds, coordinates are within ±10000, and angles within ±3600°. IDs use 1–64 ASCII letters, digits, hyphens, or underscores. Each file is limited to 1 MiB, with at most 32 edits and 256 keys per track. Bad input exits with an error on stderr and no SVG on stdout.

The reusable `trazempo-pose` crate loads the JSON with `Project::load`. `Project::rig`, `Project::action`, and `Project::adjustments` borrow the loaded data; pass those views, a time in seconds, and `Project::duration()` to `Action::evaluate` to seek without playing earlier frames. The CLI and Python SDK both use the fixed greeting artwork in `prototypes/pose.rs`; there is no editor.

## Character motion (v0.2)

`scene.json` can include a `motion` object. Each optional channel (`x`, `y`, `rotation`, `scale`, `opacity`, `shoulder`, `elbow`, `wrist`) holds `[normalized_time, value, outgoing_curve]` keys. Curves are `linear`, `hold`, `ease_in`, `ease_out`, `ease_in_out` or `{"bezier":[x1,y1,x2,y2]}`. Times increase strictly in [0,1]. A joint channel replaces that joint's base rotation before local corrections. Translation is relative to the drawing, angles are unwrapped degrees, scale is uniform and opacity is in [0,1].

`edits.json` still accepts joint edits. For a body offset, use e.g. `{"character":"scout","action":"jump","property":"x","delta":[[0,0],[0.5,10],[1,0]]}`. Body properties are `x`, `y`, `rotation`, `scale` and `opacity`. Corrections interpolate linearly and follow normalized time. Use `Project::sample` for the composed animation; the legacy `pose load` SVG validates the project but previews only its v0.1 tracks.

### Author in seconds

`scene.set_keyframes('rotation', [(0, 0, 'ease_in_out'), (2, 360, 'hold')])` converts seconds to normalized time at authoring. Changing `scene.duration` afterwards stretches all channels, including legacy `set_rotation` keys and manual edits. Run `PYTHONPATH=sdk/python python3 -B examples/jump.py --pose target/debug/pose target/scout-v02` after rebuilding `pose`. The new folder contains `jump-4s` and `jump-8s` with identical corrections.

## License

Trazempo is licensed under the [Apache License 2.0](LICENSE). Copyright 2026 Trisecode. Third-party audio sources and their licenses are listed in [`audios/manifest.json`](audios/manifest.json); the audio files are not distributed here.
