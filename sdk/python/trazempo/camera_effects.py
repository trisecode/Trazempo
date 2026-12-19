"""Short, independently switchable accents for a Camera2D scene."""
from copy import deepcopy
from dataclasses import dataclass
from math import isfinite

from .graph import ellipse, path


@dataclass(frozen=True)
class Cue:
    start: int
    frames: int
    intensity: float = 1.0
    origin: tuple = (0, 0)
    travel: float = 0.0

    def validate(self, scene):
        if (type(self.start) is not int or type(self.frames) is not int
                or self.start < 0 or not 1 <= self.frames <= 250
                or self.start + self.frames > round(scene.duration * scene.fps)
                or not isinstance(self.origin, (tuple, list)) or len(self.origin) != 2
                or not all(type(v) in (float, int) and isfinite(v)
                           for v in (*self.origin, self.travel, self.intensity))
                or not 0 <= self.intensity <= 1):
            raise ValueError('invalid effect window, position or intensity')


def _track(scene, node, channel, cue, values):
    # Hold a neutral sample on both sides, including immediately before onset.
    keys = [(0, 0, 'hold')] if cue.start else []
    keys.extend(((cue.start+i)/scene.fps, value, 'hold') for i, value in enumerate(values))
    keys.append(((cue.start+cue.frames)/scene.fps, 0, 'hold'))
    scene.set_keyframes(node, channel, keys)


def _paint(scene, parent, name, cue):
    dust = name == 'dust'
    group = 'accent--' + name
    scene.group(group, parent=parent, order=-1)
    x, y = cue.origin
    times = [i/cue.frames for i in range(cue.frames)]
    _track(scene, group, 'opacity', cue,
           [cue.intensity * (1-t if dust else min(1, 5*(1-t))) for t in times])
    for i in range(7):
        node = f'{group}-{i}'
        if dust:
            radius = (11, 6, 17, 9, 5, 13, 4)[i]
            shape = ellipse((-radius, -radius*1.4), (radius*2, radius*1.4),
                            fill=(255, 219, 151, 192) if i%2 else (194, 106, 64, 164))
            xs = [x-7*i-(42+13*i)*t for t in times]
            ys = [y-(16+10*(i%4))*t*(2-t) for t in times]
        else:
            length = (75, 132, 46, 98, 150, 63, 90)[i]
            shape = path([{'op': 'move_to', 'to': (-length, 0)},
                          {'op': 'line_to', 'to': (0, -2)},
                          {'op': 'line_to', 'to': (-8, 2)}, {'op': 'close'}],
                         fill=(255, 241, 187, 215) if i%2 else (150, 73, 57, 145))
            xs = [x+cue.travel*t-62-65*((3*t+i*.37)%1) for t in times]
            ys = [y+(i-3)*15]*cue.frames
        scene.shape(node, shape, parent=group, order=i)
        _track(scene, node, 'x', cue, xs)
        _track(scene, node, 'y', cue, ys)


def apply_effects(scene, *, speed=None, dust=None, shake=None, camera_id='camera'):
    """Return a detached scene; origin is world-space, shake is screen-space."""
    result = deepcopy(scene)
    focus, lens = camera_id+'--focus', camera_id+'--lens'
    for name, cue in [('speed', speed), ('dust', dust), ('shake', shake)]:
        if cue is None:
            continue
        cue.validate(scene)
        if not cue.intensity:
            continue
        if focus not in result._nodes or result._nodes[focus]['parent'] != lens or lens not in result._nodes:
            raise ValueError('apply Camera2D before effects')
        if name != 'shake':
            _paint(result, focus, name, cue)
            continue
        # Lens translation is outside its rotation and scale, inside the screen anchor.
        if {'x', 'y'}.intersection(result._nodes[lens].get('motion', {})):
            raise ValueError('lens translation is already animated')
        for channel, offsets in [('x', (10, -8, 6, -7)), ('y', (-5, 4, 5, -3))]:
            _track(result, lens, channel, cue,
                   [round(offsets[i%4]*cue.intensity*(1-i/cue.frames), 5) for i in range(cue.frames)])
    return result
