"""Build the original salt duel with the approved v0.6.1 anatomy profiles.

Usage: PYTHONPATH=sdk/python:examples python3 -B examples/duel_v061.py OUTPUT --validator PATH
The new output project contains one editable 192-exposure, 1080p24 graph.
"""

import argparse
from math import sin
from pathlib import Path

from trazempo.graph import GraphError, SceneGraph

if __package__:
    from . import anatomy_upper as upper, duel_v061_motion as move
    from .cartoon import oval
    from .duel import backdrop
    from .duel_v061_art import profile
else:
    import anatomy_upper as upper
    import duel_v061_motion as move
    from cartoon import oval
    from duel import backdrop
    from duel_v061_art import profile

# Quarter exposures are the authoring samples, not the final graph key count.
# A worst-error reduction with guard bands preserves contacts and keeps every
# independent channel within the native 256-key/1 MiB project limits.
GRID = tuple(i/4 for i in range(4*(move.FRAMES-1)+1))
CONTACT_KEYS = (move.SLAM, move.PUNCH, move.SWEEP)


def _track(graph, node, channel, values, tolerance=.12):
    values = [round(v, 4) for v in values]
    allowed = (tolerance,) * len(values) if isinstance(tolerance, (float, int)) else tolerance
    cuts = (0, *(4*f for f in CONTACT_KEYS), len(values)-1)
    indices = set(cuts)
    spans = list(zip(cuts, cuts[1:]))
    while spans:
        first, last = spans.pop()
        if last == first + 1:
            continue
        delta = (values[last] - values[first])/(last-first)
        error, split = max((abs(values[i]-(values[first]+delta*(i-first)))/allowed[i], i)
                           for i in range(first+1, last))
        if error > 1.:
            indices.add(split)
            spans.extend(((first, split), (split, last)))
    if len(indices) > 256:
        raise ValueError(f'{node}.{channel} needs {len(indices)} keys; maximum is 256')
    graph.set_keyframes(node, channel, [(GRID[i]/move.FPS, values[i], 'linear') for i in sorted(indices)])


def _xy(graph, node, points, *, tolerance=.12):
    for axis, values in zip('xy', zip(*points)):
        _track(graph, node, axis, values, tolerance)


def _actor(graph, name, guide, *, sign):
    body = [guide(f) for f in GRID]
    # The reflection is in the profile geometry and controller bend, not a
    # negative-scale transform (which the native graph does not support).
    ids = graph.instantiate(profile(name), name, order=2 if sign > 0 else 1)
    for channel, value in (('scale', move.SCALE), ('x', 0 if sign > 0 else move.WIDTH)):
        graph.set_keyframes(name, channel, [(0, value, 'hold')])
    _xy(graph, ids['hip'], ((sign*x, y) for x, y, *_ in body))
    _track(graph, ids['torso'], 'rotation', (sign*row[2] for row in body), .065)

    for side in move.SIDES:
        steps = move.FEET[name][side]
        positions, pitches = zip(*(move.boot(f, steps) for f in GRID))
        close = [any(s.strike-1 <= f <= s.off+1 for s in steps) for f in GRID]
        _xy(graph, ids[f'{side}_leg'], ((sign*x, y-.34) for x, y in positions),
            tolerance=tuple(.157 if ground else .36 for ground in close))
        _track(graph, ids[f'{side}_boot'], 'rotation', (sign*p for p in pitches),
               tuple(.15 if ground else .25 for ground in close))

    if name == 'courier':
        _xy(graph, ids['shoulder'], (row[3:] for row in body), tolerance=.06)
        flick = upper._guide(((0, -6), (5, 8), (17, 4), (26, -8), (37, -4),
                              (49, -24), (60, 8), (73, -4), (84, 5), (90, -12),
                              (102, -9), (115, 2), (129, -4), (140, -26),
                              (151, 12), (162, -9), (175, -15), (183, 1), (191, -5)))
        _track(graph, ids['scarf'], 'rotation', (flick(f)[0]+2.6*sin(f*.245) for f in GRID), .10)
        for side in move.SIDES:
            pose = move.punch_arm(side)
            points, pitches = zip(*(pose(f) for f in GRID))
            _xy(graph, ids[f'{side}_arm'], points, tolerance=.32)
            _track(graph, ids[f'{side}_hand'], 'rotation', pitches, .19)
    else:
        tool = [move.shaft(frame, row) for frame, row in zip(GRID, body)]
        _xy(graph, ids['hammer'], ((-x, y) for x, y, _ in tool), tolerance=.123)
        _track(graph, ids['hammer'], 'rotation', (-p for _, _, p in tool), .080)
        for side in move.SIDES:
            points, pitches = zip(*(move.hammer_grip(side, t, row) for t, row in zip(tool, body)))
            _xy(graph, ids[f'{side}_arm'], (move.mirror(p, -1) for p in points), tolerance=.136)
            _track(graph, ids[f'{side}_hand'], 'rotation', (-p for p in pitches), .107)

    # Low, separate wash under the near and far depth planes. It never occludes
    # a sole or anticipates a landing as a dust effect would.
    for i, (radius, color) in enumerate(((150, '3f3d6240'), (103, '51436054'))):
        shadow = oval(graph, f'{name}-ground-wash-{i}', 0, move.SCALE*move.FLOOR+2+i*2,
                      radius, 10-i*3, color, order=-4+i)
        _track(graph, shadow, 'x', (move.to_stage((x, 0), sign)[0] for x, *_ in body), .22)


def build() -> SceneGraph:
    """Return a fresh, editable 1920 × 1080 graph with 192 frames at 24 fps."""
    graph = SceneGraph(move.WIDTH, move.HEIGHT, duration=move.FRAMES/move.FPS, fps=move.FPS)
    backdrop(graph, graph.group('basin-camera', order=-10))
    _actor(graph, 'courier', upper._guide(move.COURIER), sign=1)
    _actor(graph, 'bearer', upper._guide(move.BEARER), sign=-1)
    return graph


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('output', type=Path, help='new project directory for graph.json')
    parser.add_argument('--validator', type=Path, required=True, help='prebuilt validate_graph executable')
    args = parser.parse_args()
    try:
        build().save(args.output, validator=args.validator)
    except (GraphError, OSError, TypeError, ValueError) as error:
        parser.exit(1, f'error: {error}\n')
    print('Saved graph.json.')


if __name__ == '__main__':
    main()
