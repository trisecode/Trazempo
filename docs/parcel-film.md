# El paquete equivocado

A local, editable one-minute sequence. Pip delivers a parcel to Oro’s workshop.
Oro expects a gear. The parcel squeaks.

## Rebuild the project

Run from the repository root with the offline Python SDK, the native graph
validator, FFmpeg and an installed Spanish macOS speech voice. Use a new
directory; the authoring script refuses to replace an existing project.

```sh
cargo build --locked --offline -p trazempo-pose --example validate_graph
export TRAZEMPO_GRAPH="$PWD/target/debug/examples/validate_graph"
PYTHONPATH=sdk/python:. python3 -B -m examples.parcel_film target/parcel-take
```

Open `target/parcel-take` in `trazempo-editor`. Use **Export MP4** for the
whole movie. Each `shotNN` directory also opens as a graph project. Local
voices and effects move with their shot; music stays on the global clock.
The script writes the dialogue timing and voice envelopes to standard output.
Mouth aperture follows the speaker’s measured energy, not phoneme recognition.
Rebuilding with another installed voice can change timing and sound.

## Cut sheet

Frame intervals exclude the end. Each cut starts at local frame zero. The six
shots use hard cuts, so no source frames or audio intervals overlap.

| Scene | Shot | Global frames | Stereo sample start | Action |
|---|---|---:|---:|---|
| Entrance | 01 | 0–192 | 0 | Pip arrives with the parcel |
| Entrance | 02 | 192–432 | 384000 | Vela opens the door |
| Workshop | 03 | 432–672 | 864000 | They enter and talk |
| Workshop | 04 | 672–960 | 1344000 | Oro receives and opens the box |
| Workshop | 05 | 960–1200 | 1920000 | The wrong item is revealed |
| Canal | 06 | 1200–1440 | 2400000 | Pip runs back for the right package |

The native timeline ends at sample 2,880,000 per channel (48 kHz). Decoded
MP4 comparisons measure encoded picture and sound. They do not measure
screen scan-out or acoustic latency.
