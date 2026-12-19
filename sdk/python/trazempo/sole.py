"""Opt-in, contact-gated ball articulation for native footwear paths."""

from bisect import bisect_right
from math import cos, isfinite, radians

from .graph import Template

__all__ = ['fit_sole']

_POINT_KEYS = {'move_to': ('to',), 'line_to': ('to',), 'quad_to': ('control', 'to'),
               'cubic_to': ('control1', 'control2', 'to'), 'close': ()}
_ANGLES = (84., 96.)
_LINK = 32.
_ROLL_CAP = 18.
# The short native angle ramp differs from a linear blend by <6% in slope.
# Leave margin below tan(boot pitch). Every underface point then stays above
# the authored toe height: its local y drop is at most slope * (toe_x - x).
_GAIN = .84


def _mix(a, b, u):
    return a + (b-a)*u


def _split(points, t):
    """De Casteljau split of a line, quadratic, or cubic."""
    left, right = [points[0]], [points[-1]]
    while len(points) > 1:
        points = [tuple(_mix(a, b, t) for a, b in zip(p, q)) for p, q in zip(points, points[1:])]
        left.append(points[0])
        right.append(points[-1])
    return left, right[::-1]


def _panel_paths(commands, heel_x, ball_x, toe_x):
    """Divide at the hinge, then apply one affine shear on each side."""
    base = []
    start = current = None
    for cmd in commands:
        op = cmd['op']
        keys = _POINT_KEYS[op]
        if op == 'move_to':
            start = current = cmd['to']
            base.append(cmd)
            continue
        end = start if op == 'close' else cmd['to']
        points = [current, *(cmd[k] for k in keys[:-1]), end]
        xs = [p[0] for p in points]
        if min(xs) < ball_x < max(xs):
            increasing = xs[0] < xs[-1]
            if not min(xs[0], xs[-1]) < ball_x < max(xs[0], xs[-1]) or any(
                    (b < a if increasing else b > a) for a, b in zip(xs, xs[1:])):
                raise ValueError('path crossing the ball must be monotone in x')
            a, b = 0., 1.
            for _ in range(48):
                t = (a+b)/2
                if (_split(points, t)[0][-1][0] < ball_x) == increasing:
                    a = t
                else:
                    b = t
            left, right = _split(points, (a+b)/2)
            left[-1] = right[0] = (ball_x, left[-1][1])
            if op == 'close':
                base.append({'op': 'line_to', 'to': left[-1]})
                base.append(cmd)
            else:
                base.extend({'op': op, **dict(zip(keys, piece[1:]))} for piece in (left, right))
        else:
            base.append(cmd)
        current = end

    slope = _GAIN * radians(_ROLL_CAP)

    def warp(x, y):
        rise = (toe_x-ball_x)*(x-heel_x)/(ball_x-heel_x) if x < ball_x else toe_x-x
        return x, y + slope*rise

    bent = [{'op': cmd['op'], **{k: warp(*cmd[k]) for k in _POINT_KEYS[cmd['op']]}} for cmd in base]
    anchors = ['wrist' for cmd in base for _ in _POINT_KEYS[cmd['op']]]
    return base, bent, anchors


def _intervals(spans, duration):
    merged = []
    for a, b in sorted(spans):
        if not (0 <= a < b <= duration):
            raise ValueError('plant intervals must be ordered and inside the scene')
        if merged and a <= merged[-1][1]:
            merged[-1] = merged[-1][0], max(merged[-1][1], b)
        else:
            merged.append((a, b))
    return merged


def _driver_keys(pitch, heels, toes, release, duration):
    if not pitch or any(curve != 'linear' for _, _, curve in pitch):
        raise ValueError('sole articulation requires a linear boot pitch track')
    times = [t for t, _, _ in pitch]
    values = [value for _, value, _ in pitch]
    endpoints = {0., duration, *times, *(t for span in heels + toes for t in span)}
    for i, (lo, hi) in enumerate(zip(values, values[1:])):
        if (lo < 0 < hi) or (hi < 0 < lo):
            endpoints.add(_mix(times[i], times[i+1], -lo/(hi-lo)))
    for _, b in toes:
        if not any(a <= b <= end for a, end in heels):
            endpoints.update(min(duration, b + release * f) for f in (.5, 1.))

    def at(t):
        i = bisect_right(times, t)
        if i == 0 or i == len(times):
            return values[0 if i == 0 else -1]
        return _mix(values[i-1], values[i], (t-times[i-1])/(times[i]-times[i-1]))

    radii = [2*_LINK*cos(radians(angle)/2) for angle in _ANGLES]
    radii[0] += 1e-11  # make neutral exactly neutral even after the native inverse solve
    keys = []
    for t in sorted(endpoints):
        support = not any(a <= t <= b for a, b in heels)
        # A release starts only at the end of a merged toe-only plant. The
        # source pitch is an upper bound both on the plant and during release.
        fade = max((1. if a <= t <= b else max(0., 1-(t-b)/release)
                    for a, b in toes if a <= t and
                    (t <= b or not any(h <= b <= j for h, j in heels))), default=0.)
        u = ((min(max(at(t), 0.), _ROLL_CAP) / _ROLL_CAP) * fade) if support else 0.
        keys.append((t, _mix(*radii, u), 'linear'))
    if len(keys) > 256:
        raise ValueError('sole articulation exceeds 256 driver keys')
    return keys


def fit_sole(graph, *, boot, layers, heel, ball_x, toe, heel_plants, toe_plants, release=.12):
    """Fit a SceneGraph boot's painted paths to its contact-gated ball hinge.

    Coordinates are in unpitched boot pixels. Heel and toe are the fixed
    vertices of the underface, sharing one sole-local y; ball_x lies between
    them. Pass all direct painted boot layers (sole, welt and vamp together).
    Crossing segments must have monotone x controls. The two affine panels
    meet at the ball with identical positions on every layer; rather than
    slipping a rigid toe cap, the wedge flattens the distal edge toward the
    floor around the same toe vertex. This leaves the rig and its contacts alone.

    Plant intervals and release are in seconds. Bend follows the positive
    part of the original linear boot-pitch track during a toe-only plant,
    then fades during lift. Refit if authoring new contacts/boot pitch keys.
    An artwork-only pair of equal links drives the existing native bend
    morph; the counter-translation cancels the driver wrist's motion.
    """
    if not (heel[1] == toe[1] and all(map(isfinite, (*heel, ball_x, *toe, release)))
            and heel[0] < ball_x < toe[0] and release > 0):
        raise ValueError('sole hinge requires a ball between level heel and toe vertices and a positive release')
    nodes = graph._nodes
    layers = set(layers)
    direct_paint = {name for name, node in nodes.items() if node['parent'] == boot and 'shape' in node}
    if not layers or layers != direct_paint:
        raise ValueError('sole layers must be all direct painted boot paths')
    heels = _intervals(heel_plants, graph.duration)
    toes = _intervals(toe_plants, graph.duration)
    keys = _driver_keys(nodes[boot].get('motion', {}).get('rotation'), heels, toes, release, graph.duration)

    rig = Template()
    frame = rig.group(f'{boot}-sole-flex', parent=boot, order=min(nodes[name]['order'] for name in layers))
    driver = rig.arm(f'{boot}-sole-driver', parent=frame, shoulder=(0, 0), lengths=(_LINK, _LINK), bend='clockwise')
    rig.set_keyframes(frame, 'x', [(t, -radius, curve) for t, radius, curve in keys])
    rig.set_keyframes(driver, 'x', keys)

    draft = Template()
    for name in sorted(layers):
        original = nodes[name]
        if original.keys() != {'id', 'parent', 'order', 'shape'} or original['shape']['geometry']['kind'] != 'path':
            raise ValueError(f'cannot articulate footwear art {name!r}')
        flat, alt, anchors = _panel_paths(original['shape']['geometry']['commands'], heel[0], ball_x, toe[0])
        drawable = {**original['shape'], 'geometry': {'kind': 'path', 'commands': flat}}
        draft.shape(name, drawable, parent=driver, order=original['order'])
        draft.set_deform(name, anchors, bend_angles=_ANGLES, bend_commands=alt)

    graph._insert(rig._nodes)
    for name, node in draft._nodes.items():
        nodes[name] = node
