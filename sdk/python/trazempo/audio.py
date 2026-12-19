"""Detached audio timelines and portable copies of graph projects."""

from dataclasses import asdict, dataclass
import errno
from fractions import Fraction
import json
import os
from pathlib import Path
import re
from shutil import copyfileobj
import stat
from tempfile import TemporaryDirectory

from . import _Path, _encode_json, _publish_project, _write_project
from .audio_assets import (_FRAME_BYTES, _MAX_FRAMES, _MEDIA, _RATE, _inspect_wav,
                           _local_path, _regular_file, _validate_id)
from .audio_events import MotionAudioEvent, motion_audio_events
from .graph import _EDITS
from .motions import Motion

__all__ = ["AudioTimeline", "PreparedAudio", "write_audio_project"]

_MANIFEST = "audio.json"
_KINDS = ("ambience", "music", "effects", "voice")
_MAX_OFFSET = (1 << 64) - 1
_UNSET = object()


@dataclass(frozen=True)
class PreparedAudio:
    """Portable identity and metadata for a canonical 48 kHz stereo PCM16 WAV."""

    id: str
    prepared_sha256: str
    sample_frames: int

    def __post_init__(self):
        _validate_id(self.id)
        if not isinstance(self.prepared_sha256, str) or not re.fullmatch(r"[a-f0-9]{64}", self.prepared_sha256):
            raise ValueError("prepared_sha256 must be lowercase SHA-256 hex")
        if type(self.sample_frames) is not int or not 1 <= self.sample_frames <= _MAX_FRAMES:
            raise ValueError("invalid prepared WAV sample-frame count")

    @property
    def prepared_path(self) -> str:
        return f"{_MEDIA}/{self.prepared_sha256}.wav"


def _check_id(identifier, subject="audio ID"):
    try:
        _validate_id(identifier)
    except ValueError as error:
        raise ValueError(f"invalid {subject}; expected [A-Za-z0-9_-]{{1,64}}") from error


def _insert(records, identifier, value):
    _check_id(identifier)
    if identifier in records:
        raise ValueError(f"duplicate audio ID {identifier!r}")
    records[identifier] = value


def _seconds_to_samples(seconds):
    if type(seconds) not in (int, float) or not seconds >= 0:
        raise ValueError("audio placement seconds must be nonnegative")
    if seconds == float("inf"):
        raise ValueError("audio placement seconds must be finite")
    return round(Fraction(str(seconds)) * _RATE)


def _fields(record, fields):
    if type(record) is not dict or record.keys() != set(fields.split()):
        raise ValueError(f"expected audio fields: {fields}")
    return record


def _json_object(pairs):
    record = dict(pairs)
    if len(record) != len(pairs):
        raise ValueError("duplicate audio manifest field")
    return record


def _load_mix_rows(rows, fields, controls, add, set_controls):
    for row in rows:
        mix = {}
        if type(row) is dict:
            mix = {key: row[key] for key in controls if key in row}
            row = {key: value for key, value in row.items() if key not in mix}
        add(**_fields(row, fields))
        if mix:
            set_controls(row["id"], **mix)


def _mix_row(records, id, kind):
    if not isinstance(id, str) or id not in records:
        raise ValueError(f"unknown audio {kind} {id!r}")
    return records[id]


def _set_fades(row, fade_in, fade_out):
    updates = {}
    for key, value in (("fade_in", fade_in), ("fade_out", fade_out)):
        if value is not _UNSET:
            if type(value) is not int or value < 0:
                raise ValueError(f"audio {key} must be a nonnegative integer")
            updates[key] = value
    total = sum(updates.get(key, row.get(key, 0)) for key in ("fade_in", "fade_out"))
    if total > row["source_end"] - row["source_start"]:
        raise ValueError("audio fades must fit within the source range")
    row.update(updates)


class AudioTimeline:
    """Author independent clips and motion bindings without changing media or graphs."""

    def __init__(self):
        self._tracks = {}
        self._assets = {}
        self._clips = {}
        self._bindings = {}

    def add_asset(self, asset: PreparedAudio) -> None:
        if type(asset) is not PreparedAudio:
            raise ValueError("expected a PreparedAudio record")
        _insert(self._assets, asset.id, asset)

    def add_track(self, id: str, kind: str) -> None:
        if kind not in _KINDS:
            raise ValueError(f"unknown audio track kind {kind!r}")
        _insert(self._tracks, id, {"id": id, "kind": kind})

    def add_clip(self, id: str, track_id: str, asset_id: str, *, frame=None, fps=None,
                 seconds=None, source_start=0, source_end=None) -> None:
        """Place the half-open source range on the timeline; omit end to use the full tail."""
        if seconds is None and type(frame) is int and frame >= 0 and type(fps) is int and fps > 0:
            start = round(Fraction(frame * _RATE, fps))
        elif frame is None and fps is None and type(seconds) in (int, float) and seconds >= 0:
            start = _seconds_to_samples(seconds)
        else:
            raise ValueError("pass nonnegative seconds or a nonnegative frame with positive integer fps")
        self._add_clip(id, track_id, asset_id, start, source_start, self._source_end(asset_id, source_end))

    def add_binding(self, id: str, track_id: str, asset_id: str, *, motion_id: str,
                    event: MotionAudioEvent, source_start=0, source_end=None) -> None:
        """Place an asset range at an event and retain its selector for future retimes."""
        if type(event) is not MotionAudioEvent:
            raise ValueError("expected a MotionAudioEvent")
        self._add_binding(id, track_id, asset_id, _seconds_to_samples(event.seconds), source_start,
                          self._source_end(asset_id, source_end), motion_id, event.id)

    def set_track_mix(self, id: str, *, gain=_UNSET, mute=_UNSET, solo=_UNSET) -> None:
        """Update supplied linear gain, mute or solo controls on an existing track."""
        row = _mix_row(self._tracks, id, "track")
        updates = {}
        if gain is not _UNSET:
            if type(gain) not in (int, float) or not 0 <= gain <= 4:
                raise ValueError("audio track gain must be a finite number from 0 to 4")
            updates["gain"] = gain
        for key, value in (("mute", mute), ("solo", solo)):
            if value is not _UNSET:
                if type(value) is not bool:
                    raise ValueError(f"audio track {key} must be a bool")
                updates[key] = value
        row.update(updates)

    def set_clip_fades(self, id: str, *, fade_in=_UNSET, fade_out=_UNSET) -> None:
        """Update supplied fades on an existing independent clip in sample frames."""
        _set_fades(_mix_row(self._clips, id, "clip"), fade_in, fade_out)

    def set_binding_fades(self, id: str, *, fade_in=_UNSET, fade_out=_UNSET) -> None:
        """Update supplied fades on an existing motion binding in sample frames."""
        _set_fades(_mix_row(self._bindings, id, "binding"), fade_in, fade_out)

    def resolve_motion(self, motion_id: str, motion: Motion) -> None:
        """Refresh all positions for one motion ID, or leave the timeline unchanged on error."""
        _check_id(motion_id, "audio motion ID")
        events = {event.id: event.seconds for event in motion_audio_events(motion)}
        updates = {}
        for id, row in self._bindings.items():
            if row["motion_id"] != motion_id:
                continue
            event_id = row["event_id"]
            if event_id not in events:
                raise ValueError(f"audio motion {motion_id!r} has no event {event_id!r}")
            start = _seconds_to_samples(events[event_id])
            self._validate_placement(row["track_id"], row["asset_id"], start,
                                     row["source_start"], row["source_end"])
            updates[id] = dict(row, start=start)
        self._bindings.update(updates)

    def _source_end(self, asset_id, source_end):
        return self._asset(asset_id).sample_frames if source_end is None else source_end

    def _asset(self, id):
        if not isinstance(id, str) or id not in self._assets:
            raise ValueError(f"unknown audio asset {id!r}")
        return self._assets[id]

    def _validate_placement(self, track_id, asset_id, start, source_start, source_end):
        if not isinstance(track_id, str) or track_id not in self._tracks:
            raise ValueError(f"unknown audio track {track_id!r}")
        limit = self._asset(asset_id).sample_frames
        if (type(source_start) is not int or type(source_end) is not int
                or not 0 <= source_start < source_end <= limit):
            raise ValueError("audio clip source range must be nonempty and within the asset")
        if type(start) is not int or not 0 <= start <= _MAX_OFFSET - (source_end - source_start):
            raise ValueError("audio clip position is out of range")

    def _add_clip(self, id, track_id, asset_id, start, source_start, source_end):
        self._validate_placement(track_id, asset_id, start, source_start, source_end)
        _insert(self._clips, id, dict(id=id, track_id=track_id, asset_id=asset_id,
                                      start=start, source_start=source_start, source_end=source_end))

    def _add_binding(self, id, track_id, asset_id, start, source_start, source_end, motion_id, event_id):
        _check_id(motion_id, "audio motion ID")
        _check_id(event_id, "audio event ID")
        self._validate_placement(track_id, asset_id, start, source_start, source_end)
        _insert(self._bindings, id, dict(id=id, track_id=track_id, asset_id=asset_id, start=start,
                                         source_start=source_start, source_end=source_end,
                                         motion_id=motion_id, event_id=event_id))

    def snapshot(self) -> dict:
        """Return a detached v1 document with integer stereo sample-frame offsets."""
        document = {"version": 1, "sample_rate": _RATE,
                    "assets": [asdict(self._assets[id]) for id in sorted(self._assets)],
                    "tracks": [self._tracks[id].copy() for id in sorted(self._tracks)],
                    "clips": [self._clips[id].copy() for id in sorted(self._clips)]}
        if self._bindings:
            document["bindings"] = [self._bindings[id].copy() for id in sorted(self._bindings)]
        return document

    @classmethod
    def load(cls, project: _Path):
        """Open the optional sidecar without opening media; return None if absent."""
        path = _directory(project) / _MANIFEST
        try:
            with _regular_file(path) as stream:
                document = json.load(stream, object_pairs_hook=_json_object)
        except FileNotFoundError:
            return None
        optional = " bindings" if type(document) is dict and "bindings" in document else ""
        _fields(document, "version sample_rate assets tracks clips" + optional)
        if (type(document["version"]) is not int or document["version"] != 1
                or type(document["sample_rate"]) is not int or document["sample_rate"] != _RATE):
            raise ValueError("unsupported audio manifest version or sample rate")
        for key in ("assets", "tracks", "clips", "bindings"):
            if type(document.get(key, [])) is not list:
                raise ValueError(f"audio manifest {key} must be an array")
        audio = cls()
        for asset in document["assets"]:
            audio.add_asset(PreparedAudio(**_fields(asset, "id prepared_sha256 sample_frames")))
        _load_mix_rows(document["tracks"], "id kind", ("gain", "mute", "solo"),
                       audio.add_track, audio.set_track_mix)
        placement = "id track_id asset_id start source_start source_end"
        fades = ("fade_in", "fade_out")
        _load_mix_rows(document["clips"], placement, fades, audio._add_clip, audio.set_clip_fades)
        _load_mix_rows(document.get("bindings", []), placement + " motion_id event_id", fades,
                       audio._add_binding, audio.set_binding_fades)
        return audio


def _directory(value) -> Path:
    path = _local_path(value)
    if not stat.S_ISDIR(path.lstat().st_mode):
        raise ValueError(f"expected a real directory: {path}")
    return path


def _copy_file(source, target, *, size=None):
    with _regular_file(source) as reader:
        if size is not None and os.fstat(reader.fileno()).st_size != size:
            raise ValueError("unexpected prepared WAV length")
        with target.open("xb") as writer:
            copyfileobj(reader, writer)


def _stage_audio(staged, source, timeline, prepared_from):
    document = timeline.snapshot()
    if document["assets"]:
        (staged / _MEDIA).mkdir()
    for record in document["assets"]:
        asset = PreparedAudio(**record)
        try:
            root = _directory(prepared_from.get(asset.id, source))
            _directory(root / _MEDIA)
            original = root / asset.prepared_path
            target = staged / asset.prepared_path
            if target.exists():
                # The staged file was already verified; still check this record's input.
                check = original
            else:
                _copy_file(original, target, size=44 + _FRAME_BYTES * asset.sample_frames)
                check = target
            if _inspect_wav(check) != (asset.sample_frames, asset.prepared_sha256):
                raise ValueError("sample-frame count or SHA-256 mismatch")
        except (OSError, ValueError) as error:
            raise ValueError(f"prepared audio {asset.id!r}: {error}") from error
    _write_project(staged, {_MANIFEST: _encode_json(document)})


def write_audio_project(source: _Path, destination: _Path, *, timeline=None,
                        prepared_from=None, scene=None, validator=None) -> Path:
    """Publish a fresh staged copy, or regenerate graph.json with a SceneGraph and validator.

    With no timeline override, carry the sidecar from source if present. Map asset
    IDs to optional prepared bundle roots; otherwise look in the source project.
    """
    if (scene is None) != (validator is None):
        raise ValueError("pass scene and validator together for regeneration")
    source = _directory(source)
    target = _local_path(destination)
    if os.path.lexists(target):
        raise FileExistsError(errno.EEXIST, os.strerror(errno.EEXIST), str(target))
    if timeline is None:
        timeline = AudioTimeline.load(source)
    elif type(timeline) is not AudioTimeline:
        raise ValueError("expected an AudioTimeline")
    with TemporaryDirectory(prefix=".trazempo-project-", dir=target.parent) as scratch:
        work = Path(scratch)
        staged = work / "project"
        if scene is None:
            staged.mkdir()
            _copy_file(source / "graph.json", staged / "graph.json")
        # Give the graph SDK only a private copy of the optional manual edits.
        edits = source / _EDITS
        try:
            edits.lstat()
        except FileNotFoundError:
            pass
        else:
            _copy_file(edits, (staged if scene is None else work) / _EDITS)
        if scene is not None:
            scene.save(staged, validator=validator, edits_from=work)
        if timeline is not None:
            _stage_audio(staged, source, timeline, {} if prepared_from is None else prepared_from)
        _publish_project(staged, target)
    return target
