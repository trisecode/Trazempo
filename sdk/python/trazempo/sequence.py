"""Author and reopen v1 sequences of existing v3 graph projects."""

from contextlib import contextmanager
import errno
import json
import math
import os
from pathlib import Path
import re
import stat
import subprocess
from tempfile import TemporaryDirectory
from typing import Any, Iterator, Optional
import unicodedata

from . import _Path, _write_project
from .graph import GraphError


_MANIFEST = "sequence.json"
_GRAPH = "graph.json"
_EDITS = "graph-edits.json"
_MAX_BYTES = 1024 * 1024
_MAX_SHOTS = 4096
_SHOT_ID = re.compile(r"[A-Za-z0-9_-]{1,64}")
_SHOT_FIELDS = ("id", "project", "in_frame", "out_frame")


def _integer(value: Any, name: str, maximum: int) -> int:
    if type(value) is not int or not 1 <= value <= maximum:
        raise ValueError(f"{name} must be an integer in [1, {maximum}]")
    return value


def _fields(value: Any, name: str, *keys: str) -> dict[str, Any]:
    if not isinstance(value, dict) or value.keys() != set(keys):
        raise ValueError(f"{name} must be an object with exactly these fields: {', '.join(keys)}")
    return value


def _parse_transition(value: Any) -> dict[str, Any]:
    fields = _fields(value, "transition", "kind", "frames")
    kind, frames = fields["kind"], fields["frames"]
    if type(kind) is not str or kind not in ("dissolve", "fade_black"):
        raise ValueError("transition kind must be 'dissolve' or 'fade_black'")
    if type(frames) is not int or frames < 3:
        raise ValueError("transition frames must be an integer >= 3")
    if kind == "fade_black" and frames % 2 == 0:
        raise ValueError("fade_black transition frames must be odd")
    return {"kind": kind, "frames": frames}


def _frames_after_incoming(shot: dict[str, Any]) -> int:
    transition = shot.get("transition")
    incoming = 0 if transition is None else transition["frames"]
    return shot["out_frame"] - shot["in_frame"] - incoming


def _unique_fields(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    result: dict[str, Any] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate sequence field {key!r}")
        result[key] = value
    return result


def _check_project(project: str) -> None:
    if (not isinstance(project, str) or any(part in ("", ".", "..") for part in project.split("/"))
            or "\\" in project or ":" in project
            or any(unicodedata.category(char) == "Cc" for char in project)):
        raise ValueError("project must be a relative slash-separated path without empty or dot components, "
                         "backslashes, colons or control characters")
    try:
        project.encode("utf-8")
    except UnicodeEncodeError as error:
        raise ValueError("project must be valid UTF-8") from error


def _open_directory(path: _Path, parent: Optional[int] = None) -> int:
    return os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=parent)


@contextmanager
def _directory(path: _Path) -> Iterator[int]:
    fd = _open_directory(path)
    try:
        yield fd
    finally:
        os.close(fd)


def _read_file(directory: int, name: str) -> bytes:
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    with os.fdopen(os.open(name, flags, dir_fd=directory), "rb") as stream:
        if not stat.S_ISREG(os.fstat(stream.fileno()).st_mode):
            raise OSError(errno.EINVAL, "expected a regular file", name)
        data = stream.read(_MAX_BYTES + 1)
    if len(data) > _MAX_BYTES:
        raise ValueError(f"{name} exceeds 1 MiB")
    return data


def _source_files(root: int, project: str) -> dict[str, bytes]:
    directory = os.dup(root)
    try:
        for component in project.split("/"):
            child = _open_directory(component, directory)
            os.close(directory)
            directory = child
        files = {_GRAPH: _read_file(directory, _GRAPH)}
        try:
            files[_EDITS] = _read_file(directory, _EDITS)
        except FileNotFoundError:
            pass
        return files
    finally:
        os.close(directory)


def _source_graph(root: int, project: str, validator: Path) -> dict[str, Any]:
    files = _source_files(root, project)
    # The path-based native validator sees exactly the bytes we inspected. It
    # never has to reopen an untrusted path or follow a swapped project entry.
    with TemporaryDirectory(prefix="trazempo-sequence-") as scratch:
        _write_project(Path(scratch), files)
        try:
            subprocess.run([validator, scratch], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, check=True)
        except subprocess.CalledProcessError as error:
            message = error.stderr.decode("utf-8", errors="replace").rstrip("\r\n")
            raise GraphError(message or f"validate_graph exited with status {error.returncode}") from error
    return json.loads(files[_GRAPH].decode("utf-8"))


def _frame_count(duration: float, fps: int) -> int:
    count = math.ceil(duration * fps)
    # Match FrameSchedule in apps/viewer/src/graph_playback.rs at float boundaries.
    if (count - 1) / fps >= duration:
        return count - 1
    if count / fps < duration:
        return count + 1
    return count


def _validate_sources(root: int, document: dict[str, Any], validator: Path) -> None:
    counts: dict[str, int] = {}
    for shot in document["shots"]:
        project = shot["project"]
        if project not in counts:
            graph = _source_graph(root, project, validator)
            if graph["canvas"] != document["canvas"] or graph["fps"] != document["fps"]:
                raise ValueError(f"project {project!r} must match the sequence canvas and fps")
            counts[project] = _frame_count(graph["duration"], graph["fps"])
        if shot["out_frame"] > counts[project]:
            raise ValueError(f"shot {shot['id']!r} out_frame exceeds the source frame count ({counts[project]})")


class Sequence:
    """An ordered set of half-open, source-local shot ranges."""

    def __init__(self, width: int, height: int, fps: int) -> None:
        self._canvas = {"width": _integer(width, "width", 8192), "height": _integer(height, "height", 8192)}
        self._fps = _integer(fps, "fps", 240)
        self._shots: dict[str, dict[str, Any]] = {}

    @property
    def frame_count(self) -> int:
        """Return total montage frames, counting each overlap once."""
        return sum(_frames_after_incoming(shot) for shot in self._shots.values())

    def add_shot(self, id: str, project: str, in_frame: int, out_frame: int, *,
                 transition: Optional[dict[str, Any]] = None) -> None:
        """Append a shot with an optional incoming transition; None means a hard cut.

        Source existence and frame count are checked on save and open.
        """
        if not isinstance(id, str) or not _SHOT_ID.fullmatch(id):
            raise ValueError("shot id must match [A-Za-z0-9_-]{1,64}")
        if id in self._shots:
            raise ValueError(f"duplicate shot id {id!r}")
        if len(self._shots) >= _MAX_SHOTS:
            raise ValueError(f"sequence supports at most {_MAX_SHOTS} shots")
        _check_project(project)
        if type(in_frame) is not int or type(out_frame) is not int or not 0 <= in_frame < out_frame:
            raise ValueError("shot frames must be integers with 0 <= in_frame < out_frame")
        shot = {"id": id, "project": project, "in_frame": in_frame, "out_frame": out_frame}
        if transition is not None:
            incoming = _parse_transition(transition)
            previous = next(reversed(self._shots.values()), None)
            if previous is None:
                raise ValueError("first shot cannot have a transition")
            if incoming["frames"] > _frames_after_incoming(previous):
                raise ValueError(f"transition overlaps exceed the trimmed length of shot {previous['id']!r}")
            if incoming["frames"] > out_frame - in_frame:
                raise ValueError(f"transition overlap exceeds the trimmed length of shot {id!r}")
            shot["transition"] = incoming
        self._shots[id] = shot

    def snapshot(self) -> dict[str, Any]:
        """Return a detached manifest object in shot order, without reading files."""
        shots = []
        for shot in self._shots.values():
            detached = shot.copy()
            if "transition" in detached:
                detached["transition"] = detached["transition"].copy()
            shots.append(detached)
        return {"version": 1, "canvas": self._canvas.copy(), "fps": self._fps, "shots": shots}

    def save(self, root: _Path, *, validator: _Path) -> Path:
        """Validate references, then create sequence.json exclusively in an existing root."""
        target = Path(root)
        document = self.snapshot()
        if not document["shots"]:
            raise ValueError("sequence needs at least one shot")
        data = (json.dumps(document, ensure_ascii=False, separators=(",", ":")) + "\n").encode("utf-8")
        if len(data) > _MAX_BYTES:
            raise ValueError(f"{_MANIFEST} exceeds 1 MiB")
        with _directory(target) as directory:
            _validate_sources(directory, document, Path(validator).absolute())
            flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL
            with os.fdopen(os.open(_MANIFEST, flags, 0o666, dir_fd=directory), "wb") as stream:
                stream.write(data)
        return target

    @classmethod
    def open(cls, root: _Path, *, validator: _Path) -> "Sequence":
        """Reopen a v1 manifest and validate its sources without modifying files."""
        with _directory(Path(root)) as directory:
            data = _read_file(directory, _MANIFEST)
            try:
                document = json.loads(data.decode("utf-8"), object_pairs_hook=_unique_fields)
            except RecursionError as error:
                raise ValueError("sequence JSON nesting is too deep") from error
            _fields(document, "sequence", "version", "canvas", "fps", "shots")
            _integer(document["version"], "version", 1)
            canvas = _fields(document["canvas"], "canvas", "width", "height")
            sequence = cls(canvas["width"], canvas["height"], document["fps"])
            shots = document["shots"]
            if not isinstance(shots, list) or not 1 <= len(shots) <= _MAX_SHOTS:
                raise ValueError(f"shots must be an array of 1–{_MAX_SHOTS} shots")
            for shot in shots:
                has_transition = isinstance(shot, dict) and "transition" in shot
                keys = (*_SHOT_FIELDS, "transition") if has_transition else _SHOT_FIELDS
                fields = _fields(shot, "shot", *keys)
                if has_transition and fields["transition"] is None:
                    raise ValueError("omit transition for a hard cut; null is not allowed")
                sequence.add_shot(**fields)
            _validate_sources(directory, document, Path(validator).absolute())
        return sequence
