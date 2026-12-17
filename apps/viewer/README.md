# Compare the Trazempo Scout on Metal

Skia used less time and process peak RSS than Vello for this small offscreen wave on an Apple M5. Both rendered the same corrected poses on Metal. This is a latency comparison **with CPU readback**, not a desktop backend decision or a GPU-throughput claim.

## Reproduce on a Mac

Run from the repository root with a Metal-capable Mac, Rust/Cargo, Xcode command-line tools, and Python 3.9+. The viewer is a standalone Cargo workspace: its lockfile and graphics dependencies do not affect the root pose CLI or Python SDK. The first build needs access to crates.io and the rust-skia GitHub binary cache. Tested on Apple silicon with Rust 1.100.1, Vello 0.12.1 / wgpu 30.0.2, and skia-safe 0.159.0 (Ganesh). The Skia features match a published prebuilt archive; GL is enabled for that archive, but neither renderer uses it. Non-macOS and software fallback are not supported by this benchmark.

```sh
scratch=$(mktemp -d)
export CARGO_TARGET_DIR="$scratch/target"
cargo build --locked --bin pose
PYTHONPATH=sdk/python PYTHONDONTWRITEBYTECODE=1 \
  python3 examples/wave.py --pose "$CARGO_TARGET_DIR/debug/pose" "$scratch/wave"

cargo build --locked --release --manifest-path apps/viewer/Cargo.toml --bin viewer-bench
bench="$CARGO_TARGET_DIR/release/viewer-bench"
project="$scratch/wave/wave-2s"
(
  for mode in vello skia skia vello vello skia; do
    /usr/bin/time -l "$bench" "$mode" "$project" || exit
  done
) && "$bench" compare "$project"
```

`vello` and `skia` time one renderer each; `compare` reads both outputs and reports pixel differences without timing. An existing Python-authored project directory can stand in for `wave-2s`. Nothing is written to the project. Use the `maximum resident set size` field (bytes) from each `/usr/bin/time -l` run, not the `peak memory footprint` field.

## Measured release results

Apple M5 (Mac17,3, 24 GiB), macOS 27.2.1 (26B131), Python SDK `examples/wave.py` 2-second wave with the midpoint +30° wrist correction. Rows are in process launch order.

| Renderer | Mean (ms) | Median (ms) | p95 (ms) | Peak RSS (bytes) |
| --- | ---: | ---: | ---: | ---: |
| Vello / wgpu Metal | 0.722 | 0.558 | 1.163 | 36,962,304 |
| Skia / Ganesh Metal | 0.385 | 0.373 | 0.434 | 26,869,760 |
| Skia / Ganesh Metal | 0.571 | 0.416 | 1.102 | 26,902,528 |
| Vello / wgpu Metal | 0.570 | 0.549 | 0.680 | 37,126,144 |
| Vello / wgpu Metal | 0.549 | 0.530 | 0.668 | 36,765,696 |
| Skia / Ganesh Metal | 0.377 | 0.366 | 0.432 | 26,968,064 |

**Fidelity:** Across all 240 frames at 640 × 640 px, mean absolute RGBA8 channel error was **0.1425/255**. **0.3803%** of pixels differed by more than 16 in at least one channel, and the largest single-channel error was **128/255**. The average is small, but the renderers are not pixel-identical. The comparison is against each other, not a golden image or the browser SVG.

### What the numbers include

- Both paths use the same 240 evenly spaced samples across one loop (including the start, not the duplicate end), the same shared vector drawing, and 30 untimed warmup frames selected across that loop. Loading, pose evaluation, initialization, and warmup are outside the per-frame timer.
- Each timed frame encodes/draws, submits, and waits for CPU-visible RGBA8. Vello uses area antialiasing and copies its mapped staging rows into a reusable packed buffer; Skia uses Ganesh path antialiasing and synchronous `read_pixels` into a reusable packed buffer. Both compare opaque top-down pixels, but AA behavior and readback costs need not match.
- Each timing run uses a fresh process and only one GPU backend. RSS includes initialization and host resources. It is not GPU memory usage. Neither path presents a window, measures GPU timestamps, or pipelines in-flight frames; the numbers apply only to this scene, size, and machine.

## Reuse in the desktop viewport

`Wave::load` and `Wave::sample(seconds)` reuse the engine's project loader, evaluator, matching adjustments, and world transforms. Keep one `Skia` or `Vello` renderer at the desired `Canvas` pixel size; call `render(&frame)` for top-down, tightly packed RGBA8 until the next render or resize. The panel letterboxes to fit a nonsquare canvas. The desktop layer can control the clock, stepping, sizing, and presentation without reimplementing Scout geometry or pose math. No window or editing is included here.

```sh
cargo fmt --manifest-path apps/viewer/Cargo.toml -- --check
cargo test --locked --manifest-path apps/viewer/Cargo.toml
cargo clippy --locked --manifest-path apps/viewer/Cargo.toml --all-targets -- -D warnings
```
