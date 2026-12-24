# Trazempo v0.5 · Six-short baseline (S1)

Both takes match their references: **720 frames per take at 1920×1080, 24 fps**
(duel 192, rain 288, swing 240). From the repo root, run:

```sh
python3 -B apps/viewer/tests/check_organic_baseline.py
```

Use the original local exports, Python 3, `ffprobe` on `PATH`, and the prebuilt
`apps/viewer/target/debug/graph-frames`. The checker runs offline, opens no
window, and never rewrites the fixture or exports. Byte-exact raster comparison
was recorded on the macOS arm64 host in `baseline.json` using the binary at
base `cae5ac29ff596ec0838ddcbb905bb2adcefaa544`. The separate historical 816-frame
regression is not part of this command.

## What is pinned

- `exports/trazempo-{v042,retakes}/{duel,rain,swing}/project/graph.json` and the
  corresponding `<scene>.mp4` are hashed as stored. The graph's canvas, duration,
  and FPS are checked. Every original MP4 video frame has the expected dimensions
  and exact presentation timestamp: ticks `0, 512, …, (frames−1)×512`, in a
  `1/12288`-second time base. The checker also verifies the stream metadata.
- The raster hash is one SHA-256 over the concatenated stdout bytes of
  `graph-frames PROJECT`: tightly packed, top-down premultiplied RGBA8, sampled
  in order at `index / 24` seconds. The checker verifies the raw byte count as
  well. This is not a hash of decoded lossy MP4 pixels.

## Measured costs

| Take / scene | Nodes | Graph bytes | Extra geometry copies | Duplicate payload (est. B) | Raw wall (s) | Peak RSS (B) |
|---|---:|---:|---:|---:|---:|---:|
| v042 / duel | 591 | 314,296 | 74 | 15,490 | 1.59 | 27,262,976 |
| v042 / rain | 490 | 158,281 | 4 | 221 | 3.64 | 26,542,080 |
| v042 / swing | 1,902 | 848,076 | 21 | 4,505 | 1.22 | 20,758,528 |
| Retake / duel | 1,295 | 1,036,670 | 58 | 11,924 | 1.63 | 29,392,896 |
| Retake / rain | 1,641 | 761,099 | 170 | 25,122 | 3.70 | 28,377,088 |
| Retake / swing | 1,905 | 930,909 | 21 | 4,505 | 1.56 | 29,310,976 |

Graph bytes and node counts are exact. Geometry counts use exact equality of
compact UTF-8 `shape.geometry` JSON with sorted keys; no rounding or fuzzy
shape matching. Fill, stroke, transforms, and tracks are excluded. Extra copies
are `shapes − unique_geometries`. Payload estimates sum the compact geometry
value lengths, with the duplicate estimate counting copies beyond the first.
They are not net savings: reuse still needs references, and does not remove
node, style, or animation data.

Retake duel added 722,374 graph bytes while its estimated duplicate payload
fell by 3,566 B; that payload is only 1.2% of the retake graph. Rain added
602,818 B, of which only about 24,901 B is additional duplicate payload. Swing
added 82,833 B with no increase in duplicate payload. Exact duplicates alone do
not explain the growth or approach duel's 50% reduction target. Rain also has
the longest render in both takes despite having fewer nodes than swing.

## Reproduce a cost sample or a rejection

The fixture records one fresh debug renderer process per scene, sampled
sequentially. Time/RSS are observations, not pass/fail thresholds. The timed
command discards raw bytes so it excludes hashing, ffprobe, and encoding.
Substitute each take and scene to repeat:

```sh
renderer=apps/viewer/target/debug/graph-frames
project=exports/trazempo-v042/duel/project
shasum -a 256 "$renderer"
LC_ALL=C /usr/bin/time -l "$renderer" "$project" >/dev/null
```

To test rejection without touching an original, copy the checker, fixture,
binary, and first scene (`exports/trazempo-v042/duel`) into a fresh system temp
directory, preserving relative paths. Append a newline to the **copied**
`project/graph.json`, then run the copied checker. It exits 1 with empty stdout
and a `v042/duel: graph_sha256` mismatch on stderr before probing or rendering.
