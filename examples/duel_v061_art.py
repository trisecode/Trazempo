"""Salt-basin profiles: rust pennant and wraps vs. jade crest and armor."""

from trazempo.graph import SceneGraph, Template

if __package__:
    from . import anatomy_contacts as art, anatomy_upper as upper
    from .anatomy_contours import paint_limb
    from .cartoon import contour, oval, rgba
    from .duel import ORANGE, TEAL
    from .duel_v061_motion import CHEST, PADS, SIDES, mirror
else:
    import anatomy_contacts as art
    import anatomy_upper as upper
    from anatomy_contours import paint_limb
    from cartoon import contour, oval, rgba
    from duel import ORANGE, TEAL
    from duel_v061_motion import CHEST, PADS, SIDES, mirror

INK = '282d40'


def _costume(rig, bearer):
    art._figure_art(rig)
    shade, main, sun, rim = TEAL if bearer else ORANGE
    for node, color in (('work-shirt', shade), ('shirt-panel', main), ('collar', sun),
                        ('seat', '273b50' if bearer else '59354b'),
                        ('hair', '26384d' if bearer else '4c2841'),
                        ('hair-tie', shade), ('cheek-plane', 'c68470')):
        rig.set_fill(node, rgba(color))
    coat = dict(parent='torso')
    if bearer:
        contour(rig, 'breastplate', main, (-31, -140), (-3, -153, 16, -144, 32, -139),
                (42, -128, 43, -110, 43, -98), (37, -76, 33, -64, 27, -61),
                (5, -58, -13, -64, -32, -77), (-40, -98, -40, -125, -31, -140),
                edge=(INK, 2.6), order=33, **coat)
        contour(rig, 'plate-edge', None, (34, -130), (44, -118, 39, -96),
                (37, -88, 33, -81, 28, -75), edge=(sun, 3.6), order=34, **coat)
        contour(rig, 'anvil-insignia', rim, (-21, -109), (15, -109), (7, -101),
                (0, -101), (-2, -91), (-14, -91), (-11, -101), (-21, -104), order=34, **coat)
        art._mark(rig, 'chest-contact', 'torso', CHEST)
        contour(rig, 'swept-crest', '243749', (-37, -219), (-55, -258), (-37, -251),
                (-49, -274), (-18, -254), (-18, -278), (5, -260), (19, -272),
                (44, -251, 43, -240, 42, -229), (25, -240), (2, -225),
                (-4, -236), (-18, -215), (-31, -210), edge=(INK, 2.6), order=38, **coat)
        contour(rig, 'jade-thread', None, (-36, -250), (-13, -249), (14, -255, 32, -243),
                edge=(sun, 3.4), order=39, **coat)
        contour(rig, 'chin-stubble', '825764', (17, -185), (28, -183), (41, -188),
                (44, -179, 37, -171, 31, -170), (21, -173, 19, -179, 17, -185), order=38, **coat)
    else:
        rig.group('scarf', parent='torso', pivot=(-26, -153), order=-1)
        contour(rig, 'scarf-tail', main, (-24, -163), (-54, -154, -74, -168, -106, -165),
                (-129, -164, -143, -157, -160, -167), (-155, -153, -132, -144, -115, -146),
                (-127, -135), (-105, -140, -82, -138, -64, -140),
                (-44, -141, -30, -146, -23, -151), edge=(INK, 2.7), parent='scarf')
        contour(rig, 'tail-hem', None, (-150, -161), (-114, -149, -92, -161, -62, -150),
                edge=(sun, 2.1), parent='scarf', order=1)
        contour(rig, 'scarf-knot', main, (-35, -154), (-44, -162, -35, -175, -21, -174),
                (-11, -172, 9, -167, 32, -171), (36, -162), (23, -150, -3, -149, -24, -151),
                edge=(INK, 2.6), order=39, **coat)
        contour(rig, 'courier-stripe', None, (-33, -122), (-34, -101, -16, -67, 16, -46),
                edge=(sun, 5), order=32, **coat)
        contour(rig, 'hair-puff', '4c2841', (-24, -239), (-55, -261, -72, -230, -56, -220),
                (-78, -210, -64, -197, -45, -201), (-40, -190), (-25, -208, -33, -224, -19, -227),
                edge=(INK, 2), order=37, **coat)
        contour(rig, 'brass-temple', sun, (-28, -224), (-23, -234), (-15, -231),
                (-22, -218), edge=(shade, 1.6), order=39, **coat)
    oval(rig, 'eye-glint', 37.6, -211.7, .85, .8, rim, order=40, **coat)
    contour(rig, 'belt', shade, (-42, -26), (-12, -19, 8, -24, 29, -29),
            (30, -19), (2, -12, -17, -11, -40, -16), edge=(INK, 1.6), order=33, **coat)
    oval(rig, 'belt-fastener', 12, -21, 6, 4.8, sun, order=34, **coat)


def _reflect(shape):
    """Reflect authored costume geometry in local X (there is no graph flip)."""
    g = shape['geometry']
    if g['kind'] == 'path':
        for command in g['commands']:
            for field in ('to', 'control', 'control1', 'control2'):
                if field in command:
                    command[field] = mirror(command[field], -1)
    else:
        x, y = g['origin']
        g['origin'] = (-x-g['size'][0], y)
    return shape


def _dress(rig, bearer):
    costume = Template()
    costume.group('hip')
    costume.group('torso', parent='hip', order=30)
    _costume(costume, bearer)
    if bearer:
        upper._tool(costume)
    else:
        costume.group('shoulder', parent='torso', order=40)
    for side in reversed(SIDES):
        near = side == 'near'
        arm_parent = 'shoulder' if near and not bearer else 'torso'
        arm = costume.group(f'{side}_arm', parent=arm_parent)
        leg = costume.group(f'{side}_leg', parent='hip')
        hand = art._socket(costume, f'{side}_hand', arm, 'wrist', order=2)
        boot = art._socket(costume, f'{side}_boot', leg, 'wrist', order=2)
        art._boot_art(costume, side, boot)
        for label, point in art.SOLE.items():
            art._mark(costume, f'{side}_{label}', boot, point)
        if bearer:
            art._hand_art(costume, side, hand)
            art._mark(costume, f'{side}_palm_grip', hand, art.PALM_GRIP)
            art._mark(costume, f'{side}_hammer_grip', 'hammer', art.SHAFT_GRIPS[side])
        else:
            upper._fist(costume, side, hand)
            contour(costume, f'{side}_wrap', 'ffdf9d' if near else 'cc986a', (-8, -12),
                    (0, -11), (5, 11), (-5, 13), edge=('713e47', 1.8), parent=hand, order=3)

    # Copy from a disposable public snapshot, leaving the S7 art and existing
    # templates untouched. Contours are authored separately on real controls.
    source = SceneGraph(960, 720, duration=1, fps=24)
    source.instantiate(costume, 'dress')
    existing = {'hip', 'torso', 'shoulder', *(f'{s}_{k}' for s in SIDES for k in ('arm', 'leg'))}
    for node in source.snapshot()['nodes'][1:]:
        ident = node['id'].removeprefix('dress--')
        if ident in existing:
            continue
        parent = None if node['parent'] == 'dress' else node['parent'].removeprefix('dress--')
        place = dict(parent=parent, order=node['order'])
        if 'shape' in node:
            rig.shape(ident, _reflect(node['shape']) if bearer else node['shape'], **place)
        else:
            pivot = node.get('pivot', (0, 0))
            rig.group(ident, pivot=mirror(pivot, -1) if bearer else pivot, **place)
        if 'socket' in node:
            rig.set_socket(ident, node['socket'])
        for channel, track in node.get('motion', {}).items():
            rig.set_keyframes(ident, channel, [(f, -v if bearer and channel == 'x' else v, c)
                                                for f, v, c in track])


_CLOTH = {
    ('courier', 'arm', 'near'): ('ae5247', 'e98759', '813747'),
    ('courier', 'arm', 'far'): ('743b4a', 'ab5753', '56324a'),
    ('courier', 'leg', 'near'): ('59394d', 'a16067', '462f44'),
    ('courier', 'leg', 'far'): ('40364a', '705167', '322b3c'),
    ('bearer', 'arm', 'near'): ('23777f', '72bdb1', '205766'),
    ('bearer', 'arm', 'far'): ('275163', '4b8990', '1f3d51'),
    ('bearer', 'leg', 'near'): ('314e60', '607c90', '283d53'),
    ('bearer', 'leg', 'far'): ('283a50', '455b73', '1d293e'),
}


def profile(name):
    bearer = name == 'bearer'
    sign = -1 if bearer else 1
    rig = Template()
    rig.group('hip')
    rig.group('torso', parent='hip', order=30)
    if not bearer:
        rig.group('shoulder', parent='torso', order=40)
    for side in reversed(SIDES):
        near = side == 'near'
        arm_bend, leg_bend = ('counterclockwise', 'clockwise') if bearer else ('clockwise', 'counterclockwise')
        arm = rig.arm(f'{side}_arm', parent='shoulder' if near and not bearer else 'torso',
                      shoulder=mirror(art.SHOULDERS[side], sign), lengths=art.ARM_LENGTHS,
                      bend=arm_bend, joint_limits=upper.ARMS, order=40 if near else 12)
        leg = rig.leg(f'{side}_leg', parent='hip', hip_offset=mirror(PADS[side], sign),
                      lengths=art.LEG_LENGTHS, bend=leg_bend, joint_limits=upper.LEGS,
                      order=18 if near else 12)
        for kind, limb, bend in (('arm', arm, arm_bend), ('leg', leg, leg_bend)):
            layers = paint_limb(rig, limb, kind=kind, side=side, bend=bend)
            cloth, glow, shadow = _CLOTH[name, kind, side]
            for layer, color in zip(layers, (cloth, glow, shadow, shadow)):
                rig.set_fill(layer, rgba(color))
    _dress(rig, bearer)
    return rig
