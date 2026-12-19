# Prepare portable audio assets offline

Use `trazempo.audio_assets` to turn an explicit local WAV or MP3 into a project-ready WAV. Preparation and relinking publish a **new one-asset bundle** and return a detached record. They never overwrite an original, an existing bundle, or any project manifest. A legacy project without audio needs no changes.

## Prepare, check, relink

```python
from dataclasses import asdict
from trazempo.audio_assets import check_audio_assets, prepare_audio_asset, relink_audio_asset

asset = prepare_audio_asset("recordings/footstep.wav", "scratch/step", asset_id="step-1")
record = asdict(asset)  # Proposed T3 asset entry; this API does not write audio.json.
status = check_audio_assets("scratch/step", [asset])[asset.id]
assert status.prepared == "ready"

# Keep the same logical ID; choose a different, nonexistent destination.
new_asset = relink_audio_asset(asset, "scratch/relinked", source="recordings/new-step.mp3")
```

The destination's parent must already exist. Preparation and relinking require Python 3.9+ and an installed `ffmpeg` on `PATH` with local `file` input support; checks and prepared PCM do not. The SDK opens the original read-only. FFmpeg reads the seekable descriptor through `/dev/fd/0` on macOS or the absolute local path on systems without `/dev/fd`. The input demuxer is fixed to WAV or MP3; the FFmpeg `fd` protocol is not required. No source copy is written to scratch. URLs, share syntax, `..` path segments and symlink input files are rejected. Use trusted local parent directories and an original that is not being edited during preparation.

The RIFF extent must match the WAV file size and contain every chunk. MP3s may have zero-byte padding before or after ID3v2 tags. For padded inputs, FFmpeg starts at the validated first MPEG Layer III frame on the same seekable source, preserving Xing/Info gapless decoding. Ambiguous prefixes (including untagged padding), free-format headers and streams shorter than their Xing/Info byte or frame declarations are rejected before decoding. An MP3 without a length declaration can still be missing complete tail frames without showing a decoder error.

`check_audio_assets(project, records)` reports each ID's prepared status as `ready`, `missing`, or `corrupt` (including unreadable files or checksum, header, or frame-count mismatch). With no records it returns `{}` without opening files. `check_sources=True` also checks the recorded originals by hash; leave it off for untrusted or copied projects. A missing or changed original does not invalidate usable prepared PCM. If the original is still byte-for-byte the same, omit `source` to relink from it. A changed original needs explicit replacement; a missing original needs locating or replacing. A failed relink leaves existing files untouched.

## Proposed T3 / Rust asset entry

| JSON field | Required value |
|---|---|
| `id` | Case-sensitive string matching `[A-Za-z0-9_-]{1,64}`; unique among a project's assets. Clips refer to this ID, not a filename. |
| `prepared_sha256` | 64 lowercase hex characters; SHA-256 of the entire prepared WAV, including its header. |
| `sample_frames` | Integer `1..=1073741814` (fits `u32`); counts stereo sample frames, not individual samples or video frames. |
| `source_path` | Absolute local path on the authoring OS; external relink hint only. It may not exist on another machine. Never open it for playback or export. |
| `source_sha256` | 64 lowercase hex characters; SHA-256 of the original input bytes. |

Derive the relative path `audio-assets/<prepared_sha256>.wav`; never accept a stored path override or follow symlink asset entries. The WAV has a 44-byte little-endian RIFF/WAVE header, a 16-byte PCM format chunk (tag 1, two channels, 48,000 Hz, 192,000 bytes/s, 4-byte block alignment, 16 bits) and one data chunk of exactly `sample_frames * 4` bytes. The data is interleaved signed PCM16, left then right, without tags or trailing chunks. Existing prepared bytes are immutable by convention: a content change gets a new path. Different FFmpeg builds may produce different PCM for the same source; verify the prepared hash rather than assuming it can always be reproduced.

T3 should copy only validated prepared bytes into a new staged project, reuse identical hashes there, and retain the detached records in the optional `audio.json` v1. Switch an existing ID to a relinked record only after validating all clip ranges against its new `sample_frames` (a replacement can be shorter). No track, clip, manifest, mixer, or project-loading changes are made here.
