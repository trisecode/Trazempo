"""The canal chase: a walk into five strides and a closing wipe."""
from functools import partial

from trazempo.camera import Camera2D
from trazempo.face import apply_face
from trazempo.graph import SceneGraph, ellipse, rect
from trazempo.retarget import retarget_motion
from trazempo.rig import profile_character

from .cast_v07 import T6_PROFILES, paint, study_score
from .objects_hands import _value

FLOOR = 980
# Source seconds, destination seconds and additional world-space strides.
BEATS = [(1.5, 0, 2.5, 0), (3, 2.5, 1.2, 0)] + [
    (4.5, 3.7 + i * 1.2, 1.2, i) for i in range(4)]


def color(rgb):
    return [*bytes.fromhex(rgb), 255]


def _canal(scene):
    def block(name, x, y, w, h, ink, layer, shape=rect):
        scene.shape(name, shape((x, y), (w, h), fill=color(ink)), order=layer)

    block('sky', -1000, -300, 4400, 1400, 'ffdfaf', -45)
    block('sun', 990, 370, 330, 330, 'fff8d9', -44, ellipse)
    for i in range(16):
        x = -650 + i * 185
        y = (585, 519, 620, 464, 555)[i % 5]
        block(f'tower-{i}', x, y, 176, 830-y, 'e8aa85', -40)
        block(f'cap-{i}', x+28, y-22, 72, 30, 'e8aa85', -41)
        for j in range(3):
            block(f'light-{i}-{j}', x+16+j*52, y+29, 32, 54, 'ffdfaf', -39)
    block('canal', -1000, 720, 4500, 300, '419b9b', -36)
    for i in range(54):
        block(f'ripple-{i}', -240 + i*43, 731+(i*47)%130, 65+i%7*11, 5,
              ('ffd791', '89cabb', '57b6b1')[i%3], -34)
    for i in range(15):
        x = -200 + i*180
        block(f'rail-{i}', x, 838, 23, 146, '195666', -28)
        block(f'brass-{i}', x-3, 820, 29, 20, 'e3a150', -27)
    block('rail', -600, 850, 3800, 16, '154e5b', -26)
    block('paving', -600, FLOOR, 3800, 490, '213844', -20)
    block('curb', -600, FLOOR, 3800, 14, 'efa975', -18)
    for i in range(14):
        block(f'kerb-{i}', -200+i*180, 1012, 148, 6, '49767a', -17)
    block('pool', -74, 974, 148, 13, '142f3c', -2, ellipse)


def _stride(node, duration, stride):
    # Use the first run cycle only for the walk-to-flight transition. Subsequent
    # cycles match at both ends, including planted sole and forearm orientation.
    for axis, keys in node.get('motion', {}).items():
        if len(keys) <= 1:
            continue
        track = []
        advance = axis == 'x' and node['id'] in ('pip--hip', 'pip--near_leg', 'pip--far_leg')
        for start, dest, length, repeat in BEATS:
            offset = repeat * stride if advance else 0
            track.append([dest / 10, _value(node, axis, start/duration) + offset, 'linear'])
            for t, value, curve in keys:
                phase = (t * duration - start) / 1.5
                if 1e-8 < phase < 1 - 1e-8:
                    track.append([(dest + length * phase) / 10, value + offset, curve])
        track.append([.85, _value(node, axis, 6/duration) + (3*stride if advance else 0), 'hold'])
        node['motion'][axis] = track


def build(index):
    if index != 6:
        raise ValueError('expected shot 6')
    score = study_score().repeat('run', 2)
    profile = next(p for name, _, p in T6_PROFILES if name == 'short')
    result = retarget_motion(score, profile, origin_x=325, floor_y=FLOOR)
    scene = SceneGraph(1920, 1080, duration=score.duration, fps=24)
    actor = profile_character(profile, paint=partial(paint, who='pip', rear_arm=True)).instantiate(scene, 'pip')
    result.apply(actor)
    apply_face(actor, eye=[(0, 1), (2.06, 1), (2.13, 0), (2.21, 1)],
               brow=[(0, .6), (2.5, .9), (3, -.8)], gaze=[(0, (-1, 0)), (2.4, (-1, 0)), (2.72, (1, 0))],
               mouth=[(0, .1), (3, .48)])
    nodes = {node['id']: node for node in scene.snapshot()['nodes']}
    hip = nodes['pip--hip']
    stride = _value(hip, 'x', 6/score.duration) - _value(hip, 'x', 4.5/score.duration)
    for node in nodes.values():
        _stride(node, score.duration, stride)
    stage = SceneGraph(1920, 1080, duration=10, fps=24)
    _canal(stage)
    camera = Camera2D(screen_anchor=[(0, (960, 540), 'hold')],
                      focus=[(0, (585, 752), 'linear'), (2.5, (774, 752), 'linear'),
                             (5.3, (990, 752), 'linear'), (8.5, (990, 752), 'hold')],
                      zoom=[(0, 1.74, 'linear'), (2.5, 1.62, 'linear'), (5.3, 1.86, 'hold')])
    graph = camera.apply(stage).snapshot()
    for node in graph['nodes']:
        if node['id'] == 'pool':
            node['motion'] = {'x': hip['motion']['x']}
    nodes['pip']['parent'] = 'camera--focus'
    graph['nodes'].extend(nodes.values())
    graph['nodes'].extend([
        {'id': 'closing', 'parent': None, 'order': 100,
         'motion': {'y': [[0, 1100, 'hold'], [.824, 1100, 'linear'], [.85, 0, 'hold']]}},
        {'id': 'ink', 'parent': 'closing', 'order': 0,
         'shape': rect((0, 0), (1920, 1080), fill=color('153943'))},
        {'id': 'end', 'parent': 'closing', 'order': 1, 'shape': {
            'geometry': {'kind': 'text', 'text': 'FIN', 'origin': [960, 581], 'size': 140, 'align': 'center'},
            'fill': color('ffdb87')}},
    ])
    return graph, []
