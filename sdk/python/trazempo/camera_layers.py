"""Add depth offsets to a single editable v3 camera rig."""

from collections import defaultdict
from dataclasses import dataclass
import re
from typing import Sequence

from .camera import Camera2D, _bounded, _sequence
from .graph import SceneGraph, Template

__all__ = ["ParallaxLayer", "apply_parallax"]

_PARENT_FRAME = {"socket", "deform", "visual_link", "parent_space_target"}
_SPATIAL = {"x", "y", "rotation", "scale"}


@dataclass(frozen=True)
class ParallaxLayer:
    """A stable offset group ID, contiguous sibling IDs, and a pan ratio."""

    id: str
    nodes: Sequence[str]
    ratio: float


def apply_parallax(
    scene: SceneGraph, camera: Camera2D, *, reference_center: tuple[float, float],
    layers: Sequence[ParallaxLayer], hud: Sequence[str] = (), camera_id: str = "camera",
) -> SceneGraph:
    """Return a detached scene; unlisted world nodes keep the primary camera."""
    if not isinstance(scene, SceneGraph) or not isinstance(camera, Camera2D):
        raise TypeError("parallax requires a SceneGraph and Camera2D")
    if (not _sequence(reference_center) or len(reference_center) != 2
            or not all(_bounded(coord, -10000, 10000) for coord in reference_center)):
        raise ValueError("reference_center must be a world pixel pair within ±10000")
    if not _sequence(layers) or any(not isinstance(layer, ParallaxLayer) for layer in layers):
        raise ValueError("layers must be a sequence of ParallaxLayer values")
    roots = {node_id for node_id, node in scene._nodes.items() if node["parent"] is None}
    if not _sequence(hud) or any(not isinstance(node_id, str) or node_id not in roots for node_id in hud):
        raise ValueError("hud must contain distinct scene root IDs")
    if len(set(hud)) != len(hud):
        raise ValueError("hud must contain distinct scene root IDs")
    world_roots = roots.difference(hud)
    if not world_roots:
        raise ValueError("at least one world root must remain outside the hud")
    if len(scene._nodes) + 3 + len(layers) > 4096:
        raise ValueError("graph supports at most 4096 nodes including camera and layer groups")

    result = camera.apply(scene, camera_id=camera_id, roots=sorted(world_roots))
    nodes = result._nodes
    focus_id = f"{camera_id}--focus"
    children = defaultdict(list)
    for node_id in sorted(nodes, key=lambda node_id: (nodes[node_id]["order"], node_id)):
        children[nodes[node_id]["parent"]].append(node_id)
    world = set()
    pending = children[focus_id][:]
    while pending:
        node_id = pending.pop()
        world.add(node_id)
        pending.extend(children[node_id])

    # Each selected sibling run is replaced in place by one offset group.
    owners = {}
    groups = Template()
    focus = nodes[focus_id].get("motion", {})
    for layer in layers:
        if not isinstance(layer.id, str) or not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", layer.id):
            raise ValueError("layer ID must match [A-Za-z0-9_-]{1,64}")
        if not _bounded(layer.ratio, 0, 10000):
            raise ValueError("layer ratio must be in [0, 10000]")
        if (not _sequence(layer.nodes) or not layer.nodes
                or any(not isinstance(node_id, str) or node_id not in world for node_id in layer.nodes)):
            raise ValueError("each layer must select existing world nodes")
        members = set(layer.nodes)
        if len(members) != len(layer.nodes) or not owners.keys().isdisjoint(members):
            raise ValueError("layer member IDs must be unique across layers")
        parent = nodes[layer.nodes[0]]["parent"]
        positions = [index for index, node_id in enumerate(children[parent]) if node_id in members]
        if len(positions) != len(members) or positions[-1] - positions[0] + 1 != len(members):
            raise ValueError("each layer must select contiguous siblings in draw order")
        first = children[parent][positions[0]]
        groups.group(layer.id, parent=parent, order=nodes[first]["order"])
        owners.update(dict.fromkeys(members, layer.id))
        if layer.ratio != 1:
            for axis, reference in zip("xy", reference_center):
                offsets = [(seconds, (layer.ratio - 1) * (value + reference), curve)
                           for seconds, value, curve in focus.get(axis, [(0, 0, "hold")])]
                if not all(_bounded(offset, -10000, 10000) for _, offset, _ in offsets):
                    raise ValueError(f"layer {layer.id!r} offset keys must be within ±10000 pixels")
                groups.set_keyframes(layer.id, axis, offsets)

    for node_id in owners:
        node = nodes[node_id]
        if _PARENT_FRAME.intersection(node):
            raise ValueError(f"layer cannot reparent parent-dependent node {node_id!r}")
        parent = node["parent"]
        while parent != focus_id:
            if parent in owners:
                raise ValueError("layer selections must not be nested")
            ancestor = nodes[parent]
            if ((_PARENT_FRAME | {"arm"}).intersection(ancestor)
                    or _SPATIAL.intersection(ancestor.get("motion", {}))):
                raise ValueError("parallax offsets require spatially untransformed ancestors below the camera")
            parent = ancestor["parent"]

    result._insert(groups._nodes)
    for parent in {nodes[node_id]["parent"] for node_id in owners}:
        outer = []
        for node_id in children[parent]:
            layer_id = owners.get(node_id)
            if layer_id is None:
                outer.append(node_id)
            else:
                nodes[node_id]["parent"] = layer_id
                if not outer or outer[-1] != layer_id:
                    outer.append(layer_id)
        # A new ID can sort differently at an order tie; renumber only then.
        if outer != sorted(outer, key=lambda node_id: (nodes[node_id]["order"], node_id)):
            for order, node_id in enumerate(outer):
                nodes[node_id]["order"] = order
    if len(result.to_json().encode("utf-8")) > 1024 * 1024:
        raise ValueError("graph exceeds 1 MiB including layer groups")
    return result
