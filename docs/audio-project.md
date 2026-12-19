# Read a project mix in Rust

With `trazempo-pose`'s default `persistence` feature, call `audio_project::load_mixer(project_dir)` to load [Python-authored mix settings](audio-mix.md) into the shared `audio_mix::Mixer`. Use `render_block(start, frames)` on that mixer for both preview and export consumers. This loader does not play audio or write an export.

## Run a local mix check

```sh
cargo run --locked --offline -q -p trazempo-pose --example mix_pcm -- PROJECT_DIR 412000 > /dev/null
```

The example renders exactly 412,000 stereo sample frames (8.583 seconds), starting at zero and padding with silence if needed. Stdout is raw 48 kHz interleaved signed 16-bit little-endian PCM, four bytes per frame, with no WAV header. Stderr reports the rendered length, timeline duration, pre-attenuation peak in PCM units, and constant output gain. A gain below `1` means the mixer reduced the entire mix to avoid clipping, not just the block where the peak occurred. The command above discards the PCM; use a player that accepts raw `s16le`, 48 kHz, two-channel input to listen locally.

## What the loader accepts

| Input | Behavior |
| --- | --- |
| No `audio.json` in a real project directory | `Ok(None)`. A present, valid empty sidecar instead produces a silent mixer. |
| Python v1 sidecar | Strict JSON, up to 1 MiB. Controls and fades default as in Python. Bindings play at their saved `start`; the loader does not retime them or read `graph.json`. |
| Prepared WAVs | Every declared asset is checked, including unused and muted ones. The path is derived as `audio-assets/<lowercase-sha256>.wav`. Only canonical 44-byte-header 48 kHz stereo PCM16 WAVs are accepted. |
| Wrong, missing or linked input | An error, never a partial mix. The project directory, sidecar, media directory and WAVs must not be symlinks. Load from a stable project tree, not one being rearranged concurrently. |

The loader needs a local `/usr/bin/shasum` for projects with prepared assets. It checks the exact in-memory bytes that it decodes and does not use the network or access original media. At most 128 distinct prepared WAVs totaling 128 MiB are checked per project; assets with the same digest share one decoded buffer. Mix preflight is limited to 64 million summed clip and binding frames (including inaudible placements for the budget), and 16 million estimated audible clip/block visits. Long silent gaps do not count toward that work.
