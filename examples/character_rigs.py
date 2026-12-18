"""Printmaker's courier: one +X profile drawing cut for three different bodies."""

import argparse

from trazempo.graph import GraphError, SceneGraph, line, path, rect, stroke
from trazempo.rig import ProfileProportions, profile_character

if __package__:
    from .anatomy_contacts import _boot_art
    from .anatomy_contours import _art, _commands
    from .cartoon import contour, oval, rgba
else:
    from anatomy_contacts import _boot_art
    from anatomy_contours import _art, _commands
    from cartoon import contour, oval, rgba

WIDTH, HEIGHT, FLOOR = 1120, 700, 625
INK = '293943'
EDGE = (INK, 2)
CAST = (
    ('short', 192, ProfileProportions(111, 78, (76, 71), (96, 92))),
    ('tall', 542, ProfileProportions(176, 73, (115, 107), (155, 146))),
    ('broad', 892, ProfileProportions(144, 119, (100, 99), (119, 115))),
)


def _limb(art, node, p, kind, near):
    """Recut the v0.6.1 cubic coat/trouser topology in actual solve units."""
    arm = kind == 'arm'
    lengths = p.arm_lengths if arm else p.leg_lengths
    cut = (23, 15, 10) if arm else (27, 19, 12)
    widths = tuple(min(w*p.torso_width/84, cap*min(lengths))
                   for w, cap in zip(cut, (.29, .22, .15)))
    sign, setback, turn = (1, 3.38, 150) if arm else (-1, 3.85, 155)
    base = _art(lengths, widths, sign, setback, False)
    folded = _art(lengths, widths, sign, setback, True)
    cloth, light, shadow = {
        ('arm', True): ('356878', '548999', '285263'),
        ('arm', False): ('294b5d', '3d6579', '243e4d'),
        ('leg', True): ('555562', '777884', '454650'),
        ('leg', False): ('414453', '55596a', '373946'),
    }[kind, near]
    for i, (label, color, raw, deep) in enumerate(zip(
            ('cloth', 'light', 'inner-lower', 'inner-upper'), (cloth, light, shadow, shadow), base, folded)):
        commands, anchors = _commands(raw)
        alternate, _ = _commands(deep)
        outline = None if i else stroke(rgba(INK), 2)
        shape = art.shape(f'{node}-{label}', path(commands, fill=rgba(color), stroke=outline),
                          parent=node, order=int(i > 0))
        art.set_deform(shape, anchors, bend_angles=(38, turn), bend_commands=alternate)


def _glove(art, node, near):
    leather, light = ('a66e48', 'd49d66') if near else ('82573d', 'b48156')
    contour(art, f'{node}-glove', leather, (-7, -10), (3, -12),
            (12, -14, 18, -19, 24, -15), (29, -11, 22, -7, 21, -7),
            (29, -8, 36, -6, 36, 0), (37, 10, 29, 15, 18, 13),
            (8, 13, 1, 10, -7, 11), edge=EDGE, parent=node)
    contour(art, f'{node}-knuckles', light, (13, -3), (21, -6, 33, -4, 33, 2),
            (32, 6, 18, 7, 13, 5), parent=node, order=1)
    contour(art, f'{node}-cuff', '264b5f', (-8, -11), (-2, -12),
            (0, 12), (-8, 11), edge=EDGE, parent=node, order=2)


def _coat(art, roles, p):
    def cut(name, color, start, *segments, order=0, edge=None, parent='torso'):
        def scale(points):
            return tuple(v*(p.torso_length if i % 2 else p.torso_width) for i, v in enumerate(points))
        return contour(art, name, color, scale(start), *map(scale, segments),
                       edge=edge, order=order, parent=roles[parent])

    cut('seat', '555562', (-.46, -.13), (.27, -.15), (.48, -.05, .39, .12, .23, .15),
        (.03, .18, -.37, .16, -.49, .06), (-.54, -.02, -.50, -.07, -.46, -.13),
        parent='hip', order=23, edge=EDGE)
    cut('coat', '376a7a', (-.22, -1.03), (-.56, -.99, -.60, -.83, -.55, -.69),
        (-.56, -.48, -.39, -.26, -.47, -.10), (-.30, -.01, .14, -.04, .34, -.10),
        (.33, -.27, .29, -.42, .42, -.59), (.55, -.74, .52, -.94, .23, -1.02),
        (.09, -.97, -.10, -.97, -.22, -1.03), edge=EDGE)
    cut('back-light', '538697', (-.24, -.99), (-.39, -.84, -.37, -.58, -.34, -.48),
        (-.32, -.32, -.29, -.17, -.16, -.09), (-.41, -.12, -.43, -.33, -.48, -.49),
        (-.58, -.76, -.50, -.94, -.24, -.99), order=1)
    cut('coat-hem', None, (-.43, -.13), (-.21, -.06, .14, -.09, .31, -.14),
        edge=('264a5d', 2), order=2)
    cut('map-pocket', '305669', (.00, -.39), (.26, -.44), (.25, -.30), (.08, -.25),
        (-.03, -.30), edge=('294b5e', 1.7), order=2)
    cut('pocket-stitch', None, (.01, -.36), (.23, -.40), edge=('c9b493', 1.4), order=3)
    cut('scarf-tail', 'd3a154', (-.18, -.99), (-.07, -.92, -.21, -.83, -.09, -.72),
        (-.25, -.66), (-.35, -.76, -.26, -.89, -.32, -.98), edge=EDGE, order=3)


def _portrait(art, roles):
    def head(name, color, start, *segments, order=0, edge=None):
        return contour(art, name, color, start, *segments, order=order, edge=edge, parent=roles['head'])

    head('neck', 'a96d52', (-16, -35), (17, -31), (12, -17, 13, -11, 23, -4),
         (8, 8, -10, 8, -24, -2), (-15, -13, -18, -22, -16, -35), edge=EDGE)
    head('scarf', 'c18842', (-25, -7), (-13, -5, 1, 0, 20, -8), (24, 0),
         (10, 12, -19, 10, -28, 1), edge=EDGE, order=1)
    head('profile', 'dba07b', (-24, -44), (-36, -63, -19, -82, 5, -79),
         (25, -77, 34, -65, 32, -53), (33, -47, 41, -43, 43, -39),
         (43, -35, 36, -34, 34, -35), (37, -29, 35, -24, 29, -20),
         (13, -13, 7, -23, -3, -25), (-16, -26, -22, -33, -24, -44), edge=EDGE, order=2)
    head('cheek', 'bf7e61', (1, -39), (9, -31, 23, -33, 33, -36),
         (31, -26, 31, -23, 26, -22), (15, -21, 7, -26, 1, -39), order=3)
    head('hair', '44353d', (-22, -32), (-42, -38, -39, -63, -23, -68), (19, -65),
         (15, -52, 1, -54, -7, -47), (-14, -39, -7, -29, -22, -32), edge=EDGE, order=4)
    oval(art, 'ear', -6, -41, 7, 9, 'c48465', order=5, parent=roles['head'])
    head('ear-fold', None, (-8, -41), (-9, -48, -1, -47, -2, -40), edge=('895749', 1.5), order=6)
    oval(art, 'earring', -7, -35, 2.5, 3, 'e9c177', order=7, parent=roles['head'])
    head('cap', '86514d', (-33, -61), (-41, -81, -30, -90, -11, -91),
         (5, -92, 24, -87, 31, -78), (38, -76, 48, -75, 47, -70),
         (43, -66, 30, -65, 17, -67), (3, -66, -15, -65, -33, -61), edge=EDGE, order=7)
    head('cap-light', None, (-30, -77), (-17, -86, 5, -86, 21, -79), edge=('ba7770', 2.5), order=8)
    face = roles['face']
    eye = art.group('eye', parent=face)
    oval(art, 'sclera', 26, -18, 5.7, 2.8, 'fff1d9', parent=eye)
    gaze = oval(art, 'pupil', 28, -18, 2.2, 2.6, INK, parent=eye, order=1)
    brow = contour(art, 'brow', None, (19, -23), (25, -27, 30, -26, 33, -24),
                   edge=('56363a', 2.2), parent=face)
    mouth = contour(art, 'mouth', None, (26, 3), (30, 5, 33, 3, 35, 3),
                    edge=('864d49', 1.6), parent=face)
    return {'face.eye': eye, 'face.gaze': gaze, 'face.brow': brow, 'face.mouth': mouth}


def paint(art, roles, p):
    for side in ('far', 'near'):
        for kind in ('arm', 'leg'):
            _limb(art, roles[f'{kind}.{side}.target'], p, kind, side == 'near')
        _glove(art, roles[f'arm.{side}.hand'], side == 'near')
        _boot_art(art, side, roles[f'leg.{side}.boot'])
    _coat(art, roles, p)
    return _portrait(art, roles)


def _hold(scene, node, **channels):
    for channel, value in channels.items():
        scene.set_keyframes(node, channel, [(0, value, 'hold')])


def build(pose='neutral'):
    scene = SceneGraph(WIDTH, HEIGHT, duration=1/24, fps=24)
    scene.shape('paper', rect((0, 0), (WIDTH, HEIGHT), fill=rgba('f6ebd9')), order=-3)
    scene.shape('ground', rect((0, FLOOR), (WIDTH, HEIGHT-FLOOR), fill=rgba('e8d8bd')), order=-2)
    scene.shape('horizon', line((0, FLOOR), (WIDTH, FLOOR), stroke=stroke(rgba('baa98c'), 1)), order=-1)
    for name, x, p in CAST:
        actor = profile_character(p, paint=paint).instantiate(scene, name)
        _hold(scene, actor.root_id, x=x, y=FLOOR-p.neutral_floor_y)
        if pose == 'guard':
            _hold(scene, actor.node_id('hip'), x=-.075*sum(p.leg_lengths), y=.12*sum(p.leg_lengths))
            _hold(scene, actor.node_id('torso'), rotation=10)
            for side, tx, ty, pitch in (('far', .51, .13, -31), ('near', .60, .28, -24)):
                reach = sum(p.arm_lengths)
                _hold(scene, actor.node_id(f'arm.{side}.target'), x=tx*reach, y=ty*reach)
                _hold(scene, actor.node_id(f'arm.{side}.hand'), rotation=pitch)
    return scene


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', help='new project directory for graph.json')
    parser.add_argument('--validator', required=True, help='prebuilt validate_graph executable')
    parser.add_argument('--pose', choices=('neutral', 'guard'), default='neutral', help='demo pose')
    args = parser.parse_args()
    try:
        build(args.pose).save(args.output, validator=args.validator)
    except (GraphError, OSError) as error:
        parser.exit(1, f'error: {error}\n')
    print('Saved graph.json.')


if __name__ == '__main__':
    main()
