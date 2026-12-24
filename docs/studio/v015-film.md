# v0.15 · S2 — The Last Lantern

A lighthouse keeper can't relight a beacon, so it gives its own lamp to the current. A stranded ferry follows the moving light home. The film is dialogue-free: cut-paper shapes, a restrained dusk-to-dawn palette and synthetic brass signals and mechanical Foley. No A6 footage, third-party media, private recordings, reference folders or participant data are inputs. It uses the existing graph, hard-cut sequence and global-audio formats.

The [script](../../examples/v015_film/script.md) and [timed storyboard](../../examples/v015_film/board.txt) were authored and the silent animatic generated before final picture and sound. Open `target/v015-film/animatic.html` in a browser and press **Play**, or scrub. It uses the 16 timed panels and stops at **4:00**. To watch the final film, open the **directory** `target/v015-film/project` in `trazempo-editor` and press **Play**. The animatic is not the final picture.

The [freeze manifest](../../examples/v015_film/freeze.json) records **1920×1080, 24 fps, 5,760 frames**, source digests and half-open shot lengths, **15 hard cuts** and **39 cues**. `cuts` and shot `start` are absolute frame indices. Cue `frame` is shot-local; `sample` is the absolute first stereo sample frame at **48,000 Hz** (exactly 2,000 samples per picture frame); `samples` is the cue length. The 39 clips use 32 content-addressed WAVs. The timeline runs to **11,520,000** sample frames, including deliberate silence. All paths in the generated sequence and lock are relative to its root.

## Reproduce from the repository root

Use Python 3.9+ and the repository's native `validate_graph`. If it hasn't been built, run `cargo build --locked --offline --release --example validate_graph`. Use fresh output names when repeating the commands; both authoring tools reject existing output. Native evidence below used the unmodified editor and pose code from `bd2a0561287b0bb70978e6ec7d8247f586d04ac7`, and FFmpeg/ffprobe 9.0.2.

```sh
export PYTHONPATH=sdk/python TRAZEMPO_GRAPH="$PWD/target/release/examples/validate_graph"
mkdir -p target/v015-film
python3 -B -m examples.v015_film.animatic target/v015-film/animatic.html
python3 -B -m examples.v015_film.generate --validator "$TRAZEMPO_GRAPH" target/v015-film/project
python3 -B -m examples.v015_film.generate --validator "$TRAZEMPO_GRAPH" target/v015-film/regenerated
python3 -B -m unittest examples.v015_film.test_film
```

The native probe is evidence code, not an engine patch. Build it as a viewer example in a scratch copy, using a local Skia binary archive and cached Cargo dependencies. `SKIA_ARCHIVE` should be the absolute path to a compatible local archive (the run used `target/v014-play-t2/runs/skia.tar.gz`).

```sh
film="$PWD/target/v015-film"
mkdir -p "$film/native-source" "$film/cargo-home" "$film/proof"
git archive bd2a0561287b0bb70978e6ec7d8247f586d04ac7 apps/viewer crates/trazempo-pose Cargo.toml Cargo.lock | tar -xf - -C "$film/native-source"
cp examples/v015_film/probe.rs "$film/native-source/apps/viewer/examples/v015-film-probe.rs"
cp -cR "$HOME/.cargo/registry" "$film/cargo-home/registry"  # macOS copy-on-write; once per scratch workspace
CARGO_HOME="$film/cargo-home" CARGO_TARGET_DIR="$film/cargo" SKIA_BINARIES_URL="file://$SKIA_ARCHIVE" \
  cargo build --locked --offline --release --manifest-path "$film/native-source/apps/viewer/Cargo.toml" \
  --example v015-film-probe --features skia-safe/no-compile
probe="$film/cargo/release/examples/v015-film-probe"
"$probe" "$film/project" "$film/proof"
"$probe" "$film/project" "$film/proof" --device  # optional macOS audio-device smoke
python3 -B -m examples.v015_film.verify "$film/project" "$film/regenerated" "$film/proof/mix.s16le"
ffmpeg -nostdin -v error -n -pattern_type glob -i "$film/proof/frame-*.ppm" \
  -vf "select='between(n,1,16)',scale=480:270,tile=4x4:padding=3:margin=3:color=0x122935" \
  -frames:v 1 -update 1 "$film/proof/contact.png"
ffmpeg -nostdin -v error -n -f s16le -ar 48000 -ac 2 -i "$film/proof/mix.s16le" -c:a pcm_s16le "$film/proof/mix.wav"
```

## Observed

- Three CLI tests passed. A Node smoke check exercised all 16 animatic panel starts, the stop at 240 s, and seeking to the first cut. It exercised the page script with a stub DOM, not a browser screenshot.
- All **51 files** in each of two independent project generations matched the frozen manifest and each other. The native loader and editor preview preflight accepted the sequence. The native montage renderer sampled the first, middle and last exposures of every shot, checking ownership and non-identical adjacent samples. `proof/contact.png` shows the 16 middle exposures in order; `proof/opening.png` shows the title. `proof/frame-*.ppm` includes 18 full-resolution frames, including frames 0 and 5759.
- The native PCM matched all cue WAV bytes at their declared placements and silence everywhere else. Peak was **8,190 PCM units** without attenuation; ffprobe read **240.000000 s**, PCM16 stereo at **48 kHz**. The macOS sequence audio device cursor advanced across the first cut (sample 576,000) and the ratchet cue (720,000) in a short smoke run. This was not a four-minute on-screen playback or a sync measurement.
- Option B is unchanged. No long-film performance, recovery or exported-movie fidelity verdict is claimed here (S3–S6).
