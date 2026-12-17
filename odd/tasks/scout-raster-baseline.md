# Scout raster reference · e5ac1c3

macOS Apple Silicon, debug `scout-frames`, 1920×1080 RGBA8, 24 fps. Each fingerprint is SHA-256 of the ordered ASCII list of lowercase per-frame SHA-256 digests, one per line including the final LF. Compare on the same platform and toolchain; raster fingerprints are not portable golden files. Wall time includes pipe backpressure from the digest consumer. Peak RSS is for the renderer, not Python. Single-run timings are context, not thresholds.

| Project | Frames | Wall seconds | Peak RSS bytes | Fingerprint |
|---|---:|---:|---:|---|
| Hello Scout | 240 | 1.68 | 25706496 | `04c32124a6e2b547c4081c53edb4857c2e0dd63fcdcd4bb8428d780d2c2b11a9` |
| Jump 4 s | 96 | 0.45 | 33832960 | `9bbc815cf3453383759cd91675603ca1db72008c436966b71b9beb0b7c93351a` |
| Jump 8 s | 192 | 0.86 | 34029568 | `53ca049943d9f72cf03bce6619593bf03e6b1b5b3e8c43c7bbeb798e80958890` |
