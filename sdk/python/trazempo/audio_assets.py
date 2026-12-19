"""Prepare detached project audio assets using an installed, offline FFmpeg."""

from contextlib import contextmanager
from dataclasses import dataclass
import errno
from hashlib import sha256
import os
from pathlib import Path, PurePosixPath, PureWindowsPath
import re
import stat
import struct
import subprocess
from tempfile import TemporaryDirectory
from typing import Iterable, Optional

from . import _Path, _publish_project

__all__ = ["AudioAsset", "AudioAssetError", "AudioAssetStatus", "check_audio_assets",
           "prepare_audio_asset", "relink_audio_asset"]

_RATE = 48000
_FRAME_BYTES = 4
_MAX_FRAMES = (0xffffffff - 36) // _FRAME_BYTES
_MEDIA = "audio-assets"
_SOURCE_ERROR = "audio source must be a local WAV or MP3 path"


class AudioAssetError(RuntimeError):
    """FFmpeg could not prepare an asset, or the original has changed."""


def _validate_id(asset_id: str) -> None:
    if not isinstance(asset_id, str) or not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", asset_id):
        raise ValueError("invalid audio asset id; expected [A-Za-z0-9_-]{1,64}")


def _local_path(value: _Path) -> Path:
    raw = os.fspath(value)
    path = Path(raw)
    if (not raw or raw.startswith(("//", "\\\\")) or "\x00" in raw or ".." in path.parts
            or ":" in raw[len(path.drive):] or (path.drive and not path.is_absolute())):
        raise ValueError("expected a local path without traversal")
    return path.absolute()


def _source_hint(value: str) -> None:
    # A copied project can retain the original's path even on another OS.
    if not isinstance(value, str) or value.startswith(("//", "\\\\")) or "\x00" in value:
        raise ValueError(_SOURCE_ERROR)
    windows = re.match(r"[A-Za-z]:[\\/]", value)
    path = PureWindowsPath(value) if windows else PurePosixPath(value)
    if (not path.is_absolute() or ".." in path.parts or ":" in value[len(path.drive):]
            or path.suffix.lower() not in {".wav", ".mp3"}):
        raise ValueError(_SOURCE_ERROR)


@dataclass(frozen=True)
class AudioAsset:
    """Detached record: the logical ID is independent of the prepared bytes."""

    id: str
    prepared_sha256: str
    sample_frames: int
    source_path: str
    source_sha256: str

    def __post_init__(self) -> None:
        _validate_id(self.id)
        for digest in (self.prepared_sha256, self.source_sha256):
            if not isinstance(digest, str) or not re.fullmatch(r"[a-f0-9]{64}", digest):
                raise ValueError("audio asset digests must be lowercase SHA-256 hex")
        if type(self.sample_frames) is not int or not 1 <= self.sample_frames <= _MAX_FRAMES:
            raise ValueError(f"audio asset sample_frames must be an integer in [1, {_MAX_FRAMES}]")
        _source_hint(self.source_path)

    @property
    def prepared_path(self) -> str:
        """Relative POSIX path, derived exclusively from the validated digest."""
        return f"{_MEDIA}/{self.prepared_sha256}.wav"


@dataclass(frozen=True)
class AudioAssetStatus:
    """Each checked file is ready, missing, or corrupt; None means unchecked."""

    prepared: str
    source: Optional[str] = None


@contextmanager
def _regular_file(path: Path, *, buffering=-1):
    # No symlink leaf or special file. Nonblocking open avoids waiting on FIFOs.
    flags = os.O_RDONLY | getattr(os, "O_NONBLOCK", 0) | getattr(os, "O_NOFOLLOW", 0)
    if not stat.S_ISREG(path.lstat().st_mode):
        raise ValueError("expected a regular audio file")
    with os.fdopen(os.open(path, flags | getattr(os, "O_BINARY", 0)), "rb", buffering) as stream:
        if not stat.S_ISREG(os.fstat(stream.fileno()).st_mode):
            raise ValueError("expected a regular audio file")
        yield stream


def _digest(stream) -> str:
    digest = sha256()
    for block in iter(lambda: stream.read(1024 * 1024), b""):
        digest.update(block)
    return digest.hexdigest()


def _check_wav_length(stream, size):
    header = stream.read(12)
    if header[:4] not in (b"RIFF", b"RIFX") or header[8:] != b"WAVE":
        return
    order = "little" if header[:4] == b"RIFF" else "big"
    end = 8 + int.from_bytes(header[4:8], order)
    # FFmpeg may read beyond a short RIFF boundary. Do not let the decoder
    # consume bytes outside the container that was checked here.
    if end < 12 or end != size:
        raise AudioAssetError("truncated WAV: invalid RIFF length")
    while stream.tell() < end:
        chunk = stream.read(8)
        length = int.from_bytes(chunk[4:], order)
        if len(chunk) != 8 or stream.tell() + length > end:
            raise AudioAssetError("truncated WAV: chunk exceeds RIFF length")
        stream.seek(length + (length & 1), os.SEEK_CUR)


def _mp3_frame_length(header):
    if len(header) < 4 or header[0] != 0xff or header[1] & 0xe6 != 0xe2:
        return 0
    version, bitrate, rate = (header[1] >> 3) & 3, header[2] >> 4, (header[2] >> 2) & 3
    if version == 1 or not 1 <= bitrate <= 14 or rate == 3:
        return 0
    rates = (44100, 48000, 32000)
    if version == 3:
        kbps = (32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320)[bitrate - 1]
        return 144000 * kbps // rates[rate] + ((header[2] >> 1) & 1)
    kbps = (8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160)[bitrate - 1]
    return 72000 * kbps // (rates[rate] // (2 if version == 2 else 4)) + ((header[2] >> 1) & 1)


def _check_mp3_length(stream, size) -> int:
    """Validate the first frame and return any prefix FFmpeg must skip."""
    offset = 0
    tagged = padded = False
    while True:
        stream.seek(offset)
        header = stream.read(10)
        if header.startswith(b"\0"):
            padded = True
            block = header + stream.read(4096 - len(header))
            offset += len(block) - len(block.lstrip(b"\0"))
        elif len(header) == 10 and header[:3] == b"ID3" and max(header[6:]) < 128:
            tagged = True
            offset += 10 + sum(byte << shift for byte, shift in zip(header[6:], (21, 14, 7, 0)))
            if header[3] == 4 and header[5] & 16:  # Optional ID3v2.4 footer.
                offset += 10
        else:
            break
    first_length = _mp3_frame_length(header)
    if not first_length or (padded and not tagged):
        # Do not let the demuxer resynchronize past an unverified prefix and
        # silently bypass a later Xing/Info length declaration.
        raise AudioAssetError("FFmpeg could not decode MP3: invalid or ambiguous first frame")
    mono = header[3] >> 6 == 3
    side_info = (17 if mono else 32) if header[1] & 0x18 == 0x18 else (9 if mono else 17)
    tag_offset = offset + 4 + side_info
    stream.seek(tag_offset)
    tag = stream.read(16)
    if tag[:4] not in (b"Xing", b"Info") and not header[1] & 1:  # CRC-protected frame.
        tag_offset += 2
        stream.seek(tag_offset)
        tag = stream.read(16)
    # Hand FFmpeg the checked first MPEG frame, including any gapless metadata,
    # rather than asking its MP3 demuxer to resynchronize beyond the padding.
    skip = offset if padded else 0
    if tag[:4] not in (b"Xing", b"Info"):
        return skip
    flags = int.from_bytes(tag[4:8], "big")
    fields = 8 + 4 * ((flags & 1) + bool(flags & 2))
    if len(tag) < fields or tag_offset + fields > offset + first_length:
        raise AudioAssetError("truncated MP3: incomplete Xing/Info fields")
    if flags & 2 and offset + int.from_bytes(tag[fields - 4:fields], "big") > size:
        raise AudioAssetError("truncated MP3: Xing/Info byte count exceeds input")
    frames = int.from_bytes(tag[8:12], "big") if flags & 1 else 0
    # The Xing/Info frame itself is not one of the declared audio frames.
    position = offset + first_length
    for _ in range(frames):
        stream.seek(position)
        length = _mp3_frame_length(stream.read(4))
        position += length
        if not length or position > size:
            raise AudioAssetError("truncated MP3: Xing/Info frame count exceeds input")
    return skip


def _inspect_wav(path: Path) -> tuple[int, str]:
    with _regular_file(path) as stream:
        data_bytes = os.fstat(stream.fileno()).st_size - 44
        frames, remainder = divmod(data_bytes, _FRAME_BYTES)
        if not 1 <= frames <= _MAX_FRAMES or remainder:
            raise ValueError("invalid prepared WAV length")
        header = struct.pack("<4sI8sIHHIIHH4sI", b"RIFF", data_bytes + 36, b"WAVEfmt ", 16,
                             1, 2, _RATE, _RATE * _FRAME_BYTES, _FRAME_BYTES, 16, b"data", data_bytes)
        if stream.read(len(header)) != header:
            raise ValueError("invalid prepared WAV header")
        stream.seek(0)
        return frames, _digest(stream)


def _source_path(hint: str) -> Path:
    path = Path(hint)
    if not path.is_absolute():
        raise FileNotFoundError(errno.ENOENT, "original audio path is not local on this OS", hint)
    return path


def _prepared_matches(project: Path, asset: AudioAsset) -> bool:
    for directory in (project, project / _MEDIA):
        if not stat.S_ISDIR(directory.lstat().st_mode):
            return False
    return _inspect_wav(project / asset.prepared_path) == (asset.sample_frames, asset.prepared_sha256)


def _source_matches(asset: AudioAsset) -> bool:
    with _regular_file(_source_path(asset.source_path)) as source:
        return _digest(source) == asset.source_sha256


def _status(matches, *args) -> str:
    try:
        return "ready" if matches(*args) else "corrupt"
    except FileNotFoundError:
        return "missing"
    except (OSError, ValueError):
        return "corrupt"


def check_audio_assets(project: _Path, assets: Optional[Iterable[AudioAsset]] = None, *,
                       check_sources: bool = False) -> dict[str, AudioAssetStatus]:
    """Check detached records read-only; never open external sources by default."""
    records = {}
    for asset in () if assets is None else assets:
        if asset.id in records:
            raise ValueError(f"duplicate audio asset id {asset.id!r}")
        records[asset.id] = asset
    return {
        asset_id: AudioAssetStatus(_status(_prepared_matches, _local_path(project), asset),
                                   _status(_source_matches, asset) if check_sources else None)
        for asset_id, asset in records.items()
    }


def prepare_audio_asset(source: _Path, destination: _Path, *, asset_id: str) -> AudioAsset:
    """Import a local file into a new bundle; never edit the source or a project."""
    try:
        path = _local_path(source)
    except ValueError as error:
        raise ValueError(_SOURCE_ERROR) from error
    return _prepare(path, destination, asset_id)


def relink_audio_asset(asset: AudioAsset, destination: _Path, *, source: Optional[_Path] = None) -> AudioAsset:
    """Prepare a new bundle, keeping the ID; an explicit replacement may differ."""
    if source is not None:
        return prepare_audio_asset(source, destination, asset_id=asset.id)
    return _prepare(_source_path(asset.source_path), destination, asset.id, asset.source_sha256)


def _prepare(source: Path, destination: _Path, asset_id: str, expected_source: Optional[str] = None) -> AudioAsset:
    _validate_id(asset_id)
    _source_hint(str(source))
    demuxer = source.suffix.lower()[1:]
    target = _local_path(destination)
    if os.path.lexists(target):
        raise FileExistsError(errno.EEXIST, os.strerror(errno.EEXIST), str(target))
    with TemporaryDirectory(prefix=".trazempo-audio-", dir=target.parent) as scratch:
        work = Path(scratch)
        staged = work / "bundle"
        media = staged / _MEDIA
        media.mkdir(parents=True, mode=0o700)
        prepared = work / "prepared.wav"
        # The file protocol predates FFmpeg's fd protocol. On macOS /dev/fd/0
        # duplicates the validated, seekable input without copying the original.
        with _regular_file(source, buffering=0) as original:
            source_digest = _digest(original)
            if expected_source is not None and source_digest != expected_source:
                raise AudioAssetError("original audio has changed; pass an explicit replacement")
            original.seek(0)
            size = os.fstat(original.fileno()).st_size
            input_options = []
            if demuxer == "wav":
                _check_wav_length(original, size)
            else:
                skip = _check_mp3_length(original, size)
                if skip:
                    input_options = ["-skip_initial_bytes", str(skip)]
            original.seek(0)
            decoder_input = '/dev/fd/0' if os.path.exists('/dev/fd') else str(source)
            if not os.path.samestat(os.fstat(original.fileno()), source.lstat()):
                raise AudioAssetError("original audio changed during preparation")
            result = subprocess.run([
                "ffmpeg", "-nostdin", "-v", "error", "-xerror", "-n",
                "-protocol_whitelist", "file", "-f", demuxer, "-err_detect", "explode",
                *input_options, "-i", decoder_input,
                "-map", "0:a:0", "-map_metadata", "-1", "-map_chapters", "-1",
                "-c:a", "pcm_s16le", "-ar", str(_RATE), "-ac", "2", "-fflags", "+bitexact", "-f", "wav", prepared,
            ], stdin=original, capture_output=True)
            original.seek(0)
            if result.returncode == 0 and (not os.path.samestat(os.fstat(original.fileno()), source.lstat())
                                           or _digest(original) != source_digest):
                raise AudioAssetError("original audio changed during preparation")
        if result.returncode:
            detail = result.stderr.decode("utf-8", errors="replace").strip()
            raise AudioAssetError(f"FFmpeg could not decode {demuxer.upper()}: {detail}")
        try:
            frames, digest = _inspect_wav(prepared)
        except (OSError, ValueError) as error:
            raise AudioAssetError(f"invalid prepared WAV: {error}") from error
        asset = AudioAsset(asset_id, digest, frames, str(source), source_digest)
        prepared.rename(staged / asset.prepared_path)
        _publish_project(staged, target)
        return asset
