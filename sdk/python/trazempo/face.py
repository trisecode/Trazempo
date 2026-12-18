"""Key independently painted features on a +X profile character."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass, fields

from .character import CharacterInstance
from .graph import Template, ellipse, path, stroke

__all__ = ['FaceStyle', 'apply_face', 'paint_profile_features']

_RGBA = tuple[int, int, int, int]


@dataclass(frozen=True)
class FaceStyle:
    """Painter-local RGBA palette, independent of expression tracks."""

    sclera: _RGBA = (255, 242, 213, 255)
    iris: _RGBA = (40, 60, 58, 255)
    lid: _RGBA = (99, 55, 50, 255)
    brow: _RGBA = (80, 47, 55, 255)
    mouth: _RGBA = (91, 33, 45, 255)
    tongue: _RGBA = (222, 109, 102, 255)

    def __post_init__(self):
        for field in fields(self):
            rgba = getattr(self, field.name)
            if (not _sequence(rgba) or len(rgba) != 4 or
                    any(type(byte) is not int or not 0 <= byte <= 255 for byte in rgba)):
                raise ValueError(f'{field.name} must be four RGBA bytes')
            object.__setattr__(self, field.name, tuple(rgba))


def _sequence(value):
    return isinstance(value, Sequence) and not isinstance(value, (str, bytes, bytearray, memoryview))


def _arc(start, control, end, color, width):
    return path([{'op': 'move_to', 'to': start},
                 {'op': 'quad_to', 'control': control, 'to': end}], stroke=stroke(color, width))


# Bind the closed lid separately from the opening it replaces. The pupil
# inherits the opening's opacity but still has its own local translation.
_ROLES = ('eye', 'lid', 'brow', 'mouth', 'gaze')


def paint_profile_features(art: Template, parent: str, *, style: FaceStyle | None = None) -> dict[str, str]:
    """Paint one feature layer at the T3 face anchor; return painter role bindings.

    Paint a blank +X-profile portrait under the rig's head. Call once per
    template with the rig's ``roles['face']`` as parent; do not layer over
    existing eyes, brow or lips.
    """
    style = FaceStyle() if style is None else style
    eye = art.group('face-eye', parent=parent)
    art.shape('face-sclera', ellipse((13, -25), (17, 10), fill=style.sclera,
                                   stroke=stroke(style.lid, 1.15)), parent=eye)
    gaze = art.shape('face-iris', ellipse((19, -23), (5, 6), fill=style.iris), parent=eye, order=1)
    lid = art.shape('face-lid', _arc((13, -20), (22, -16), (30, -20), style.lid, 2.2),
                    parent=parent, order=1)
    brow = art.shape('face-brow', _arc((12, -30), (20, -35), (30, -31), style.brow, 2.8),
                     parent=parent, order=2, pivot=(21, -31))
    # The resting lip belongs to this same mouth drawing; the scaled aperture
    # covers its center when open. No other set of facial features sits beneath.
    art.shape('face-lip', _arc((21, 2), (26, 5), (34, 2), style.mouth, 1.8), parent=parent, order=3)
    mouth = art.group('face-mouth', parent=parent, order=4, pivot=(27, 2))
    art.shape('face-aperture', ellipse((19, -6), (16, 16), fill=style.mouth), parent=mouth)
    art.shape('face-tongue', ellipse((23, 4), (8, 4), fill=style.tongue), parent=mouth, order=1)
    art.set_keyframes(lid, 'opacity', [(0, 0, 'hold')])
    art.set_keyframes(mouth, 'scale', [(0, 0, 'hold')])
    return dict(zip(('face.' + role for role in _ROLES), (eye, lid, brow, mouth, gaze)))


def _within(value, lower, upper):
    return type(value) in (int, float) and lower <= value <= upper


def _tracks(control, keys, duration):
    if not _sequence(keys) or not 1 <= len(keys) <= 256:
        raise ValueError(f'{control} requires 1 to 256 keys')
    previous = -1
    tracks = {}
    for index, key in enumerate(keys):
        if not _sequence(key) or len(key) != 2:
            raise ValueError(f'{control} keys must be (seconds, value) pairs')
        time, value = key
        if (not _within(time, 0, duration) or not time / duration > previous):
            raise ValueError(f'{control} key times must strictly increase within the scene')
        previous = time / duration
        if control == 'gaze':
            if not _sequence(value) or len(value) != 2 or not all(_within(v, -1, 1) for v in value):
                raise ValueError('gaze values must be (x, y) in [-1, 1]')
            x, y = value
            channels = (('gaze', 'x', 4*x), ('gaze', 'y', y))
        else:
            low = -1 if control == 'brow' else 0
            if not _within(value, low, 1):
                raise ValueError(f'{control} values must be in [{low}, 1]')
            if control == 'eye':
                channels = (('eye', 'opacity', value), ('lid', 'opacity', 1-value))
            elif control == 'brow':
                channels = (('brow', 'y', -3*value), ('brow', 'rotation', -14*value))
            else:
                channels = (('mouth', 'scale', value),)
        curve = 'hold' if index == len(keys)-1 else 'linear'
        for role, channel, baked in channels:
            tracks.setdefault((role, channel), []).append((time, baked, curve))
    return tracks


def apply_face(actor: CharacterInstance, *, eye=None, brow=None, mouth=None, gaze=None) -> None:
    """Replace only the supplied feature tracks on an expressively painted instance.

    Supply 1–256 ``(seconds, value)`` pairs per control. Eye and mouth range
    from closed (0) to open (1); brow from effort (-1) to raised (1); gaze is
    ``(x, y)`` in [-1, 1] on both axes (+X forward, +Y down). Interpolation is
    linear; the nearest keyed value holds outside the keyed interval.
    """
    requested = {name: keys for name, keys in (('eye', eye), ('brow', brow),
                                               ('mouth', mouth), ('gaze', gaze)) if keys is not None}
    if not requested:
        return
    binding = {role: actor.node_id('face.' + role) for role in _ROLES}
    scene = actor._scene
    if type(scene.duration) not in (int, float) or not 0 < scene.duration < float('inf'):
        raise ValueError('scene duration must be finite and positive')
    tracks = {}
    for control, keys in requested.items():
        tracks.update(_tracks(control, keys, scene.duration))
    for (role, channel), keys in tracks.items():
        scene.set_keyframes(binding[role], channel, keys)
