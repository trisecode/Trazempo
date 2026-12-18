"""Build proportion-aware +X profile characters using native graph IK."""

from __future__ import annotations

from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass
from math import hypot, radians, sin, sqrt
from types import MappingProxyType
from typing import Optional

from .character import CharacterDefinition
from .graph import Template

__all__ = ['ProfileProportions', 'profile_character']

Point = tuple[float, float]
Painter = Callable[[Template, Mapping[str, str], 'ProfileProportions'], Optional[Mapping[str, str]]]
_SIDES = ('near', 'far')
_ELBOW_LIMITS = (30, 175)
_KNEE_LIMITS = (25, 178)
_PALM = (27, 0)
_SOLE = {'heel': (-22, 24), 'toe': (47, 24)}


def _number(value, low, high):
    return type(value) in (int, float) and low <= value <= high


def _radius(lengths: Point, interior: float) -> float:
    a, b = lengths
    return hypot(a-b, 2*sqrt(a*b)*sin(radians(interior)/2))


@dataclass(frozen=True)
class ProfileProportions:
    """Torso extents and (upper, lower) limb lengths in unscaled pixels."""

    torso_length: float = 152
    torso_width: float = 84
    arm_lengths: Point = (104, 96)
    leg_lengths: Point = (139, 132)

    def __post_init__(self):
        for field in ('torso_length', 'torso_width'):
            if not _number(getattr(self, field), 1, 10_000):
                raise ValueError(f'{field} must be in [1, 10000] px')
        for field in ('arm_lengths', 'leg_lengths'):
            pair = getattr(self, field)
            if (not isinstance(pair, Sequence) or len(pair) != 2 or
                    not all(_number(length, .001, 10_000) for length in pair)):
                raise ValueError(f'{field} must be two lengths in [0.001, 10000] px')
            object.__setattr__(self, field, tuple(pair))

    def _leg_root(self, side: str) -> Point:
        return ((.14 if side == 'near' else -.16)*self.torso_width, 0)

    def neutral_targets(self) -> dict[str, Point]:
        """Fresh semantic target map: wrists shoulder-local, ankles instance-local."""
        result = {}
        leg_reach = _radius(self.leg_lengths, 154)
        for side, elbow, arm_x, stride in (('near', 151, .12, .19), ('far', 162, -.20, -.19)):
            arm_reach = _radius(self.arm_lengths, elbow)
            result[f'arm.{side}.target'] = (arm_reach*arm_x, arm_reach*sqrt(1-arm_x**2))
            result[f'leg.{side}.target'] = (self._leg_root(side)[0]+leg_reach*stride,
                                           leg_reach*sqrt(1-stride**2))
        return result

    @property
    def neutral_floor_y(self) -> float:
        """Instance-local floor at the default flat heel/toe landmarks."""
        return self.neutral_targets()['leg.near.target'][1] + _SOLE['heel'][1]


def _place(nodes, node, point):
    for axis, value in zip('xy', point):
        nodes.set_keyframes(node, axis, [(0, value, 'hold')])


def profile_character(proportions: ProfileProportions = ProfileProportions(), *,
                      arm_stretch: float | None = None, paint: Painter | None = None) -> CharacterDefinition:
    """Snapshot a bent profile rig, optionally dressed by ``paint(template, roles, proportions)``.

    Resolve controls through CharacterInstance.node_id. The painter receives
    local node IDs and may return additional role bindings (e.g. 'face.eye').
    Human limbs use fixed lengths; arm_stretch in (1, 8] replaces elbow limits
    with capped extension. Knees remain human and use instance-space targets.
    """
    if arm_stretch is not None and (not _number(arm_stretch, 1, 8) or arm_stretch == 1):
        raise ValueError('arm_stretch must be in (1, 8]')
    p = proportions
    rig = Template()
    roles = {}

    def group(role, name, parent=None, *, order=0, point=None, socket=None):
        node = rig.group(name, parent=parent, order=order)
        roles[role] = node
        if point is not None:
            _place(rig, node, point)
        if socket is not None:
            rig.set_socket(node, socket)
        return node

    hip = group('hip', 'hip')
    torso = group('torso', 'torso', hip, order=30)
    head = group('head', 'head', torso, order=20, point=(0, -p.torso_length))
    group('face', 'face', head, order=10, point=(0, -32))
    targets = p.neutral_targets()
    for side in _SIDES:
        near = side == 'near'
        arm, leg = f'arm.{side}', f'leg.{side}'
        shoulder = group(arm+'.shoulder', f'{side}_shoulder', torso, order=10 if near else -10,
                         point=((.08 if near else .26)*p.torso_width, -.86*p.torso_length))
        wrist = roles[arm+'.target'] = rig.arm(
            f'{side}_arm', parent=shoulder, shoulder=(0, 0), lengths=p.arm_lengths, bend='clockwise',
            max_stretch=arm_stretch, joint_limits=_ELBOW_LIMITS if arm_stretch is None else None)
        _place(rig, wrist, targets[arm+'.target'])
        ankle = roles[leg+'.target'] = rig.leg(
            f'{side}_leg', parent=hip, hip_offset=p._leg_root(side), lengths=p.leg_lengths,
            bend='counterclockwise', order=18 if near else 12, joint_limits=_KNEE_LIMITS)
        rig.set_leg_targets(ankle, [(0, targets[leg+'.target'], 'hold')])
        for kind, node, label, socket in ((arm, wrist, 'elbow', 'forearm'),
                                          (leg, ankle, 'root', 'upper'),
                                          (leg, ankle, 'knee', 'forearm')):
            group(f'{kind}.{label}', f'{side}_{label}', node, socket=socket)
        hand = group(arm+'.hand', f'{side}_hand', wrist, order=2, socket='wrist')
        rig.set_keyframes(hand, 'rotation', [(0, 69 if near else 92, 'hold')])
        group(arm+'.palm', f'{side}_palm', hand, point=_PALM)
        boot = group(leg+'.boot', f'{side}_boot', ankle, order=2, socket='wrist')
        for label, point in _SOLE.items():
            group(f'{leg}.{label}', f'{side}_{label}', boot, point=point)
    if paint is not None:
        extra = paint(rig, MappingProxyType(roles), p) or {}
        for role in extra:
            if role in roles:
                raise ValueError(f'paint cannot replace rig role {role!r}')
        roles.update(extra)
    return CharacterDefinition(rig, controls=roles)
