"""Reusable character art and scene-local overrides for graph v3."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from copy import copy, deepcopy
from dataclasses import dataclass
from types import MappingProxyType

from .graph import SceneGraph, Template

__all__ = ["CharacterDefinition", "CharacterInstance"]


def _style(preset, texture):
    if type(texture) is not bool or (texture and preset is None):
        raise ValueError("texture requires a preset and a boolean flag")
    if preset is None:
        return None
    if not isinstance(preset, str) or preset not in ("cartoon", "anime", "minimal"):
        raise ValueError("style must be cartoon, anime, minimal or None")
    return {"preset": preset, **({"texture": True} if texture else {})}


def _lookup(bindings, name, kind):
    if not isinstance(name, str) or name not in bindings:
        raise ValueError(f"unknown {kind}: {name!r}")
    return bindings[name]


def _bindings(bindings, nodes, kind):
    if not isinstance(bindings, Mapping):
        raise ValueError(f"{kind} bindings must be a mapping")
    result = dict(bindings)
    for name, node in result.items():
        if not isinstance(name, str) or not name:
            raise ValueError(f"{kind} names must be nonempty strings")
        if not isinstance(node, str) or node not in nodes:
            raise ValueError(f"{kind} {name!r} refers to missing template node {node!r}")
    if len(set(result.values())) != len(result):
        raise ValueError(f"{kind} bindings must refer to distinct template nodes")
    return MappingProxyType(result)


def _apply(target, changes, ids=None):
    for local, channel, value in changes:
        node = local if ids is None else ids[local]
        if channel == "fill":
            target.set_fill(node, value)
        else:
            target.set_keyframes(node, channel, [(0, value, "hold")])


@dataclass(frozen=True, init=False, eq=False)
class CharacterDefinition:
    """Own a snapshot of a Template and its semantic node bindings."""

    _template: Template
    _controls: Mapping[str, str]
    _garments: Mapping[str, str]

    def __init__(self, template: Template, *, controls: Mapping[str, str],
                 garments: Mapping[str, str] | None = None, default_garment: str | None = None):
        source = deepcopy(template)
        # Template exposes no public node lookup; inspect the detached art only
        # to check bindings and channel compatibility. Mutations use graph APIs.
        object.__setattr__(self, "_template", source)
        object.__setattr__(self, "_controls", _bindings(controls, source._nodes, "control"))
        options = {} if garments is None else garments
        object.__setattr__(self, "_garments", _bindings(options, source._nodes, "garment"))
        if self._garments and default_garment is None:
            raise ValueError("default_garment is required when garments are supplied")
        _apply(source, self._changes(default_garment, None, None))

    def _changes(self, garment, colors, pose):
        changes = []
        if garment is not None:
            _lookup(self._garments, garment, "garment")
            changes.extend((local, "opacity", int(option == garment))
                           for option, local in self._garments.items())
        for kind, values in (("colors", colors), ("pose", pose)):
            if values is not None and not isinstance(values, Mapping):
                raise ValueError(f"{kind} must be a mapping of control names to values")
        for control, rgba in (colors or {}).items():
            local = _lookup(self._controls, control, "control")
            shape = self._template._nodes[local].get("shape")
            if shape is None or shape["geometry"]["kind"] == "line":
                raise ValueError(f"control {control!r} is not a fillable shape")
            if (not isinstance(rgba, Sequence) or len(rgba) != 4 or
                    any(type(byte) is not int or not 0 <= byte <= 255 for byte in rgba)):
                raise ValueError(f"color for {control!r} must be four RGBA bytes")
            changes.append((local, "fill", tuple(rgba)))
        for control, degrees in (pose or {}).items():
            local = _lookup(self._controls, control, "control")
            if "arm" in self._template._nodes[local]:
                raise ValueError(f"control {control!r} does not support rotation")
            if type(degrees) not in (int, float) or not -3600 <= degrees <= 3600:
                raise ValueError(f"rotation for {control!r} must be a number in [-3600, 3600]")
            changes.append((local, "rotation", degrees))
        return changes

    def variant(self, *, garment: str | None = None, colors: Mapping[str, Sequence[int]] | None = None,
                pose: Mapping[str, float] | None = None) -> CharacterDefinition:
        """Return an independent definition with the given defaults replaced."""
        changes = self._changes(garment, colors, pose)
        art = deepcopy(self._template)
        _apply(art, changes)
        variant = copy(self)
        object.__setattr__(variant, "_template", art)
        return variant

    def styled(self, preset: str, *, texture: bool = False,
               roles: Mapping[str, str] | None = None) -> CharacterDefinition:
        """Return detached artwork defaults. Roles map shape controls to paint semantics."""
        style = _style(preset, texture)
        if style is None:
            raise ValueError("a styled definition requires a preset")
        if roles is not None and not isinstance(roles, Mapping):
            raise ValueError("roles must map shape controls to paint roles")
        art = deepcopy(self._template)
        for control, role in (roles or {}).items():
            node = art._nodes[_lookup(self._controls, control, "control")]
            if "shape" not in node or not isinstance(role, str) or role not in ("skin", "hair", "cloth", "metal", "detail", "ground", "prop", "background"):
                raise ValueError(f"invalid paint role for {control!r}")
            node["paint_role"] = role
        result = copy(self)
        object.__setattr__(result, "_template", art)
        object.__setattr__(result, "_style_default", style)
        return result

    _style_default = None

    def instantiate(self, scene: SceneGraph, namespace: str, *, parent: str | None = None,
                    order: int = 0) -> CharacterInstance:
        """Copy this definition into a SceneGraph and return its local handle."""
        ids = scene.instantiate(self._template, namespace, parent=parent, order=order)
        if self._style_default is not None:
            scene._nodes[namespace]["style"] = dict(self._style_default)
        return CharacterInstance(namespace, scene, self, MappingProxyType(ids))


@dataclass(frozen=True, eq=False)
class CharacterInstance:
    """A handle to the controls of one placed character."""

    root_id: str
    _scene: SceneGraph
    _definition: CharacterDefinition
    _ids: Mapping[str, str]

    def node_id(self, control: str) -> str:
        """Resolve a semantic name to this instance's stable graph node ID."""
        return self._ids[_lookup(self._definition._controls, control, "control")]

    def override(self, *, garment: str | None = None, colors: Mapping[str, Sequence[int]] | None = None,
                 pose: Mapping[str, float] | None = None) -> None:
        """Replace only the requested values on this placed character."""
        _apply(self._scene, self._definition._changes(garment, colors, pose), self._ids)

    def set_style(self, preset: str | None, *, texture: bool = False) -> None:
        """Select a local paint preset, or remove it without changing the artwork."""
        style = _style(preset, texture)
        root = self._scene._nodes[self.root_id]
        if style is None:
            root.pop("style", None)
        else:
            root["style"] = style

    @property
    def facing(self) -> str:
        """Initial body profile. Reading it never adds keys to legacy scenes."""
        root = self._scene._nodes[self.root_id]
        return root.get('facing', {}).get('initial', 'right')

    def face(self, direction: str) -> None:
        """Place a profile before scheduling turns. Do not reinterpret existing cues."""
        if direction not in ('left', 'right'):
            raise ValueError("direction must be left or right")
        if direction == self.facing:
            return
        root = self._scene._nodes[self.root_id]
        if root.get('facing', {}).get('turns'):
            raise ValueError("choose initial facing before adding turns")
        if direction == 'right':
            root.pop('facing', None)
        else:
            root['facing'] = {'initial': direction, 'turns': []}

    def facing_at(self, seconds: float) -> str:
        """Dominant profile; at the frontal midpoint ownership passes to the destination."""
        if type(seconds) not in (float, int) or not 0 <= seconds <= self._scene.duration:
            raise ValueError("time outside scene")
        turns = self._scene._nodes[self.root_id].get('facing', {}).get('turns', ())
        left = self.facing == 'left'
        for cue in turns:
            if seconds < cue['start'] + cue['duration'] / 2:
                break
            left = not left
        return 'left' if left else 'right'

    def turn_to(self, direction: str, *, duration: float, start: float = 0,
                support: str = 'near') -> None:
        """Append a half turn, in scene seconds; support names the starting foot."""
        if direction not in ('left', 'right') or support not in ('near', 'far'):
            raise ValueError("expected left/right direction and near/far support")
        if (type(start) not in (int, float) or type(duration) not in (int, float)
                or not 0 <= start < start + duration <= self._scene.duration < float('inf')):
            raise ValueError("turn must have positive duration and fit in the scene")
        root = self._scene._nodes[self.root_id]
        turns = root.get('facing', {}).get('turns', [])
        if len(turns) >= 256:
            raise ValueError("at most 256 turns per character")
        if turns and start < turns[-1]['start'] + turns[-1]['duration']:
            raise ValueError("turns must be ordered and cannot overlap")
        if direction == self.facing_at(start):
            raise ValueError("a half turn must change the body profile")
        cue = {'start': start, 'duration': duration, 'support': support}
        root['facing'] = {'initial': self.facing, 'turns': [*turns, cue]}
