"""Vector artwork for the Solstice Works: three outfits, one tiled sun court."""

from trazempo.face import FaceStyle, paint_profile_features
from trazempo.graph import path, rect, stroke

if __package__:
    from .anatomy_contours import _art, _commands
    from .cartoon import contour, leaf, oval, rgba
else:
    from anatomy_contours import _art, _commands
    from cartoon import contour, leaf, oval, rgba

INK = '292838'
EDGE = (INK, 2.7)
_REAR_CHAIN = (('torso', 'rear_torso'), ('arm.far.shoulder', 'rear_shoulder'),
               ('arm.far.target', 'rear_arm'), ('arm.far.hand', 'rear_hand'))

# Widths are the start, joint and end half-widths of the bendable cuts. Each
# garment has a different pattern and silhouette; the IK pivots stay put.
CUTS = {
    'pip': {
        'arm': ((14, 12, 9), ('bf4c50', 'f78362', '833346'), ('913d51', 'bd5660', '6d3447')),
        'leg': ((22, 15, 9), ('186d72', '4caaa2', '164b59'), ('295461', '397982', '24404e')),
    },
    'vela': {
        'arm': ((14, 12, 9), ('b79dcf', 'e8ced9', '8c719e'), ('716489', '9983a6', '5e5179')),
        'leg': ((21, 14, 9), ('424070', '7172ab', '353359'), ('363456', '514e7c', '2e2e4b')),
    },
    'oro': {
        'arm': ((31, 23, 15), ('aa593f', 'd88655', '824431'), ('744331', 'a15f43', '5b382f')),
        'leg': ((32, 22, 14), ('405958', '6d8171', '2c484e'), ('31444c', '4b6564', '283840')),
    },
}


def _limb(art, node, lengths, kind, cut, colors, *, parent=None):
    arm = kind == 'arm'
    sign, setback, turn = (1, 3.38, 150) if arm else (-1, 3.85, 155)
    base = _art(lengths, cut, sign, setback, False)
    folded = _art(lengths, cut, sign, setback, True)
    cloth, light, shadow = colors
    for i, (name, color) in enumerate(zip(('shell', 'light', 'fold-low', 'fold-high'), (cloth, light, shadow, shadow))):
        commands, anchors = _commands(base[i])
        bend, _ = _commands(folded[i])
        edge = None if i else stroke(rgba(INK), 2.6)
        shape = art.shape(f'{node}-{name}', path(commands, fill=rgba(color), stroke=edge),
                          parent=parent or node, order=int(i > 0))
        art.set_deform(shape, anchors, bend_angles=(38, turn), bend_commands=bend)


def _fist(art, node, who, near, *, parent=None):
    parent = parent or node

    def draw(name, color, start, *part, order=0, edge=None):
        contour(art, f'{node}-{name}', color, start, *part, edge=edge, order=order, parent=parent)

    main, light, wrap = {
        'pip': (('914646', 'e99a6b', 'f3be74'), ('713845', 'bf745d', 'b98464')),
        'vela': (('66465f', 'cea2bc', 'efe1cb'), ('4e384f', '907087', 'b4abb2')),
        'oro': (('5c3a35', 'c1834a', '326c68'), ('503536', '90583d', '385452')),
    }[who][not near]
    span = {'pip': 12, 'vela': 10, 'oro': 17}[who]
    draw('fist', main, (-7, -span+1), (7, -span), (13, -span-7, 24, -span-6),
         (29, -span-2, 24, -span+1), (38, -span-2, 44, -span+6, 41, 0),
         (43, span-3, 34, span+2, 26, span), (14, span+1, 3, span-2, -7, span-1), edge=EDGE)
    draw('knuckles', light, (23, -span+3), (38, -span, 41, -5, 35, -2), (27, -1, 23, -3, 23, -span+3), order=1)
    draw('cuff', wrap, (-10, -span-2), (3, -span-2), (6, span), (-9, span+2), edge=EDGE, order=2)
    draw('cuff-seam', None, (-4, -span+2), (-2, span-3), edge=(light, 1.8), order=3)
    if who == 'oro':
        for i in range(2):
            oval(art, f'{node}-rivet-{i}', -6+i*5, -6+i*11, 2.5, 2.5, light, parent=parent, order=4)


def _shoe(art, node, who, near):
    def draw(name, color, start, *part, order=0, edge=None):
        contour(art, f'{node}-{name}', color, start, *part, edge=edge, parent=node, order=order)

    # The painted underside, like the T3 landmarks, is the segment
    # (-22,24)–(47,24). No outline is stroked below the contact plane.
    if who == 'pip':
        body, trim = ('286f70', 'fac77c') if near else ('2c4d58', 'a98a71')
        draw('pip-spring-shoe', body, (-22, 18), (-24, 8, -22, -6, -18, -14), (13, -15),
             (11, -5, 21, 4, 32, 7), (45, 5, 52, 13, 47, 18), edge=EDGE)
        draw('speed-flash', trim, (-18, 3), (16, 3), (39, 12), (9, 8), (-19, 13), order=2)
        draw('ankle-wrap', 'c8574e' if near else '944951', (-22, -9), (13, -10), (16, -2), (-22, 1), order=3)
    elif who == 'vela':
        body, trim = ('433454', 'e8bc83') if near else ('3c374f', 'a28880')
        draw('vela-riding-boot', body, (-22, 18), (-23, 4, -18, -11, -18, -41),
             (1, -46, 15, -41), (11, -29, 12, -6, 24, 4), (31, 10, 50, 9, 47, 18), edge=EDGE)
        draw('boot-inlay', trim, (-16, -37), (10, -39), (8, -35), (-8, -31), (-7, -8, 1, 2, 8, 6),
             (-9, 1, -13, -15, -16, -37), order=2)
        draw('boot-vamp', None, (11, 4), (27, 12, 41, 13), edge=(trim, 2), order=2)
    else:
        body, trim = ('77513a', 'e3a76a') if near else ('543e38', 'ac7651')
        draw('oro-steel-toe', body, (-22, 18), (-23, 5, -23, -11, -20, -24),
             (7, -30, 20, -19), (16, -4, 26, 4, 34, 4), (46, 3, 50, 8, 47, 18), edge=EDGE)
        draw('toe-plate', trim, (23, 17), (20, 7, 30, 4, 41, 5), (49, 6, 49, 11, 47, 17), order=2)
        draw('heel-piece', '3c3b3f', (-23, -1), (-11, -3), (-9, 15), (-23, 17), order=2)
        for i in range(3):
            draw(f'boot-hardware-{i}', None, (1+i*4, -14+i*7), (15+i*4, -17+i*7), edge=(trim, 2.6), order=2)
    draw('sole', INK, (-22, 24), (-22, 18), (-14, 16), (46, 16), (47, 18), (47, 24), order=3)
    draw('welt', trim, (-20, 19), (45, 18), (45, 20), (-20, 21), order=4)


def _tailor(art, roles, p, who):
    def cut(name, color, start, *parts, order=0, edge=None, parent='torso'):
        def units(pair):
            return tuple(x * (p.torso_length if i % 2 else p.torso_width) for i, x in enumerate(pair))
        contour(art, name, color, units(start), *map(units, parts), edge=edge, order=order, parent=roles[parent])

    def seat(color, widths):
        back, front = widths
        cut(f'{who}-seat', color, (back, -.2), (front, -.2), (front+.1, -.06, front, .12, front-.12, .13),
            (.03, .2, back+.1, .17, back, .07), (back-.1, -.04, back-.05, -.09, back, -.2),
            edge=EDGE, order=24, parent='hip')

    if who == 'pip':
        seat('23686c', (-.43, .35))
        cut('pip-utility-romper', 'bc484f', (-.29, -1.01), (-.5, -.97, -.59, -.88, -.54, -.72),
            (-.52, -.49, -.36, -.39, -.43, -.18), (-.28, -.07, .19, -.08, .42, -.16),
            (.31, -.37, .45, -.56, .5, -.72), (.54, -.9, .28, -1.04, .13, -.99), edge=EDGE)
        cut('pip-racing-panel', 'f0785f', (-.31, -.97), (-.52, -.87, -.49, -.67, -.44, -.59),
            (-.37, -.46, -.36, -.39, -.25, -.30), (-.27, -.46, -.14, -.66, -.18, -.77),
            (-.10, -.9, -.19, -.95, -.31, -.97), order=1)
        cut('pip-placket', '8e3c4e', (.07, -.92), (.2, -.98), (.39, -.61, .23, -.46, .15, -.17),
            (.05, -.15), (.18, -.49, .27, -.68, .07, -.92), order=2)
        cut('pip-collar', 'efb96e', (-.36, -.98), (-.14, -.9, .01, -.89, .17, -1.01), (.28, -.96),
            (.11, -.81, -.15, -.82, -.4, -.93), edge=(INK, 1.7), order=3)
        cut('pip-webbing', '2e6969', (-.45, -.25), (-.12, -.17, .17, -.17, .44, -.21), (.43, -.1),
            (.12, -.06, -.22, -.08, -.45, -.14), edge=EDGE, order=3)
        cut('map-pocket', '306267', (-.37, -.35), (-.04, -.3), (-.05, -.12), (-.18, -.06), (-.41, -.14),
            edge=(INK, 1.8), order=4)
        cut('pocket-stitch', None, (-.34, -.29), (-.09, -.26), edge=('eeac6e', 2), order=5)
        cut('pip-buckle', 'ffe29b', (.06, -.22), (.26, -.22), (.25, -.115), (.065, -.11), edge=(INK, 1.5), order=5)
    elif who == 'vela':
        seat('4e4875', (-.43, .39))
        cut('vela-cutaway-tunic', '55518a', (-.24, -1.017), (-.46, -.99, -.52, -.82, -.5, -.67),
            (-.55, -.44, -.36, -.31, -.56, -.05), (-.56, .065), (-.33, .055, -.18, -.03, -.07, -.104),
            (.06, -.037, .24, .023, .34, .028), (.30, -.16, .28, -.36, .44, -.63),
            (.49, -.81, .42, -.97, .21, -1.015), edge=EDGE)
        cut('vela-ivory-bib', 'f0dabb', (-.23, -1.018), (-.15, -.94, .01, -.92, .15, -1.006),
            (.31, -.97, .39, -.84, .34, -.76), (.25, -.61, .14, -.59, .12, -.42),
            (-.05, -.5, -.08, -.68, -.29, -.79), (-.31, -.87, -.31, -.97, -.23, -1.018),
            edge=('3a365a', 2.2), order=2)
        cut('vela-silk-facing', '8387b7', (-.32, -.97), (-.36, -.8, -.27, -.72, -.17, -.65),
            (-.20, -.5, -.13, -.28, -.23, -.12), (-.31, -.02, -.41, -.01, -.47, .02),
            (-.27, -.26, -.38, -.45, -.41, -.62), (-.48, -.83, -.45, -.93, -.32, -.97), order=1)
        cut('vela-gold-piping', None, (-.31, -.98), (-.39, -.82, -.3, -.74, -.17, -.65),
            (-.24, -.48, -.09, -.27, -.29, -.08), edge=('cda477', 2.4), order=3)
        cut('vela-hem-braid', None, (-.50, .016), (-.35, .008, -.18, -.087, -.076, -.15),
            (.04, -.089, .22, -.022, .29, -.017), edge=('dbb088', 2.0), order=3)
        for i, (x, y) in enumerate(((-.035, -.77), (.017, -.68), (.04, -.585), (.074, -.49))):
            cut(f'vela-filigree-{i}', 'd89f73', (x-.055, y), (x, y-.025), (x+.058, y), (x, y+.025), order=3)
        cut('vela-sash-pin', 'e0b074', (-.26, -.30), (-.175, -.34), (-.085, -.298), (-.18, -.27), edge=(INK, 1.5), order=4)
    else:
        seat('405958', (-.49, .49))
        cut('oro-foundry-cuirass', '655849', (-.35, -1.02), (-.55, -1.01, -.66, -.87, -.66, -.67),
            (-.67, -.43, -.56, -.26, -.54, -.13), (-.22, .001, .26, -.01, .50, -.12),
            (.61, -.31, .56, -.48, .65, -.68), (.70, -.86, .54, -1.02, .29, -1.03), edge=EDGE)
        cut('oro-hearth-apron', 'b37a47', (-.3, -.65), (-.11, -.65, .22, -.79, .46, -.83),
            (.62, -.64, .51, -.39, .49, -.18), (.24, -.06, -.2, -.064, -.4, -.15),
            (-.45, -.3, -.45, -.49, -.3, -.65), edge=('493e38', 2.2), order=1)
        cut('oro-anvil-light', 'd89a57', (-.30, -.56), (.01, -.6, .18, -.7, .43, -.762),
            (.40, -.51, .23, -.43, .05, -.40), (-.03, -.23, -.23, -.2, -.34, -.18),
            (-.38, -.28, -.41, -.44, -.30, -.56), order=2)
        cut('oro-yoke', '43635d', (-.45, -1.006), (-.19, -.89, .07, -.92, .28, -1.025),
            (.42, -.97), (.21, -.78, -.13, -.78, -.39, -.86), (-.52, -.82), edge=EDGE, order=3)
        cut('oro-load-strap', '553c36', (-.39, -.99), (-.19, -.96), (-.31, -.70, -.27, -.39, -.13, -.13),
            (-.25, -.10), (-.44, -.38, -.49, -.77, -.39, -.99), edge=(INK, 1.8), order=3)
        cut('oro-anvil-belt', '443b3b', (-.54, -.23), (-.29, -.12, .18, -.11, .51, -.21), (.49, -.093),
            (.18, -.01, -.27, -.005, -.53, -.12), edge=EDGE, order=4)
        cut('oro-bronze-buckle', 'e5b677', (-.14, -.16), (.01, -.205), (.21, -.189), (.17, -.069),
            (-.02, -.052), (-.15, -.09), edge=(INK, 2), order=5)
        cut('oro-buckle-slot', None, (-.035, -.127), (.11, -.143), edge=('7f5a43', 3), order=6)
        for i, (x, y) in enumerate(((-.333, -.845), (-.32, -.71), (-.31, -.56), (.42, -.68), (.44, -.55))):
            oval(art, f'oro-rivet-{i}', x*p.torso_width, y*p.torso_length, 2.6, 2.6, 'f4cb87', parent=roles['torso'], order=5)


def _head(art, roles, who):
    parent = roles['head']

    def head(name, color, start, *parts, order=0, edge=None):
        contour(art, f'{who}-{name}', color, start, *parts, edge=edge, parent=parent, order=order)

    def spot(name, x, y, rx, ry, color, order=6):
        oval(art, f'{who}-{name}', x, y, rx, ry, color, parent=parent, order=order)

    if who == 'pip':
        head('neck', 'b86450', (-16, -40), (18, -32), (14, -14, 19, -8, 19, 0),
             (6, 7, -15, 5, -21, -5), (-15, -18, -18, -24, -16, -40), edge=EDGE)
        head('profile', 'edac76', (-30, -46), (-39, -69, -17, -89, 8, -87), (24, -85, 38, -72, 37, -57),
             (38, -50, 51, -47, 48, -41), (46, -37, 40, -40, 37, -38), (42, -27, 30, -20, 21, -21),
             (2, -20, -22, -29, -30, -46), edge=EDGE, order=2)
        head('cheek', 'd88162', (8, -45), (19, -43, 32, -42, 39, -39), (31, -26, 18, -24, 7, -32), order=3)
        head('swept-quiff', '743743', (-25, -33), (-43, -46, -39, -61, -41, -71), (-51, -67, -61, -77, -64, -90),
             (-53, -83, -45, -83, -40, -93), (-47, -97, -54, -100, -56, -110), (-36, -99, -33, -106, -20, -113),
             (-1, -124, 23, -117, 39, -107), (48, -101, 46, -98, 53, -93), (38, -90, 36, -80, 25, -76),
             (13, -67, 1, -76, -8, -62), (-17, -49, -12, -41, -25, -33), edge=EDGE, order=4)
        head('copper-sweep', 'bc6252', (-45, -91), (-25, -104, -16, -117, 12, -114),
             (24, -111, 34, -107, 38, -101), (16, -107, 12, -91, -9, -89), (-29, -93, -37, -83, -45, -91), order=5)
        head('quiff-thread', None, (-25, -88), (-15, -99, 8, -91, 24, -100), edge=('e18a61', 2.2), order=5)
        spot('ear', -10, -46, 9.5, 11, 'd28365')
        head('ear-arc', None, (-14, -45), (-15, -53, -7, -55, -6, -47), edge=('9f5349', 1.8), order=7)
        spot('ear-stud', -9, -39, 3, 3, 'f9d593', order=8)
        for i in range(4):
            spot(f'freckle-{i}', 12+i*4, -41+(i % 2)*2, 1.3, 1.2, 'a8544c')
        fit = (-2, 2, 1.07)
        colors = ('ffebc2', '205754', '66383f', '6e3542', '743a49', 'f3917f')
    elif who == 'vela':
        head('long-neck', '9e6054', (-15, -41), (18, -37), (10, -22, 14, -12, 27, -1),
             (9, 9, -17, 8, -27, -2), (-15, -14, -13, -26, -15, -41), edge=EDGE)
        head('profile', 'c98c6b', (-29, -50), (-36, -74, -11, -99, 8, -97), (30, -97, 37, -77, 33, -66),
             (33, -59, 39, -54, 46, -48), (53, -41, 43, -38, 36, -41), (40, -35, 34, -32, 35, -27),
             (32, -13, 20, -15, 12, -22), (-7, -24, -24, -32, -29, -50), edge=EDGE, order=2)
        head('cheek-plane', 'b47a68', (4, -56), (8, -45, 17, -45, 33, -45),
             (38, -33, 25, -21, 17, -25), (8, -29, 6, -40, 4, -56), order=3)
        head('braided-crown', '5e5578', (-27, -40), (-45, -48, -40, -67, -43, -78),
             (-60, -74, -64, -72, -68, -64), (-77, -69, -77, -79, -74, -88),
             (-81, -107, -64, -124, -48, -123), (-38, -137, -17, -136, -5, -125),
             (14, -129, 37, -116, 40, -96), (46, -85, 44, -77, 36, -73),
             (24, -88, 6, -84, -2, -73), (-9, -65, -16, -43, -27, -40), edge=EDGE, order=4)
        for i, (x, y, w) in enumerate(((-64, -88, 14), (-59, -101, 16), (-48, -113, 18), (-34, -122, 18),
                                       (-18, -124, 19), (-2, -116, 20), (16, -107, 18), (26, -94, 14))):
            head(f'plait-{i}', 'd7c5d6' if i % 2 == 0 else 'b5abc8', (x-w*.6, y+6),
                 (x-w*.55, y-7, x+w*.32, y-10, x+w*.72, y-3),
                 (x+w, y+4, x+.2*w, y+10, x-w*.6, y+6), edge=('655d80', 1.35), order=5)
        head('silver-temple', 'e6dbdf', (30, -87), (11, -83, -8, -88, -20, -72), (-37, -54, -24, -50),
             (-33, -45, -39, -61, -33, -73), (-25, -91, 5, -97, 30, -87), order=6)
        spot('ear', -7, -46, 7.7, 11.5, 'ba7d66', order=7)
        head('pendant', 'f1c48a', (-7, -39), (-1, -30, -3, -23, -8, -18),
             (-13, -26, -13, -31, -7, -39), edge=('705369', 1.6), order=8)
        spot('pendant-inlay', -8, -30, 2, 4, '9d7da2', order=9)
        fit = (2, -2, .91)
        colors = ('fff0cf', '423d75', '684052', '624253', '673449', 'e88c8b')
    else:
        head('neck', 'a46546', (-26, -35), (25, -33), (17, -20, 24, -13, 32, -1),
             (12, 8, -19, 8, -31, -3), (-23, -12, -23, -26, -26, -35), edge=EDGE)
        head('profile', 'd09760', (-33, -44), (-41, -57, -38, -80, -19, -90), (2, -102, 36, -90, 38, -64),
             (38, -58, 43, -55, 50, -50), (58, -44, 53, -39, 43, -39), (47, -29, 46, -19, 38, -15),
             (25, -8, 3, -12, -9, -22), (-21, -26, -31, -31, -33, -44), edge=EDGE, order=2)
        head('beard', '4d3d3b', (-31, -60), (-25, -55, -21, -47, -14, -41),
             (-7, -33, 6, -22, 16, -22), (26, -19, 34, -24, 43, -29), (47, -21, 42, -13, 38, -9),
             (28, -7, 12, -5, 6, -8), (-17, -14, -35, -31, -31, -60), edge=EDGE, order=3)
        head('jaw-light', '78604c', (-23, -36), (-12, -28, -5, -23, 5, -18), (18, -12, 28, -14, 34, -16),
             (28, -9, 13, -9, 5, -13), (-9, -16, -20, -25, -23, -36), order=4)
        head('brush-cut', '4c4140', (-32, -55), (-41, -64, -42, -83, -38, -94), (-46, -101),
             (-32, -104), (-36, -111), (-20, -109), (-11, -117), (-3, -110), (9, -113),
             (15, -108), (25, -106, 37, -102, 39, -95), (40, -87, 39, -81, 35, -77),
             (22, -83, 9, -86, -4, -81), (-15, -77, -14, -70, -19, -59), (-22, -51, -28, -50, -32, -55), edge=EDGE, order=5)
        head('silver-forelock', 'c3aa83', (-18, -100), (-6, -105, 17, -102, 31, -94),
             (33, -91, 35, -87, 35, -83), (24, -89, 13, -95, 2, -93), (-5, -96, -12, -95, -18, -100), order=6)
        spot('ear', -15, -50, 9.4, 13, 'c08459', order=7)
        head('ear-ridge', None, (-18, -47), (-20, -58, -10, -59, -11, -49), edge=('8b5240', 2.1), order=8)
        head('temple-nick', None, (10, -50), (14, -43), edge=('e7b77c', 2), order=8)
        spot('brass-earplug', -15, -41, 4, 3.8, 'e5b16b', order=8)
        fit = (5, -1, 1.05)
        colors = ('fff0ce', '3c5750', '674539', '503a36', '713d3d', 'e98d75')
    features = art.group(f'{who}-feature-fit', parent=roles['face'])
    for axis, value in zip(('x', 'y', 'scale'), fit):
        art.set_keyframes(features, axis, [(0, value, 'hold')])
    return paint_profile_features(art, features, style=FaceStyle(*map(rgba, colors)))


def _rear_arm(art, roles):
    # V3 paints contiguous subtrees. Put only far-arm art in a separate hip
    # child before either leg, while the T3 controls stay below the real torso.
    parent = roles['hip']
    mounts = {}
    for role, name in _REAR_CHAIN:
        source = roles[role]
        order = 0 if role == 'torso' else art._nodes[source]['order']
        mounts[role] = parent = art.group(name, parent=parent, order=order, visual_link=source)
    return mounts


def paint(art, roles, p, who, *, rear_arm=False):
    """Dress a T3 profile; opt in to a rear visual branch without moving its controls."""
    mounts = _rear_arm(art, roles) if rear_arm else {}
    for side in ('far', 'near'):
        near = side == 'near'
        for kind in ('arm', 'leg'):
            role = f'{kind}.{side}.target'
            cut, light, dark = CUTS[who][kind]
            lengths = getattr(p, f'{kind}_lengths')
            # Keep the deep-fold control points inside shorter profile variants.
            widths = tuple(min(w, cap * min(lengths)) for w, cap in zip(cut, (.32, .24, .16)))
            _limb(art, roles[role], lengths, kind, widths, light if near else dark, parent=mounts.get(role))
        hand = f'arm.{side}.hand'
        _fist(art, roles[hand], who, near, parent=mounts.get(hand))
        _shoe(art, roles[f'leg.{side}.boot'], who, near)
    _tailor(art, roles, p, who)
    return _head(art, roles, who)


def court(scene, floor):
    """Stage a low-contrast sun court around an unobstructed contact plane."""
    w, h = scene.width, scene.height
    root = scene.group('solstice-court', order=-40)

    def block(name, x, y, width, height, color, order):
        scene.shape(name, rect((x, y), (width, height), fill=rgba(color)), parent=root, order=order)

    def wash(name, color, start, *parts, order=0, edge=None):
        contour(scene, name, color, start, *parts, edge=edge, parent=root, order=order)

    def disc(name, x, y, rx, ry, color, order):
        oval(scene, name, x, y, rx, ry, color, parent=root, order=order)

    block('heliograph-sky', 0, 0, w, h, 'c8b6b6', -19)
    for i, (rx, ry, color) in enumerate(((885, 670, 'd4bcb9'), (709, 555, 'dfc4b9'),
                                         (518, 409, 'e8c9b8'), (337, 283, 'edcbb2'))):
        disc(f'sky-glaze-{i}', 1117, 320, rx, ry, color, -18+i)
    disc('sun-halo', 1117, 317, 212, 212, 'f5d7ba', -13)
    disc('sun-disc', 1117, 317, 162, 162, 'fae1bb', -12)
    for i, (dx, y, length) in enumerate(((-440, 224, 209), (-510, 246, 134), (250, 388, 185),
                                         (185, 410, 343), (-450, 474, 665), (-325, 490, 640))):
        wash(f'veil-{i}', 'f9ddc49c', (1117+dx, y), (1117+dx+64, y-6, 1117+dx+length-22, y-2, 1117+dx+length, y),
             (1117+dx+length-30, y+3, 1117+dx+59, y+8, 1117+dx, y), order=-11)
    wash('distant-ridge', 'bea5aa', (0, 612), (189, 556, 331, 650, 503, 619),
         (704, 584, 744, 520, 907, 581), (1098, 664, 1224, 551, 1378, 554),
         (1670, 519, 1740, 485, 1920, 561), (1920, floor), (0, floor), order=-10)
    wash('near-ridge', 'b39ba4', (0, 656), (172, 592, 331, 696, 512, 694),
         (690, 692, 789, 622, 945, 665), (1094, 707, 1189, 677, 1337, 640),
         (1605, 568, 1664, 657, 1920, 605), (1920, floor), (0, floor), order=-9)
    for i, (x, y, span, rise) in enumerate(((153, 682, 166, 132), (400, 710, 124, 98), (663, 728, 113, 81),
                                            (1258, 705, 105, 97), (1469, 674, 136, 119), (1698, 665, 149, 149))):
        # Distant horn-shaped exhausts make the court a working roof, not a track.
        wash(f'kiln-{i}', 'ab919a', (x-span*.65, y+35), (x-span*.45, y+12, x-span*.32, y-rise*.45, x-span*.35, y-rise),
             (x+span*.17, y-rise), (x+span*.15, y-rise*.37, x+span*.35, y+16, x+span*.55, y+35), order=-8)
        disc(f'kiln-rim-{i}', x-span*.09, y-rise, span*.27, 6, 'bf9fa0', -7)
        disc(f'kiln-mouth-{i}', x-span*.09, y-rise, span*.20, 3, 'a48b96', -6)
    block('parapet-cap', 0, 737, w, 9, 'd0afb1', -5)
    block('parapet-shadow', 0, 746, w, 5, 'a38998', -5)
    block('parapet-wall', 0, 751, w, floor-751, 'bea1a8', -5)
    for i in range(17):
        x = 15+120*i
        wash(f'parapet-slot-{i}', 'b095a1', (x, 765), (x+61, 765), (x+67, 775), (x+63, 805),
             (x+5, 805), (x, 794), order=-4)
        wash(f'parapet-seam-{i}', None, (x+7, 805), (x+63, 805), edge=('d0afb1', 1.5), order=-3)
    block('court-floor', 0, floor, w, h-floor, 'd5af91', -2)
    block('contact-inlay', 0, floor, w, 3, 'f3c9a0', -1)
    for i, (y, color) in enumerate(((876, 'dcb598'), (918, 'd2a88e'), (979, 'c9a18a'), (1056, 'bc9381'))):
        block(f'floor-band-{i}', 0, y, w, h-y, color, i)
        wash(f'floor-line-{i}', None, (0, y), (w, y), edge=('ecc19b', 1.7), order=5)
    for i in range(14):
        x = 960+(i-6.5)*90
        wash(f'paving-ray-{i}', None, (x, floor+7), (960 + (x-960)*2.2, h), edge=('b68f80', 1.7), order=5)
    for i in range(13):
        x = 69+i*147
        wash(f'tile-lozenge-{i}', 'e3b894', (x-12, 879), (x, 873), (x+12, 879), (x, 884), order=6)
    for side, x in ((1, 0), (-1, w)):
        def sx(d):
            return x + side*d

        # Slim foreground frames leave the entire action lane empty.
        wash(f'court-buttress-{side}', '9d8290', (sx(0), 0), (sx(102), 0), (sx(77), 73), (sx(65), 731),
             (sx(89), 807), (sx(123), 868), (sx(0), 893), order=7)
        wash(f'buttress-lit-{side}', 'c19b9c', (sx(71), 0), (sx(102), 0), (sx(77), 73), (sx(65), 731),
             (sx(89), 807), (sx(62), 808), (sx(47), 737), (sx(55), 101), order=8)
        for i in range(4):
            y = 121 + i*27
            wash(f'buttress-notch-{side}-{i}', 'ccaaa5', (sx(15), y), (sx(39), y),
                 (sx(43), y+5), (sx(15), y+5), order=9)
        for i, (dx, y, lx, ly) in enumerate(((62, 1017, 36, -68), (109, 1041, 64, -37),
                                              (33, 1016, -10, -82), (76, 1055, 71, -17))):
            leaf(scene, f'copper-sedge-{side}-{i}', sx(dx), y, lx*side, ly, '8d777f', parent=root, order=9)
    for i, (x, y) in enumerate(((724, 267), (753, 251), (763, 274), (1510, 244), (1502, 269))):
        wash(f'swift-{i}', None, (x-11, y-3), (x-5, y-5, x, y+1), (x+6, y-4, x+12, y-2),
             edge=('9e7f8a', 1.7), order=-1)


def shadow(scene, motion, floor, width):
    """Follow the hips with an understated ground wash, not a second contact."""
    track = next(keys for role, axis, keys in motion.tracks if (role, axis) == ('hip', 'x'))
    for i, (factor, y, depth, color) in enumerate(((1.25, 6, 14, '7d5c6223'), (.86, 7, 8, '76565a2a'))):
        mark = oval(scene, f'actor-wash-{i}', 0, floor+y, width*factor, depth, color, order=-12+i)
        scene.set_keyframes(mark, 'x', [(t, v, 'linear') for t, v in track])
