"""Author three-joint scenes for the prebuilt Trazempo renderer."""

from dataclasses import dataclass, field
import json
from os import PathLike
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from typing import Iterable, Optional, Sequence, Union

__all__ = ["PoseError", "Scene", "render_svg"]

_Path = Union[str, PathLike]
_JOINTS = ("shoulder", "elbow", "wrist")
_EDITS = "edits.json"


class PoseError(RuntimeError):
    """The pose executable rejected a project."""


@dataclass
class Scene:
    """A scene with duration in seconds and parent-relative pivots."""

    character: str
    action: str
    pivots: Sequence[tuple[float, float]]
    duration: float = 2.0
    _rotation: dict[str, list[tuple[float, float]]] = field(default_factory=dict, init=False)

    def set_rotation(self, joint: str, keys: Iterable[tuple[float, float]]) -> None:
        """Set a joint's (normalized time, degrees) keys in authored order."""
        if joint not in _JOINTS:
            raise ValueError(f"unknown joint: {joint!r}")
        self._rotation[joint] = list(keys)

    def save(
        self,
        directory: _Path,
        *,
        pose: _Path,
        edits: Optional[list[dict]] = None,
        edits_from: Optional[_Path] = None,
    ) -> Path:
        """Validate in scratch, then write to a new directory and return its path.

        Supply edit objects or copy the optional edits.json from a prior project.
        The destination's parent must exist; the destination itself must not.
        """
        if edits is not None and edits_from is not None:
            raise ValueError("pass edits or edits_from, not both")
        scene = {
            "character": self.character,
            "action": self.action,
            "pivots": self.pivots,
            "duration": self.duration,
            "rotation": [self._rotation.get(joint, []) for joint in _JOINTS],
        }
        files = {"scene.json": _encode_json(scene)}
        if edits is not None:
            files[_EDITS] = _encode_json(edits)
        if edits_from is not None:
            carried = _previous_edits(Path(edits_from))
            if carried is not None:
                files[_EDITS] = carried

        target = Path(directory)
        with TemporaryDirectory(prefix="trazempo-") as scratch:
            _write_project(Path(scratch), files)
            render_svg(scratch, pose=pose)
        target.mkdir()
        _write_project(target, files)
        return target


def render_svg(directory: _Path, *, pose: _Path) -> bytes:
    """Return pose's SVG bytes, or raise PoseError with its diagnostic."""
    command = [str(Path(pose).absolute()), "load", Path(directory)]
    try:
        return subprocess.run(command, capture_output=True, check=True).stdout
    except subprocess.CalledProcessError as error:
        message = error.stderr.decode("utf-8", errors="replace").rstrip("\r\n")
        raise PoseError(message or f"pose load exited with status {error.returncode}") from error


def _encode_json(value: object) -> bytes:
    return (json.dumps(value, indent=2, allow_nan=False) + "\n").encode("utf-8")


def _previous_edits(directory: Path) -> Optional[bytes]:
    if not directory.is_dir():
        raise NotADirectoryError(f"edits source is not a directory: {directory}")
    try:
        with (directory / _EDITS).open("rb") as source:
            # Rust rejects files above 1 MiB. One more byte preserves that check
            # without reading an arbitrarily large file into memory.
            return source.read(1024 * 1024 + 1)
    except FileNotFoundError:
        return None


def _write_project(directory: Path, files: dict[str, bytes]) -> None:
    for name, data in files.items():
        with (directory / name).open("xb") as stream:
            stream.write(data)
