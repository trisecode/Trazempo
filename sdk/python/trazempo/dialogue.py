"""Opt-in, source-clock dialogue bindings for independent voice clips."""

from copy import deepcopy
from dataclasses import asdict, dataclass

from .audio import AudioTimeline, _check_id
from .audio_assets import _RATE
from .visemes import VISEMES

__all__ = ["Dialogue", "DialogueBinding", "ResolvedMark", "VisemeMark"]

_VERSION = 1


def _records(value, record_type, key, label):
    if type(value) not in (list, tuple) or any(type(row) is not record_type for row in value):
        raise ValueError(f"{label} must be a sequence of {record_type.__name__} records")
    return tuple(sorted(value, key=key))


def _fields(record, fields):
    if type(record) is not dict or record.keys() != set(fields.split()):
        raise ValueError(f"expected dialogue fields: {fields}")
    return record


def _array(value):
    if type(value) is not list:
        raise ValueError("dialogue bindings and marks must be JSON arrays")
    return value


@dataclass(frozen=True)
class VisemeMark:
    """A stable mark ID and mouth shape at an absolute 48 kHz asset sample."""

    id: str
    source_sample: int
    viseme: str

    def __post_init__(self):
        _check_id(self.id, "viseme mark ID")
        if type(self.source_sample) is not int or self.source_sample < 0:
            raise ValueError("viseme source sample must be a nonnegative integer")
        if type(self.viseme) is not str or self.viseme not in VISEMES:
            raise ValueError(f"unknown viseme {self.viseme!r}")


@dataclass(frozen=True)
class DialogueBinding:
    """One speaker's transcript and complete source score for one clip."""

    character_id: str
    clip_id: str
    transcript: str
    marks: tuple[VisemeMark, ...] = ()

    def __post_init__(self):
        _check_id(self.character_id, "dialogue character ID")
        _check_id(self.clip_id, "dialogue clip ID")
        if type(self.transcript) is not str or not self.transcript.strip():
            raise ValueError("dialogue transcript must be a nonblank string")
        marks = _records(self.marks, VisemeMark, lambda mark: mark.source_sample, "dialogue marks")
        if len({mark.id for mark in marks}) != len(marks):
            raise ValueError("duplicate viseme mark ID within a clip")
        if len({mark.source_sample for mark in marks}) != len(marks):
            raise ValueError("duplicate viseme source sample within a clip")
        object.__setattr__(self, "marks", marks)


@dataclass(frozen=True)
class ResolvedMark:
    """A visible source mark projected onto the timeline for its owner."""

    character_id: str
    clip_id: str
    id: str
    source_sample: int
    viseme: str
    timeline_sample: int


def _resolve(binding, clip):
    left, right = clip["source_start"], clip["source_end"]
    return tuple(ResolvedMark(binding.character_id, binding.clip_id, mark.id, mark.source_sample,
                              mark.viseme, clip["start"] + mark.source_sample - left)
                 for mark in binding.marks if left <= mark.source_sample < right)


@dataclass(frozen=True)
class Dialogue:
    """Immutable companion score; audio placement remains in AudioTimeline."""

    bindings: tuple[DialogueBinding, ...] = ()

    def __post_init__(self):
        bindings = _records(self.bindings, DialogueBinding, lambda item: item.clip_id, "dialogue bindings")
        if len({item.clip_id for item in bindings}) != len(bindings):
            raise ValueError("duplicate dialogue clip ID")
        object.__setattr__(self, "bindings", bindings)

    def snapshot(self) -> dict:
        """Return detached v1 companion data, including hidden source marks."""
        return {"version": _VERSION, "sample_rate": _RATE, "bindings": [
            {"character_id": item.character_id, "clip_id": item.clip_id, "transcript": item.transcript,
             "marks": [asdict(mark) for mark in item.marks]} for item in self.bindings
        ]}

    @classmethod
    def from_snapshot(cls, document: dict, audio: AudioTimeline) -> "Dialogue":
        """Read decoded v1 companion data and validate it against audio."""
        _fields(document, "version sample_rate bindings")
        if (type(document["version"]) is not int or document["version"] != _VERSION
                or type(document["sample_rate"]) is not int or document["sample_rate"] != _RATE):
            raise ValueError("unsupported dialogue version or sample rate")
        bindings = []
        for row in _array(document["bindings"]):
            fields = _fields(row, "character_id clip_id transcript marks")
            marks = [VisemeMark(**_fields(mark, "id source_sample viseme")) for mark in _array(fields["marks"])]
            bindings.append(DialogueBinding(**dict(fields, marks=marks)))
        dialogue = cls(bindings)
        dialogue.validate(audio)
        return dialogue

    def _validated_clips(self, audio):
        if type(audio) is not AudioTimeline:
            raise ValueError("expected an AudioTimeline")
        document = audio.snapshot()
        tracks = {track["id"]: track["kind"] for track in document["tracks"]}
        clips = {clip["id"]: clip for clip in document["clips"] if tracks[clip["track_id"]] == "voice"}
        lengths = {asset["id"]: asset["sample_frames"] for asset in document["assets"]}
        for item in self.bindings:
            if item.clip_id not in clips:
                raise ValueError(f"dialogue clip {item.clip_id!r} must be an independent voice clip")
            length = lengths[clips[item.clip_id]["asset_id"]]
            for mark in item.marks:
                if mark.source_sample >= length:
                    raise ValueError(f"mark {mark.id!r} on {item.clip_id!r} is outside the source asset")
        return clips

    def validate(self, audio: AudioTimeline) -> None:
        """Check that all bound clips and source samples exist in audio."""
        self._validated_clips(audio)

    def resolve(self, audio: AudioTimeline, character_id: str) -> tuple[ResolvedMark, ...]:
        """Return only visible marks owned by character_id, in timeline order."""
        _check_id(character_id, "dialogue character ID")
        clips = self._validated_clips(audio)
        return tuple(sorted((mark for item in self.bindings if item.character_id == character_id
                             for mark in _resolve(item, clips[item.clip_id])),
                            key=lambda mark: (mark.timeline_sample, mark.clip_id)))

    def _edit(self, audio, character_id, clip_id, **placement):
        _check_id(character_id, "dialogue character ID")
        _check_id(clip_id, "dialogue clip ID")
        self.validate(audio)
        binding = next((item for item in self.bindings if item.clip_id == clip_id), None)
        if binding is None:
            raise ValueError(f"no dialogue binding for clip {clip_id!r}")
        if binding.character_id != character_id:
            raise ValueError(f"dialogue clip {clip_id!r} does not belong to {character_id!r}")

        # Reinsert on a detached timeline through audio's existing validators.
        edited = deepcopy(audio)
        clip = edited._clips.pop(clip_id)
        fades = {key: clip.pop(key) for key in ("fade_in", "fade_out") if key in clip}
        edited._add_clip(**dict(clip, **placement))
        edited.set_clip_fades(clip_id, **fades)
        return edited, _resolve(binding, edited._clips[clip_id])

    def move(self, audio: AudioTimeline, character_id: str, clip_id: str, *,
             start: int) -> tuple[AudioTimeline, tuple[ResolvedMark, ...]]:
        """Return a timeline with a new exact clip start and that clip's visible marks."""
        return self._edit(audio, character_id, clip_id, start=start)

    def trim(self, audio: AudioTimeline, character_id: str, clip_id: str, *,
             source_start: int, source_end: int) -> tuple[AudioTimeline, tuple[ResolvedMark, ...]]:
        """Replace the clip's source window without moving it or discarding marks."""
        return self._edit(audio, character_id, clip_id, source_start=source_start, source_end=source_end)
