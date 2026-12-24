"""Polish Vela's left-facing door shots in detached v0.12.1 graph snapshots."""

from copy import deepcopy
from math import remainder

from .facing_contacts import _baked, _transverse
from .objects_hands import _envelope, _forearm, _value


def _gesture(seconds, beats):
    for (start, x, y), (end, u, v) in zip(beats, beats[1:]):
        if seconds <= end:
            w = (seconds - start) / (end - start)
            w = w * w * (3 - 2 * w)
            return x + (u - x) * w, y + (v - y) * w
    return beats[-1][1:]


def _fit(nodes, side, duration, grip, shift):
    arm = nodes[f'vela--{side}_arm']
    hand = nodes[f'vela--{side}_hand']
    if arm['arm']['bend'] != 'counterclockwise':
        raise ValueError('expected a rebased v0.12.1 arm')
    # The character reflection already mirrors the elbow. Undo the second
    # reversal of the joint and the sleeve folds, including linked rear paint.
    arm['arm']['bend'] = 'clockwise'
    for n in nodes.values():
        parent = nodes.get(n.get('parent'), {})
        if 'deform' in n and parent.get('visual_link', parent.get('id')) == arm['id']:
            for shape in (n['shape']['geometry'], n['deform'].get('bend', {})):
                if 'commands' in shape:
                    shape['commands'] = _transverse(shape['commands'])

    start, end = grip['t0'], grip['t1']
    rest = (26., 213.)
    def contact(t):
        return (_value(arm, 'x', t / duration) + shift, _value(arm, 'y', t / duration))

    approach = [(0., *rest), (start - .65, *rest), (start, *contact(start))]
    release = [(end, *contact(end))]
    if shift:
        # Greet Pip in front of the chest, not over the crown of the head.
        release += [(3.75, 164., 54.), (4.45, 153., -52.), (4.85, 127., -63.),
                    (5.4, 165., -32.), (5.95, 163., 54.), (6.9, *rest)]
    else:
        release.append((end + .75, *rest))

    clock = {i / 96 for i in range(round(duration * 96) + 1)} | {start, end}
    clock.update(p * duration for axis in ('x', 'y') for p, _, _ in arm['motion'][axis])
    xs, ys, angles = [], [], []
    envelope = _envelope(arm['arm'])
    for t in sorted(clock):
        if side == 'far':
            x, y = -_value(arm, 'x', t / duration) - 24., _value(arm, 'y', t / duration)
        elif start <= t <= end:
            x, y = contact(t)
        else:
            x, y = _gesture(t, approach if t < start else release)
        pose = {'arm': arm['arm'], 'motion': {'x': [[0, x, 'hold']], 'y': [[0, y, 'hold']]}}
        _, angle = _forearm(pose, 0., envelope)
        if angles:
            angle = angles[-1][1] + remainder(angle - angles[-1][1], 360.)
        xs.append((t, x))
        ys.append((t, y))
        angles.append((t, angle))

    def track(samples, tolerance):
        keys = []
        for low, high, error in [(0, start, .15), (start, end, tolerance), (end, duration, .15)]:
            segment = _baked([(t, v) for t, v in samples if low <= t <= high], error, [])
            if keys and keys[-1][0] == low:
                keys.pop()
            keys.extend(segment)
        return [[t / duration, value, curve] for t, value, curve in keys]
    arm['motion'].update(x=track(xs, .02), y=track(ys, .02))
    hand['motion']['rotation'] = track(angles, .12)


def door_performance(graph, contacts):
    """Return a new graph for the object showcase or the workshop entrance."""
    result = deepcopy(graph)
    nodes = {n['id']: n for n in result['nodes']}
    root = nodes['vela']
    grip = next(c for c in contacts['contacts'] if c['id'] == 'door-handle')
    duration = result['duration']
    if (root.get('facing') != {'initial': 'left', 'turns': []} or
            (duration, grip['actor_id'], grip['hand']) not in ((10, 'vela', 'near'), (25, 'vela', 'near'))):
        raise ValueError('expected a left-facing Vela door take')
    # In the entrance shot the handle starts behind the left-facing actor.
    # Stage her on the other side and offset the grip in the opposite basis.
    shift = 160. if duration == 10 else 0.
    if shift:
        for key in root['motion']['x']:
            key[1] += shift * _value(root, 'scale', key[0])
    for side in ('near', 'far'):
        _fit(nodes, side, duration, grip, shift)
    return result
