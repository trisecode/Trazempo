"""Author version-3 vector scenes for the prebuilt Trazempo graph engine."""

from copy import deepcopy
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from typing import Any, Iterable, Optional, Sequence
import warnings

from . import _Path, _encode_json, _publish_project, _write_project

__all__ = ["GraphEditWarning", "GraphError", "SceneGraph", "Template", "ellipse", "line",
           "path", "rect", "stroke"]

_EDITS = "graph-edits.json"

_Point = Sequence[float]
_Color = Sequence[int]
_Stroke = dict[str, Any]
_Shape = dict[str, Any]
_Key = tuple[float, float, object]


class GraphError(RuntimeError):
    """The Rust graph validator rejected the staged project."""


class GraphEditWarning(RuntimeWarning):
    """A graph edit was retained but its target ID is missing."""


def stroke(color: _Color, width: float) -> _Stroke:
    """Make an RGBA stroke with width in local pixels."""
    return {"color": list(color), "width": width}


def line(start: _Point, end: _Point, *, stroke: _Stroke) -> _Shape:
    """Make a stroked line segment between two local points."""
    return _paint({"kind": "line", "from": list(start), "to": list(end)}, None, stroke)


def ellipse(origin: _Point, size: _Point, *, fill: Optional[_Color] = None,
            stroke: Optional[_Stroke] = None) -> _Shape:
    """Make an ellipse from the top left and size of its bounds."""
    return _paint({"kind": "ellipse", "origin": list(origin), "size": list(size)}, fill, stroke)


def rect(origin: _Point, size: _Point, *, fill: Optional[_Color] = None,
         stroke: Optional[_Stroke] = None) -> _Shape:
    """Make a rectangle from the top left and size of its bounds."""
    return _paint({"kind": "rect", "origin": list(origin), "size": list(size)}, fill, stroke)


def path(commands: Iterable[dict[str, Any]], *, fill: Optional[_Color] = None,
         stroke: Optional[_Stroke] = None) -> _Shape:
    """Make a vector path from v3 command objects (move_to, line_to, etc.)."""
    return _paint({"kind": "path", "commands": [deepcopy(command) for command in commands]}, fill, stroke)


def _paint(geometry: dict[str, Any], fill: Optional[_Color], outline: Optional[_Stroke]) -> _Shape:
    drawable: _Shape = {"geometry": geometry}
    if fill is not None:
        drawable["fill"] = list(fill)
    if outline is not None:
        drawable["stroke"] = deepcopy(outline)
    return drawable


class _Nodes:
    def __init__(self) -> None:
        self._nodes: dict[str, dict[str, Any]] = {}

    def _insert(self, nodes: dict[str, dict[str, Any]]) -> None:
        for node_id in nodes:
            if node_id in self._nodes:
                raise ValueError(f"duplicate node id {node_id!r}")
        self._nodes.update(nodes)

    def group(self, node_id: str, *, parent: Optional[str] = None, order: int = 0,
              pivot: Optional[_Point] = None, visual_link: Optional[str] = None) -> str:
        """Add a group, optionally borrowing the local motion of another node.

        A visual link uses the source's pivot and rig frames and has no motion
        or adjustment tracks of its own. Rust validates the link on save.
        """
        node = _node(node_id, parent, order, pivot)
        if visual_link is not None:
            node["visual_link"] = visual_link
        self._insert({node_id: node})
        return node_id

    def shape(self, node_id: str, drawable: _Shape, *, parent: Optional[str] = None,
              order: int = 0, pivot: Optional[_Point] = None) -> str:
        """Add a vector node by value and return its ID."""
        node = _node(node_id, parent, order, pivot)
        node["shape"] = deepcopy(drawable)
        self._insert({node_id: node})
        return node_id

    def arm(self, node_id: str, *, shoulder: _Point, lengths: _Point, bend: str,
            parent: Optional[str] = None, order: int = 0, max_stretch: Optional[float] = None,
            joint_limits: Optional[Sequence[float]] = None) -> str:
        """Add an x/y wrist target; max_stretch in [1, 8] opts into extension.

        For a fixed-length arm, joint_limits=(min, max) bounds the interior
        elbow angle in degrees (0 folded, 180 straight), without changing bend.
        """
        node = _node(node_id, parent, order, None)
        node["arm"] = {"shoulder": list(shoulder), "lengths": list(lengths), "bend": bend}
        if max_stretch is not None:
            if (isinstance(max_stretch, bool) or not isinstance(max_stretch, (int, float))
                    or not 1 <= max_stretch <= 8):
                raise ValueError("max_stretch must be a number in [1, 8]")
            node["max_stretch"] = max_stretch
        if joint_limits is not None:
            node["arm"]["joint_limits"] = _joint_limits_pair(joint_limits)
            if max_stretch is not None and max_stretch > 1:
                raise ValueError("joint_limits cannot be combined with max_stretch > 1")
        self._insert({node_id: node})
        return node_id

    def leg(self, node_id: str, *, parent: str, hip_offset: _Point, lengths: _Point,
            bend: str, order: int = 0, joint_limits: Optional[Sequence[float]] = None) -> str:
        """Add a fixed-length leg directly under its hip and return its ID.

        The hip offset is hip-local. Thigh/shin lengths and the ankle target use
        the hip parent's frame (scene coordinates for a root hip). Use
        set_leg_targets to place the ankle; until then X and Y default to zero.
        Direct children use the upper, forearm, and wrist sockets. The optional
        joint_limits pair bounds the interior knee angle, as for an elbow.
        """
        options = {} if joint_limits is None else {"joint_limits": joint_limits}
        leg = self.arm(node_id, parent=parent, shoulder=hip_offset, lengths=lengths,
                       bend=bend, order=order, **options)
        self._nodes[leg]["parent_space_target"] = True
        return leg

    def set_leg_targets(self, node_id: str, keys: Iterable[tuple[float, _Point, object]]) -> None:
        """Replace both target tracks with (seconds, (x, y), outgoing curve) keys."""
        if not self._nodes[node_id].get("parent_space_target"):
            raise ValueError(f"node {node_id!r} is not a leg")
        x_keys: list[_Key] = []
        y_keys: list[_Key] = []
        for seconds, (x, y), curve in keys:
            x_keys.append((seconds, x, curve))
            y_keys.append((seconds, y, curve))
        self.set_keyframes(node_id, "x", x_keys)
        self.set_keyframes(node_id, "y", y_keys)

    def set_socket(self, node_id: str, socket: str) -> None:
        """Attach a direct arm/leg child to the upper, forearm, or wrist frame."""
        self._nodes[node_id]["socket"] = socket

    def set_deform(self, node_id: str, anchors: Iterable[str], *,
                   bend_angles: Optional[Sequence[float]] = None,
                   bend_commands: Optional[Iterable[dict[str, Any]]] = None) -> None:
        """Replace the deformation on an arm's direct child path.

        Supply one anchor per point, counting controls before endpoints. Pass both
        bend keywords for an alternate pose, or omit both to follow the joints
        with just the base path. Rust validates the deformation on save.
        """
        node = self._nodes[node_id]
        if (bend_angles is None) != (bend_commands is None):
            raise ValueError("pass bend_angles and bend_commands together")
        deform: dict[str, Any] = {"anchors": list(anchors)}
        if bend_angles is not None and bend_commands is not None:
            commands = path(bend_commands)["geometry"]["commands"]
            deform["bend"] = {"angles": list(bend_angles), "commands": commands}
        node["deform"] = deform

    def set_keyframes(self, node_id: str, channel: str, keys: Iterable[_Key]) -> None:
        """Replace one track with (seconds, value, outgoing curve) keys."""
        node = self._nodes[node_id]
        track = [deepcopy(key) for key in keys]
        node.setdefault("motion", {})[channel] = track

    def set_fill(self, node_id: str, color: _Color) -> None:
        """Replace the fill of a fillable shape without changing other nodes."""
        node = self._nodes[node_id]
        if "shape" not in node:
            raise ValueError(f"node {node_id!r} has no shape")
        node["shape"]["fill"] = list(color)


def _joint_limits_pair(value: Sequence[float]) -> list[float]:
    error = "joint_limits must be two numbers with 0 <= min < max <= 180"
    if (not isinstance(value, Sequence) or isinstance(value, (str, bytes, bytearray, memoryview))
            or len(value) != 2):
        raise ValueError(error)
    lower, upper = value
    if (any(isinstance(angle, bool) or not isinstance(angle, (int, float)) for angle in (lower, upper))
            or not 0 <= lower < upper <= 180):
        raise ValueError(error)
    return [lower, upper]


def _node(node_id: str, parent: Optional[str], order: int, pivot: Optional[_Point]) -> dict[str, Any]:
    node: dict[str, Any] = {"id": node_id, "parent": parent, "order": order}
    if pivot is not None:
        node["pivot"] = list(pivot)
    return node


class Template(_Nodes):
    """Reusable nodes with local IDs and no scene duration."""


class SceneGraph(_Nodes):
    """A v3 scene with a pixel canvas and tracks stored in seconds."""

    def __init__(self, width: int, height: int, *, duration: float, fps: int) -> None:
        super().__init__()
        self.width = width
        self.height = height
        self.duration = duration
        self.fps = fps

    def instantiate(self, template: Template, namespace: str, *, parent: Optional[str] = None,
                    order: int = 0) -> dict[str, str]:
        """Copy a template beneath a new group; return local-to-instance IDs."""
        if not re.fullmatch(r"[A-Za-z0-9_]+", namespace):
            raise ValueError("namespace must match [A-Za-z0-9_]+")
        ids = {local: f"{namespace}--{local}" for local in template._nodes}
        nodes = {namespace: _node(namespace, parent, order, None)}
        for local, source in template._nodes.items():
            node = deepcopy(source)
            node_id = ids[local]
            node["id"] = node_id
            local_parent = node["parent"]
            node["parent"] = namespace if local_parent is None else ids[local_parent]
            if "visual_link" in node:
                node["visual_link"] = ids[node["visual_link"]]
            nodes[node_id] = node
        self._insert(nodes)
        return ids

    def snapshot(self) -> dict[str, Any]:
        """Return a detached v3 document with node IDs sorted and times normalized."""
        nodes = [deepcopy(self._nodes[node_id]) for node_id in sorted(self._nodes)]
        for node in nodes:
            if "motion" not in node:
                continue
            if not 0 < self.duration < float("inf"):
                raise ValueError("duration must be finite and positive to convert key times")
            node["motion"] = {
                channel: [[seconds / self.duration, value, curve] for seconds, value, curve in keys]
                for channel, keys in node["motion"].items()
            }
        return {"version": 3, "canvas": {"width": self.width, "height": self.height},
                "duration": self.duration, "fps": self.fps, "nodes": nodes}

    def to_json(self) -> str:
        """Encode the snapshot as deterministic JSON, without running the validator."""
        return json.dumps(self.snapshot(), sort_keys=True, separators=(",", ":"), allow_nan=False) + "\n"

    def save(self, directory: _Path, *, validator: _Path,
             edits: Optional[Sequence[dict[str, Any]]] = None,
             edits_from: Optional[_Path] = None) -> Path:
        """Validate and publish a new project with optional normalized edit deltas."""
        if edits is not None and edits_from is not None:
            raise ValueError("pass edits or edits_from, not both")
        files = {"graph.json": self.to_json().encode("utf-8")}
        if edits is not None:
            files[_EDITS] = _encode_json({"version": 3, "nodes": list(edits)})
        if edits_from is not None:
            source = Path(edits_from)
            if not source.is_dir():
                raise NotADirectoryError(f"edits source is not a directory: {source}")
            sidecar = source / _EDITS
            try:
                with sidecar.open("rb") as stream:
                    files[_EDITS] = stream.read(1024 * 1024 + 1)
            except FileNotFoundError:
                if sidecar.is_symlink():
                    raise
        target = Path(directory)
        with TemporaryDirectory(prefix=".trazempo-", dir=target.parent) as scratch:
            staged = Path(scratch) / "project"
            staged.mkdir()
            _write_project(staged, files)
            command = [str(Path(validator).absolute()), staged]
            try:
                result = subprocess.run(command, capture_output=True, check=True)
            except subprocess.CalledProcessError as error:
                message = error.stderr.decode("utf-8", errors="replace").rstrip("\r\n")
                raise GraphError(message or f"validate_graph exited with status {error.returncode}") from error
            if _EDITS in files:
                for line in result.stderr.splitlines():
                    orphan = re.fullmatch(rb"warning: (graph edit targets missing node '[A-Za-z0-9_-]{1,64}')", line)
                    if orphan:
                        warnings.warn(orphan[1].decode("ascii"), GraphEditWarning, stacklevel=2)
            _publish_project(staged, target)
        return target
