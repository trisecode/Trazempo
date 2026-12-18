"""Compose a Python-authored camera from ordinary v3 scene groups."""

from copy import deepcopy
import re
from typing import Optional, Sequence

from .graph import SceneGraph, Template

__all__ = ["Camera2D"]

_Keys = Sequence[tuple[float, object, object]]
_CURVES = ("linear", "hold", "ease_in", "ease_out", "ease_in_out")


def _bounded(value: object, lower: float, upper: float) -> bool:
    return (isinstance(value, (int, float)) and not isinstance(value, bool)
            and lower <= value <= upper)


def _sequence(value: object) -> bool:
    return isinstance(value, Sequence) and not isinstance(value, (str, bytes, bytearray, memoryview))


def _curve_valid(curve: object) -> bool:
    if isinstance(curve, str):
        return curve in _CURVES
    if not isinstance(curve, dict) or curve.keys() != {"bezier"}:
        return False
    handles = curve["bezier"]
    return (isinstance(handles, (list, tuple)) and len(handles) == 4
            and all(_bounded(value, *bounds) for value, bounds in
                    zip(handles, ((0, 1), (-10, 10), (0, 1), (-10, 10)))))


def _validate_track(name: str, keys: _Keys, duration: float, *, point: bool,
                    limit: float, positive: bool) -> None:
    if not _sequence(keys) or not 1 <= len(keys) <= 256:
        raise ValueError(f"{name} must have 1 to 256 keys")
    previous = -1.0
    for key in keys:
        if not _sequence(key) or len(key) != 3:
            raise ValueError(f"{name} keys must be (seconds, value, curve)")
        seconds, value, curve = key
        if not _bounded(seconds, 0, duration) or seconds / duration <= previous:
            raise ValueError(f"{name} key times must be strictly increasing in [0, duration]")
        previous = seconds / duration
        if point:
            valid = (_sequence(value) and len(value) == 2
                     and all(_bounded(coord, -limit, limit) for coord in value))
        else:
            valid = _bounded(value, 0 if positive else -limit, limit) and (not positive or value > 0)
        if not valid:
            raise ValueError(f"{name} key value is outside its supported range or shape")
        if not _curve_valid(curve):
            raise ValueError(f"{name} key has an invalid curve")


class Camera2D:
    """Tracks of (seconds, value, outgoing curve); omitted tracks are neutral.

    Screen anchor and world focus take pixel pairs, zoom takes a positive
    multiplier, and angle takes clockwise degrees for the camera itself.
    """

    def __init__(self, *, screen_anchor: Optional[_Keys] = None, focus: Optional[_Keys] = None,
                 zoom: Optional[_Keys] = None, angle: Optional[_Keys] = None) -> None:
        self._tracks = deepcopy((screen_anchor, zoom, angle, focus))

    def apply(self, scene: SceneGraph, *, camera_id: str = "camera",
              roots: Optional[Sequence[str]] = None) -> SceneGraph:
        """Return a detached scene with all roots or one contiguous root range wrapped."""
        if not isinstance(scene, SceneGraph):
            raise TypeError("camera requires a SceneGraph")
        if not _bounded(scene.duration, 0.001, 3600):
            raise ValueError("duration must be in [0.001, 3600] seconds")
        if not isinstance(camera_id, str) or not re.fullmatch(r"[A-Za-z0-9_-]{1,56}", camera_id):
            raise ValueError("camera_id must match [A-Za-z0-9_-]{1,56}")
        anchor, lens, focus = (f"{camera_id}--{role}" for role in ("anchor", "lens", "focus"))
        if len(scene._nodes) + 3 > 4096:
            raise ValueError("graph supports at most 4096 nodes including camera groups")

        ordered = sorted((node["order"], node_id) for node_id, node in scene._nodes.items()
                         if node["parent"] is None)
        first, end = _root_range(ordered, roots)
        bindings = (
            ("screen_anchor", anchor, ("x", "y"), 1, 10000),
            ("zoom", lens, ("scale",), 1, 10000),
            ("angle", lens, ("rotation",), -1, 3600),
            ("focus", focus, ("x", "y"), -1, 10000),
        )
        for keys, (name, _, channels, _, limit) in zip(self._tracks, bindings):
            if keys is not None:
                _validate_track(name, keys, scene.duration, point=len(channels) == 2,
                                limit=limit, positive=name == "zoom")

        order = ordered[first][0] if ordered else 0
        groups = Template()
        groups.group(anchor, order=order)
        groups.group(lens, parent=anchor)
        groups.group(focus, parent=lens)
        for keys, (_, node_id, channels, sign, _) in zip(self._tracks, bindings):
            if keys is not None:
                for axis, channel in enumerate(channels):
                    groups.set_keyframes(node_id, channel, (
                        (seconds, sign * (value[axis] if len(channels) == 2 else value), curve)
                        for seconds, value, curve in keys
                    ))

        result = deepcopy(scene)
        result._insert(groups._nodes)
        for _, node_id in ordered[first:end]:
            result._nodes[node_id]["parent"] = focus

        # At equal orders the new ID can sort outside its required slot. Only
        # then renumber the root siblings, keeping their relative draw order.
        outer = ordered[:first] + [(order, anchor)] + ordered[end:]
        if outer != sorted(outer):
            for order, (_, node_id) in enumerate(outer):
                result._nodes[node_id]["order"] = order
        if len(result.to_json().encode("utf-8")) > 1024 * 1024:
            raise ValueError("graph exceeds 1 MiB including camera groups")
        return result


def _root_range(ordered: list[tuple[int, str]], roots: Optional[Sequence[str]]) -> tuple[int, int]:
    if roots is None:
        return 0, len(ordered)
    error = "roots must be distinct scene root IDs"
    if not _sequence(roots) or not roots or not all(isinstance(node_id, str) for node_id in roots):
        raise ValueError(error)
    selected = set(roots)
    indices = [i for i, (_, node_id) in enumerate(ordered) if node_id in selected]
    if len(indices) != len(roots):
        raise ValueError(error)
    first, end = indices[0], indices[-1] + 1
    if end - first != len(indices):
        raise ValueError("selected roots must be contiguous in draw order")
    return first, end
