# Trazempo greeting wave

Save the built-in robot wave, edit its timing or wrist correction independently, and reopen it as an animated SVG.

```sh
cargo run --offline -- save greeting
cargo run --offline -- load greeting > greeting.svg
```

Open `greeting.svg` in a browser. `save` requires a new directory and never overwrites an existing one. `load` leaves the saved files untouched. With no arguments, `cargo run --offline` still prints the original greeting SVG. Run `cargo run --offline -- --help` for usage. Offline runs require the locked dependencies to be in Cargo's local cache.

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

The reusable `trazempo-pose` crate loads the JSON with `Project::load`. `Project::rig`, `Project::action`, and `Project::adjustments` borrow the loaded data; pass those views, a time in seconds, and `Project::duration()` to `Action::evaluate` to seek without playing earlier frames. The CLI uses the fixed greeting artwork in `prototypes/pose.rs`; there is no editor or Python integration.
