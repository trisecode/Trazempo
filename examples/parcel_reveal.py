"""Original 1080p24 graph-v3 sources for shots 4 and 5 of El paquete equivocado.

Hard cut from the handoff to the reaction. Dialogue cues, in local frames:
4/96 Oro: «A ver esa pieza nueva.» (the duck first shows on 4/240).
5/48 Oro: «¿Un pato? ¡Pedí un engranaje!»; 5/144 Pip: «¡Me equivoqué de paquete!».
Use oro--face-mouth and pip--face-mouth for lip sync; no sound or titles are baked.
"""

from trazempo.camera import Camera2D
from trazempo.face import apply_face
from trazempo.graph import SceneGraph, rect
from trazempo.props import PropDefinition, PropInstance

from .cartoon import oval, rgba
from .objects_hands import _center, _chain, _compact, _fit_arm, _value, _world
from .objects_showcase import (
    FLOOR, FPS, HEIGHT, TABLE_AT, WIDTH, _actor, _contacts_document, _fit_cast,
    _lean_of, _seconds_tracks,
)
from .parcel_duck import BOX_H, BOX_W, HINGE, LID, duck_art, lid_art, parcel_art, workshop

# All timing below is on the source frame clock. The hold at the end of the
# first score is the first pose of the next one; axes are world pixels/degrees.
_BOX = ((0, 1005, 658), (12, 1005, 658), (40, 1012, 570), (75, 1162, 558),
        (105, 1162, 558), (136, 1250, 555), (157, 1250, 600))
_ANGLE = ((0, 0), (197, 0), (225, -81), (232, -76), (243, -77))
_DUCK = ((240, 7, -115, -5), (249, 10, -162, 6), (259, 6, -149, -3), (272, 6, -149, 0))

# score = frame, actor x, hip y, torso lean, head nod
_STANCE = {
    4: {
        'pip': ((0, 917, 600, 7, 3), (26, 924, 593, 5, -3), (75, 937, 590, 8, 2),
                (105, 938, 592, 7, -2), (129, 915, 597, 1, 2), (160, 911, 601, -2, 4),
                (195, 920, 593, 4, 8), (239, 923, 592, 4, 10), (248, 911, 593, -4, -7),
                (276, 917, 597, 0, 5)),
        'oro': ((0, 1440, 555, -1, -1), (42, 1438, 555, -2, -3), (75, 1432, 551, -5, -4),
                (96, 1432, 551, -5, -4), (111, 1436, 551, -3, 2), (151, 1434, 556, -3, -9),
                (176, 1440, 556, -2, -3), (203, 1432, 553, -7, -12), (238, 1428, 554, -8, -11),
                (250, 1448, 550, 4, 3), (278, 1440, 556, -3, -8)),
    },
    5: {
        'pip': ((0, 917, 597, 0, 5), (28, 917, 597, 0, 5), (52, 911, 599, -3, -6),
                (78, 913, 599, 0, -9), (116, 909, 603, -4, 10), (144, 909, 603, -4, 10),
                (155, 915, 593, 1, -10), (172, 919, 591, 4, -4), (202, 909, 597, -3, 5),
                (229, 906, 601, -6, -7)),
        'oro': ((0, 1440, 556, -3, -8), (19, 1433, 558, -6, -13), (48, 1433, 558, -6, -13),
                (63, 1444, 550, 4, 2), (84, 1431, 554, -5, 2), (109, 1443, 551, 1, -6),
                (128, 1438, 555, -2, -4), (171, 1437, 556, -2, 2), (214, 1435, 556, -4, -11)),
    },
}


def _track(scene, node, channels, score):
    """Bake eased beats within the native key budget, sharing x/y key times."""
    if len(score) == 1:
        for channel, value in zip(channels, score[0][1:]):
            scene.set_keyframes(node, channel, [(0, value, 'hold')])
        return
    frames = {}
    for a, b in zip(score, score[1:]):
        for f in range(a[0], b[0]):
            u = (f-a[0])/(b[0]-a[0])
            frames[f/FPS] = tuple(x+(y-x)*u*u*(3-2*u) for x, y in zip(a[1:], b[1:]))
    frames[score[-1][0]/FPS] = score[-1][1:]
    # The inverse foot plant requires identical x/y clocks. Include motion
    # extrema and holds from every channel, even if another axis is static.
    times = {beat[0]/FPS for beat in score}
    for i in range(len(channels)):
        for t, _, _ in _compact([(t, v[i]) for t, v in frames.items()], .065):
            if t in frames:
                times.add(t)
    for i, channel in enumerate(channels):
        scene.set_keyframes(node, channel, [(t, frames[t][i], 'linear') for t in sorted(times)])


def _table(scene):
    table = PropDefinition('table', width=360, height=380, depth=20).instantiate(
        scene, 'work-table', at=TABLE_AT, order=-1)
    scene.set_fill(table.node_id('top'), rgba('886248'))
    for i in range(2):
        scene.set_fill(table.node_id(f'leg-{i}'), rgba('59463d'))
        x = (-160, 140)[i]
        scene.shape(table.node_id(f'brass-foot-{i}'), rect((x, -19), (20, 18), fill=rgba('997b57')),
                    parent=table.root_id, order=2)
    scene.shape(table.node_id('tabletop-edge'), rect((-180, -380), (360, 4), fill=rgba('c59869')),
                parent=table.root_id, order=2)
    scene.shape(table.node_id('dark-apron'), rect((-156, -360), (312, 34), fill=rgba('603f34')),
                parent=table.root_id, order=1)
    for x in (-140, 140):
        oval(scene, f'table-apron-rivet-{x}', x, -342, 4, 4, 'ad8b63', parent=table.root_id, order=3)


def _look_left(scene, actor):
    """Reflect Oro's portrait in authoring space, leaving hands and rig intact."""
    head = actor.node_id('head')
    for node in scene._nodes.values():
        if node['id'] == head or not node['id'].startswith('oro--'):
            continue
        if not any(parent['id'] == head for parent in _chain(scene._nodes, node['parent'])):
            continue
        if 'pivot' in node:
            x, y = node['pivot']
            node['pivot'] = (-x, y)
        for axis in ('x', 'rotation'):
            keys = node.get('motion', {}).get(axis)
            if keys:
                scene.set_keyframes(node['id'], axis, [(t, -v, curve) for t, v, curve in keys])
        if 'shape' in node:
            geometry = node['shape']['geometry']
            if geometry['kind'] == 'path':
                for command in geometry['commands']:
                    for key in command.keys() - {'op'}:
                        x, y = command[key]
                        command[key] = (-x, y)
            else:
                x, y = geometry['origin']
                geometry['origin'] = (-x-geometry['size'][0], y)


def _face(scene, index, actor):
    who = actor.root_id
    blinks, brow, gaze, surprise = {
        (4, 'pip'): ((26, 109, 163, 219), ((0, -.2), (74, .4), (188, -.15), (248, .85), (276, .4)),
                     ((0, (.5, .7)), (75, (.7, .1)), (182, (.75, .8)), (275, (.6, .55))),
                     ((0, 0), (242, 0), (249, .66), (276, .12))),
        (4, 'oro'): ((32, 90, 177, 233), ((0, .1), (96, .5), (206, -.25), (248, .94), (278, .55)),
                     ((0, (.65, .55)), (107, (.8, .2)), (193, (.7, .85)), (278, (.65, .75))),
                     ((0, 0), (240, 0), (249, .8), (278, .26))),
        (5, 'pip'): ((19, 71, 128, 215), ((0, .4), (77, -.1), (144, -.6), (161, .8), (220, -.35)),
                     ((0, (.6, .55)), (50, (.8, -.25)), (133, (.3, .9)), (144, (.3, .9)),
                      (152, (.8, -.4)), (220, (.5, .1))), ((0, .12), (30, 0))),
        (5, 'oro'): ((27, 124, 190, 230), ((0, .55), (39, -.65), (48, -.65), (67, .95),
                                           (100, -.75), (153, .2), (220, -.2)),
                     ((0, (.65, .75)), (35, (.75, .9)), (67, (.85, -.1)), (150, (.8, .2)),
                      (217, (.65, .8))), ((0, .26), (37, .05), (47, 0))),
    }[index, who]
    eyes = [(0, 1)] + [(f+d, v) for f in blinks for d, v in ((0, 1), (2, 0), (4, 1))]
    apply_face(actor, eye=[(f/FPS, v) for f, v in eyes], brow=[(f/FPS, v) for f, v in brow],
               gaze=[(f/FPS, v) for f, v in gaze], mouth=[(f/FPS, v) for f, v in surprise])
    if who == 'oro':
        _look_left(scene, actor)


def _handles(nodes, names):
    return [(tuple(_chain(nodes, name)), _center(nodes[name])) for name in names]


def _wrist(scene, nodes, actor, side, score, grips):
    """Animate a hand path through world-pose and moving-grip beats.

    Repeated grip names mean a continuous attachment, not just two matching
    endpoints. Invert the moving shoulder frame before keying the wrist IK.
    """
    arm = actor.node_id(f'arm.{side}.target')
    chain = tuple(_chain(nodes, nodes[arm]['parent']))
    samples = []
    for k in range(4*round(FPS*scene.duration)+1):
        frame = k/4
        p = frame / (FPS*scene.duration)

        def world(beat):
            if isinstance(beat, str):
                grip_chain, center = grips[beat]
                return _world(grip_chain, p, center)[0]
            return beat

        a, b = next(((a, b) for a, b in zip(score, score[1:]) if frame <= b[0]), (score[-1], score[-1]))
        start, end = world(a[1]), world(b[1])
        u = (frame-a[0])/(b[0]-a[0]) if b[0] > a[0] else 0
        s = u*u*(3-2*u)
        x, y = (m+s*(n-m) for m, n in zip(start, end))
        (ox, oy), scale = _world(chain, p, (0, 0))
        (ex, ey), _ = _world(chain, p, (1, 0))
        c, sn = (ex-ox)/scale, (ey-oy)/scale
        dx, dy = (x-ox)/scale, (y-oy)/scale
        samples.append((frame/FPS, (c*dx+sn*dy, -sn*dx+c*dy)))
    for i, axis in enumerate('xy'):
        scene.set_keyframes(arm, axis, _compact([(t, v[i]) for t, v in samples], .08))


def _movement(scene, index, actors, box, lid):
    names = (box.node_id('handle-left'), box.node_id('handle-right'), f'{lid}-handle')
    nodes = {node['id']: node for node in scene.snapshot()['nodes']}
    grips = dict(zip(('left', 'right', 'lid'), _handles(nodes, names)))
    score = {
        4: {
            'pip': ((0, 'left'), (108, 'left'), (126, (1067, 543)), (154, (1010, 629)),
                    (216, (1005, 612)), (246, (1021, 572)), (275, (1005, 612))),
            'oro': ((0, (1400, 658)), (34, (1400, 658)), (57, (1325, 588)), (82, 'right'),
                    (162, 'right'), (173, (1353, 531)), (187, (1337, 471)), (197, 'lid'),
                    (227, 'lid'), (231, (1267, 349)), (239, (1375, 440)), (247, (1382, 437)), (278, (1350, 574))),
        },
        5: {
            'pip': ((0, (1005, 612)), (104, (994, 625)), (144, (1000, 596)), (157, (1037, 469)),
                    (173, (1048, 541)), (181, (988, 514)), (200, (998, 563)), (226, (966, 614))),
            'oro': ((0, (1350, 574)), (24, (1350, 541)), (48, (1350, 541)), (63, (1268, 476)),
                    (77, (1364, 484)), (95, (1306, 465)), (107, (1258, 530)), (128, (1358, 580)),
                    (206, (1382, 627))),
        },
    }[index]
    for who, actor in actors.items():
        _wrist(scene, nodes, actor, 'near', score[who], grips)
    if index == 5:
        # Begin the rear-hand shrug from its actual neutral wrist at the cut.
        arm = nodes[actors['pip'].node_id('arm.far.target')]
        neutral, _ = _world(tuple(_chain(nodes, arm['parent'])), 0,
                            tuple(_value(arm, axis, 0) for axis in 'xy'))
        _wrist(scene, nodes, actors['pip'], 'far', ((0, neutral), (130, neutral), (145, (858, 624)),
                                                   (161, (812, 534)), (184, (827, 580)), (219, neutral)), grips)
    _fit_cast(scene, actors)
    if index == 4:
        # The original fitting pass knows the standard box grips. Give the
        # same glove solver the extra moving lid grip during opening only.
        nodes = {node['id']: node for node in scene.snapshot()['nodes']}
        handles = _handles(nodes, names)
        clock = []
        for f in range(FPS*scene.duration+1):
            t, progress = f/FPS, f/(FPS*scene.duration)
            active = handles if f < 170 or 184 <= f <= 265 else []
            clock.append((t, [_world(chain, progress, point)[0] for chain, point in active]))
        _fit_arm(scene, nodes, actors['oro'], 'near', clock)


def build(index: int) -> tuple[dict, list[dict]]:
    """Return (v3 graph document, v1 generated contacts list) for shot 4 or 5."""
    if type(index) is not int or index not in (4, 5):
        raise ValueError('shot index must be 4 or 5')
    scene = SceneGraph(WIDTH, HEIGHT, duration=12 if index == 4 else 10, fps=FPS)
    workshop(scene, FLOOR)
    _table(scene)
    actors = {'pip': _actor(scene, 'short', 917, 2.0), 'oro': _actor(scene, 'broad', 1440, 1.8)}
    for who, actor in actors.items():
        beats = _STANCE[index][who]
        _track(scene, actor.root_id, 'xy', [b[:3] for b in beats])
        _track(scene, actor.node_id('torso'), ('rotation',), [(b[0], b[3]) for b in beats])
        _track(scene, actor.node_id('head'), ('rotation',), [(b[0], b[4]) for b in beats])
        _face(scene, index, actor)
        for i, (x, span) in enumerate(((beats[0][1]+5, 142), (beats[0][1]+31, 113))):
            oval(scene, f'{who}-floor-shadow-{i}', x, FLOOR+4, span, 11-i*4, ('14293655', '14293645')[i], order=-3)

    box = PropDefinition('box', width=BOX_W, height=BOX_H).instantiate(scene, 'parcel', at=_BOX[0][1:], order=0)
    parcel_art(scene, box)
    box_keys = _BOX if index == 4 else ((0, *_BOX[-1][1:]),)
    _track(scene, box.root_id, 'xy', box_keys)
    lid = lid_art(scene)
    # Share the exact transport track so the hinge cannot drift from the rim.
    for axis, offset in zip('xy', HINGE):
        scene.set_keyframes(lid, axis, [(t, value+offset, curve)
                                       for t, value, curve in scene._nodes[box.root_id]['motion'][axis]])
    _track(scene, lid, ('rotation',), _ANGLE if index == 4 else ((0, _ANGLE[-1][1]),))
    duck = duck_art(scene, box.root_id)
    _track(scene, duck, ('x', 'y', 'rotation'), _DUCK if index == 4 else ((0, *_DUCK[-1][1:]),))
    scene.set_keyframes(duck, 'opacity', [(0, 0, 'hold'), (10, 1, 'hold')] if index == 4 else [(0, 1, 'hold')])
    _movement(scene, index, actors, box, lid)

    contacts = []
    if index == 4:
        tracks = _seconds_tracks(scene)
        windows = [(label, who, 'near', prop, grip, start/FPS, stop/FPS,
                    _lean_of(tracks, actors[who], 'torso'), 0) for label, who, prop, grip, start, stop in (
                        ('pip-handoff', 'pip', box, 'left', 0, 108),
                        ('oro-handoff', 'oro', box, 'right', 82, 162),
                        ('oro-opens-lid', 'oro', PropInstance(LID, lid, (0, 0)), 'handle', 197, 227),
                    )]
        contacts = _contacts_document(scene, tracks, actors, windows)['contacts']
    focus, zoom = (
        ([(0, (1155, 546), 'hold'), (9.5, (1155, 546), 'ease_in_out'), (10.5, (1168, 490), 'hold')],
         [(0, 1.0, 'hold'), (9.5, 1.0, 'ease_in_out'), (10.5, 1.12, 'hold')]) if index == 4 else
        ([(0, (1173, 380), 'hold')], [(0, 1.54, 'hold')])
    )
    camera = Camera2D(screen_anchor=[(0, (WIDTH/2, HEIGHT/2), 'hold')], focus=focus, zoom=zoom)
    return camera.apply(scene).snapshot(), contacts
