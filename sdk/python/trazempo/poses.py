"""Capture and reuse static controller poses on semantic profile rigs."""

from __future__ import annotations

from collections.abc import Iterable, Mapping
from dataclasses import dataclass
import json
from types import MappingProxyType

from .character import CharacterInstance, _apply

__all__ = ['ARM_ROLES', 'Pose', 'apply_pose', 'capture_pose']

_XY = ('x', 'y')
_ROTATION = ('rotation',)
_TRANSFORM = (*_XY, *_ROTATION)
_VERSION = 1

# The writable body controls, their parent roles and their native frames.
# Geometry anchors and appearance/face channels are deliberately not pose data.
_CONTROLS = {
    'hip': (_TRANSFORM, None, 'transform'),
    'torso': (_ROTATION, 'hip', 'transform'),
    'head': (_ROTATION, 'torso', 'transform'),
}
for _side in ('near', 'far'):
    _arm, _leg = f'arm.{_side}', f'leg.{_side}'
    _CONTROLS.update({
        f'{_arm}.shoulder': (_TRANSFORM, 'torso', 'transform'),
        f'{_arm}.target': (_XY, f'{_arm}.shoulder', 'arm'),
        f'{_arm}.hand': (_ROTATION, f'{_arm}.target', 'wrist'),
        f'{_leg}.target': (_XY, 'hip', 'leg'),
        f'{_leg}.boot': (_ROTATION, f'{_leg}.target', 'wrist'),
    })
ARM_ROLES = tuple(role for role in _CONTROLS if role.startswith('arm.'))


def _value(role, channel, value):
    bound = 3600 if channel == 'rotation' else 10_000
    if type(value) not in (int, float) or not -bound <= value <= bound:
        raise ValueError(f'pose control {role!r} channel {channel!r} must be a number in [-{bound}, {bound}]')
    return float(value) if value else 0.0


def _json_object(pairs):
    result = {}
    for name, value in pairs:
        if name in result:
            raise ValueError(f'duplicate pose JSON field {name!r}')
        result[name] = value
    return result


def _invalid_constant(constant):
    raise ValueError(f'invalid pose JSON constant {constant}')


@dataclass(frozen=True, init=False)
class Pose:
    """An immutable name and a complete map of static local control values."""

    __slots__ = ('name', 'values')
    name: str
    values: Mapping[str, Mapping[str, float]]
    __hash__ = None

    def __init__(self, name: str, values: Mapping[str, Mapping[str, float]]):
        if (not isinstance(name, str) or not name.strip()
                or any(0xd800 <= ord(char) <= 0xdfff for char in name)):
            raise ValueError('pose name must be a nonempty Unicode string without unpaired surrogates')
        if not isinstance(values, Mapping):
            raise ValueError('pose values must be a mapping of roles to channels')
        normalized = {}
        for role, (channels, _, _) in _CONTROLS.items():
            if role not in values:
                raise ValueError(f'missing pose role {role!r}')
            source = values[role]
            if not isinstance(source, Mapping) or set(source) != set(channels):
                raise ValueError(f"pose role {role!r} must contain exactly these channels: {', '.join(channels)}")
            normalized[role] = MappingProxyType({channel: _value(role, channel, source[channel])
                                                 for channel in channels})
        for role in values:
            if role not in _CONTROLS:
                raise ValueError(f'unknown pose role {role!r}')
        object.__setattr__(self, 'name', name)
        object.__setattr__(self, 'values', MappingProxyType(normalized))

    def to_json(self) -> str:
        """Encode version 1 as sorted, compact JSON with a final newline."""
        values = {role: dict(channels) for role, channels in self.values.items()}
        return json.dumps({'version': _VERSION, 'name': self.name, 'values': values},
                          sort_keys=True, separators=(',', ':'), allow_nan=False) + '\n'

    @classmethod
    def from_json(cls, source: str) -> Pose:
        """Load a complete version-1 pose from a JSON string; no file I/O."""
        if not isinstance(source, str):
            raise ValueError('pose JSON must be a string')
        try:
            document = json.loads(source, object_pairs_hook=_json_object, parse_constant=_invalid_constant)
        except json.JSONDecodeError as error:
            raise ValueError(f'invalid pose JSON: {error}') from error
        if not isinstance(document, dict) or set(document) != {'version', 'name', 'values'}:
            raise ValueError('pose JSON must contain exactly version, name, and values')
        version = document['version']
        if type(version) is not int or version != _VERSION:
            raise ValueError(f'unsupported pose version {version!r}')
        return cls(document['name'], document['values'])


def _control_id(instance, role):
    try:
        return instance.node_id(role)
    except ValueError as error:
        raise ValueError(f'missing pose control {role!r} on instance {instance.root_id!r}') from error


def _resolve(instance, role, resolved):
    if role in resolved:
        return resolved[role]
    node_id = _control_id(instance, role)
    # The graph SDK exposes writes and normalized snapshots, not per-node
    # authored tracks in seconds. Read only; never mutate the backing nodes.
    node = instance._scene._nodes.get(node_id)
    if node is None:
        raise ValueError(f'missing pose control {role!r} on instance {instance.root_id!r}')
    _, parent, kind = _CONTROLS[role]

    def incompatible(expected):
        raise ValueError(f'incompatible pose control {role!r} on instance {instance.root_id!r}: expected {expected}')

    is_ik = 'arm' in node
    is_leg = node.get('parent_space_target', False)
    if kind == 'arm' and (not is_ik or is_leg):
        incompatible('a shoulder-local arm target')
    if kind == 'leg' and (not is_ik or not is_leg):
        incompatible('an instance-local leg target')
    if kind in ('transform', 'wrist') and is_ik:
        incompatible('a non-IK transform')
    if kind == 'wrist':
        if node.get('socket') != 'wrist':
            incompatible("the 'wrist' socket")
    elif 'socket' in node:
        incompatible('a control without a socket')
    parent_id = instance.root_id if parent is None else _control_id(instance, parent)
    if node['parent'] != parent_id:
        incompatible('the instance root as parent' if parent is None else f'parent role {parent!r}')
    if parent is not None:
        _resolve(instance, parent, resolved)
    resolved[role] = node_id, node
    return resolved[role]


def _static_value(motion, role, channel, duration):
    if channel not in motion:
        return 0.0
    track = motion[channel]
    context = f'pose control {role!r} channel {channel!r}'
    if not track:
        raise ValueError(f'{context} has an empty track')
    if len(track) > 1:
        raise ValueError(f'{context} has multiple keys; capture requires static tracks')
    key = track[0]
    if not isinstance(key, (tuple, list)) or len(key) != 3:
        raise ValueError(f'{context} must have a (seconds, value, curve) key')
    seconds, value, _ = key
    if (type(seconds) not in (int, float) or not 0 < duration < float('inf')
            or not 0 <= seconds <= duration):
        raise ValueError(f'{context} has a key time outside the scene')
    return value


def capture_pose(name: str, instance: CharacterInstance) -> Pose:
    """Read a complete static profile pose; fail on any multikey pose track."""
    resolved = {}
    values = {}
    for role, (channels, _, _) in _CONTROLS.items():
        _, node = _resolve(instance, role, resolved)
        motion = node.get('motion', {})
        values[role] = {channel: _static_value(motion, role, channel, instance._scene.duration)
                        for channel in channels}
    return Pose(name, values)


def _selection(roles):
    if roles is None:
        return tuple(_CONTROLS)
    if isinstance(roles, (str, bytes)):
        raise ValueError('pose roles must be an iterable of role names, not a string')
    seen = set()
    for role in roles:
        if not isinstance(role, str) or role not in _CONTROLS:
            raise ValueError(f'unknown pose role {role!r}')
        if role in seen:
            raise ValueError(f'duplicate pose role {role!r}')
        seen.add(role)
    return tuple(role for role in _CONTROLS if role in seen)


def apply_pose(pose: Pose, instance: CharacterInstance, *, roles: Iterable[str] | None = None) -> None:
    """Replace selected body channels with holds at zero, after full preflight."""
    resolved = {}
    changes = []
    for role in _selection(roles):
        node_id, _ = _resolve(instance, role, resolved)
        changes.extend((node_id, channel, value) for channel, value in pose.values[role].items())
    _apply(instance._scene, changes)
