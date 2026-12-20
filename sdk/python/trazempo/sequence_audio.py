"""Author a global bed and project shot-local voice ranges on a sequence clock."""

from dataclasses import dataclass
import errno
from fractions import Fraction
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import Mapping, Optional

from . import _Path, _publish_project
from .audio import AudioTimeline, _MANIFEST, _directory as _audio_directory, _stage_audio
from .audio_assets import _MEDIA, _RATE, _inspect_wav
from .dialogue import Dialogue, ResolvedMark, _resolve
from .sequence import Sequence, _GRAPH, _directory, _read_file, _MANIFEST as _SEQUENCE_MANIFEST

__all__ = ["LocalAudioSpan", "ProjectedVoice", "local_audio_spans", "project_dialogue", "save_global_audio"]


@dataclass(frozen=True)
class LocalAudioSpan:
    """One shot occurrence's half-open global ownership and first local sample."""

    shot_id: str
    project: str
    shot_start_frame: int
    start_frame: int
    end_frame: int
    start_sample: int
    end_sample: int
    local_start_sample: int


@dataclass(frozen=True)
class ProjectedVoice:
    """Visible portion of one authored voice binding in one shot occurrence."""

    shot_id: str
    project: str
    clip_id: str
    character_id: str
    asset_id: str
    transcript: str
    start_sample: int
    end_sample: int
    source_start: int
    source_end: int
    marks: tuple[ResolvedMark, ...]


def local_audio_spans(sequence: Sequence) -> tuple[LocalAudioSpan, ...]:
    """Build the local sound ownership schedule without opening any projects."""
    document = sequence.snapshot()
    fps = document["fps"]

    def sample(frame):
        return round(Fraction(frame * _RATE, fps))

    starts = []
    end = 0
    for shot in document["shots"]:
        overlap = shot.get("transition", {}).get("frames", 0)
        shot_start = end - overlap
        starts.append((shot_start, shot_start + overlap // 2))
        end = shot_start + shot["out_frame"] - shot["in_frame"]

    owner_ends = [owner for _, owner in starts[1:]] + [end]
    spans = []
    previous_end = None
    for shot, (shot_start, owner), owner_end in zip(document["shots"], starts, owner_ends):
        local = shot["in_frame"] + owner - shot_start
        if previous_end == (shot["project"], local):
            prev = spans[-1]
            first = prev.local_start_sample + prev.end_sample - prev.start_sample
        else:
            first = sample(local)
        spans.append(LocalAudioSpan(shot["id"], shot["project"], shot_start, owner, owner_end,
                                    sample(owner), sample(owner_end), first))
        previous_end = (shot["project"], local + owner_end - owner)
    return tuple(spans)


def _project_voice(span, binding, clip, continuing):
    clip_end = clip["start"] + clip["source_end"] - clip["source_start"]
    owner_end = span.local_start_sample + span.end_sample - span.start_sample
    local_start = max(clip["start"], span.local_start_sample)
    local_end = min(clip_end, owner_end)
    if local_end <= local_start:
        return None
    left = clip["source_start"] + local_start - clip["start"]
    right = left + local_end - local_start
    start = span.start_sample + local_start - span.local_start_sample
    marks = _resolve(binding, dict(clip, start=start, source_start=left, source_end=right))
    if not continuing and (not marks or marks[0].source_sample != left):
        # Carry only state from within the original audible clip, never marks
        # that an author had already hidden with the clip's own source trim.
        held = next((mark for mark in reversed(binding.marks)
                     if clip["source_start"] <= mark.source_sample < left), None)
        if held is not None:
            marks = (ResolvedMark(binding.character_id, binding.clip_id, held.id, held.source_sample,
                                  held.viseme, start), *marks)
    return ProjectedVoice(span.shot_id, span.project, binding.clip_id, binding.character_id,
                          clip["asset_id"], binding.transcript, start, start + right - left, left, right, marks)


def project_dialogue(sequence: Sequence, audio_by_project: Mapping[str, AudioTimeline],
                     dialogue_by_project: Mapping[str, Dialogue]) -> tuple[ProjectedVoice, ...]:
    """Return bound voice ranges and viseme marks in global sample positions, per occurrence.

    Keys are the project paths from the sequence manifest. No score for a
    project means no projected dialogue; a referenced score requires its audio.
    """
    sources = {}
    projected = []
    previous_end = None
    for span in local_audio_spans(sequence):
        project = span.project
        continuing = previous_end == (project, span.local_start_sample)
        previous_end = (project, span.local_start_sample + span.end_sample - span.start_sample)
        if project not in dialogue_by_project:
            continue
        if project not in sources:
            score = dialogue_by_project[project]
            if type(score) is not Dialogue:
                raise ValueError(f"expected a Dialogue for project {project!r}")
            if project not in audio_by_project:
                raise ValueError(f"no audio timeline for dialogue project {project!r}")
            clips = score._validated_clips(audio_by_project[project])
            sources[project] = tuple((binding, clips[binding.clip_id]) for binding in score.bindings)
        voices = (_project_voice(span, binding, clip, continuing) for binding, clip in sources[project])
        projected.extend(sorted((voice for voice in voices if voice is not None),
                                key=lambda voice: (voice.start_sample, voice.clip_id)))
    return tuple(projected)


def _install_media(staged: Path, target: Path) -> None:
    media = staged / _MEDIA
    if not media.exists():
        return
    destination = target / _MEDIA
    if not os.path.lexists(destination):
        _publish_project(media, destination)
        return
    missing = []
    with _directory(destination) as directory:
        for prepared in sorted(media.iterdir()):
            try:
                _, digest = _inspect_wav(destination / prepared.name)
            except FileNotFoundError:
                missing.append(prepared)
            else:
                if digest != prepared.stem:
                    raise ValueError(f"existing prepared WAV does not match its digest: {prepared.name}")
        if missing and os.path.lexists(destination / _GRAPH):
            raise ValueError("sequence audio-assets is a graph project; cannot add prepared WAVs there")
        for prepared in missing:
            os.link(prepared, prepared.name, dst_dir_fd=directory)


def save_global_audio(root: _Path, timeline: AudioTimeline, *,
                      prepared_from: Optional[Mapping[str, _Path]] = None) -> Path:
    """Create a normal audio.json at a saved sequence root, never replacing files.

    Prepared assets default to the root's audio-assets; overrides map asset IDs
    to prepared bundle roots. Use a stable project tree during publication.
    """
    if type(timeline) is not AudioTimeline:
        raise ValueError("expected an AudioTimeline")
    target = _audio_directory(root)
    with _directory(target) as directory:
        _read_file(directory, _SEQUENCE_MANIFEST)
        if os.path.lexists(target / _MANIFEST):
            raise FileExistsError(errno.EEXIST, os.strerror(errno.EEXIST), str(target / _MANIFEST))
        with TemporaryDirectory(prefix=".trazempo-sequence-audio-", dir=target) as scratch:
            staged = Path(scratch)
            _stage_audio(staged, target, timeline, {} if prepared_from is None else prepared_from)
            _install_media(staged, target)
            # Publish the sidecar last and exclusively, after its media is ready.
            os.link(staged / _MANIFEST, _MANIFEST, dst_dir_fd=directory)
    return target
