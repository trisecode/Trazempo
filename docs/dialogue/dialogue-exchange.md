# Pip and Vela at the twilight pavilion (S8)

One continuous, fixed 1920×1080 two-shot, 132 exposures at 24 fps (5.50 s).
Pip opens, Vela silently tips her head and smiles before answering, then Pip
comes in over the end of her line. Both settle back into eye contact. The
staging is new; the character art and mouth profiles are from the existing cast.

**This is a montage of supplied Spanish narration, not newly recorded dialogue.**
No full passage is repeated. The last line is the first item in Pip's later
footwear list, presented here as a short reply. Source WAVs are read-only.

| Root / clip ID | Excerpt | Source WAV suffix | Source `[start, end)` at 48 kHz | Timeline start (zero-based frame) |
| --- | --- | --- | ---: | ---: |
| `pip` / `pip-start` | La carrera empieza. | `narrador` | `[0, 60480)` | 8 |
| `vela` / `vela-rhythm` | Cada pisada marca el ritmo. | `mujer` | `[72000, 152640)` | 51 |
| `pip` / `pip-shoes` | Zapatillas ligeras. | `narrador` | `[162240, 230400)` | 81 |

## Editable handoff and local export

From the repo root, with the supplied WAVs and cached native binaries:

```sh
umask 077; source target/v08/env.sh
mkdir -p target/v010/exchange
PYTHONPATH=sdk/python python3 -B -m examples.dialogue_exchange target/v010/exchange/project
"$TRAZEMPO_GRAPH" target/v010/exchange/project
```

Use a fresh project path each time. It contains `graph.json`, `graph-edits.json`,
`audio.json`, verified prepared WAVs under `audio-assets/`, and a v1
[`dialogue.json`](../dialogue.md). The actor roots above match the graph; clips
stay on separate `voice-pip` and `voice-vela` tracks. Mark IDs are stable within
each clip for these inputs and use absolute source samples. `build_exchange`
returns the four editable SDK objects. The graph bakes T5's slice-specific
proposals using T6, with T2 gaze/blink/expressions and hand-keyed head turns.
Vela's graph reflects the existing art and rig, including the baked mouths;
no new editor behavior or runtime flip is required.

The local, ignored `target/v010/exchange/prove.py` renders the same graph with
each actor's speech disabled in turn (`--without pip` or `--without vela`).
The option also mutes that actor's voice track and omits their bindings from
the control companion. The proof compares native RGBA frames and mixes each
control with `mix_pcm`; FFmpeg encodes the viewing artifacts in fresh scratch:

```sh
scratch=$(mktemp -d "${TMPDIR:-/tmp}/trazempo-s8.XXXXXX")
PYTHONPATH=sdk/python:. python3 -uB target/v010/exchange/prove.py target/v010/exchange/project "$scratch"
ffmpeg -hide_banner -nostdin -i "$scratch/pip-vela-exchange.mp4" -map 0:v:0 -map 0:a:0 -f null -
```

## Evidence and limits

- Disabling Pip changed only Pip's mouth region in 59 frames; disabling Vela
  changed only Vela's in 37. Outside their own clips the picture was identical
  to their controls, including 29 Pip and 48 Vela frames while the other
  actor's stem and mouth were active. All pixels outside the respective mouth
  boxes matched across all 132 frames for each comparison.
- Mix and stems were digitally silent across frames 39–49. Vela's upper face
  differs between frames 40 and 49; her speech-disabled control matches both.
- Both mouths differ simultaneously in frames 82–88. Isolated post-gain stems
  both exceed the −38 dBFS RMS gate for 110 ms (100 ms continuous plus 10 ms),
  within `[168000, 172800)` and `[175200, 175680)` at 48 kHz. Frames 84–87
  each intersect gated overlap and show both mouths. The stem sum matches the
  full PCM mix to within one PCM16 count; mix peak is about −1.06 dBFS.
- The 3×2 sheet shows frames 20, 40, 60, 85, 105 and 127 in that order. The MP4
  decodes to 132 pictures with 48 kHz stereo AAC. The gate measures signal
  activity, not intelligibility or lip-marker error. This take uses automatic
  proposals, not T6's close-up corrections; final sync and editor checks are
  separate T9/T7 work.
