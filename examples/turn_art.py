"""Hand-painted, head-local turn cels for the Solstice Works cast."""
from trazempo.character import CharacterInstance
from trazempo.graph import SceneGraph, Template

if __package__:
    from .cartoon import contour, oval
else:
    from cartoon import contour, oval

INK = '292838'


class _Cel:
    def __init__(self, art, node_id, parent):
        self.art = art
        self.parent = art.group(node_id, parent=parent)
        self.order = 0

    def path(self, name, fill, start, *segments, edge=(INK, 2.7)):
        self.order += 1
        contour(self.art, f'{self.parent}-{name}', fill, start, *segments,
                edge=edge, parent=self.parent, order=self.order)

    def dot(self, name, x, y, rx, ry, fill):
        self.order += 1
        oval(self.art, f'{self.parent}-{name}', x, y, rx, ry, fill,
             parent=self.parent, order=self.order)

    def ears(self, front, span, y, color, ridge):
        for side, x, w in (('far', span, 8 if front else 4.5),
                           ('near', -span + (0 if front else 5), 8)):
            self.path('ear-'+side, color, (x-w, y), (x-w, y-13, x+w, y-14, x+w, y),
                      (x+w, y+12, x-w, y+13, x-w, y), edge=(INK, 2))
            self.path('ear-ridge-'+side, None, (x-w*.5, y+2), (x, y-10, x+w*.5, y-4, x+w*.4, y+1),
                      edge=(ridge, 1.7))

    def eyes(self, front, *, centers, rise, size, iris, crease, tilt):
        for side, x, w in zip(('near', 'far'), centers, (size, size if front else size*.55)):
            y = rise - (1 if side == 'far' and not front else 0)
            self.path('eye-'+side, 'fff0cf', (x-w, y), (x, y-12+tilt, x+w, y+tilt),
                      (x, y+10, x-w, y), edge=(crease, 1.8))
            pupil = x if front else x + .17*w
            self.dot('iris-'+side, pupil, y-.6, 3.8 if w > 7 else 2.6, 4.1, iris)
            self.dot('glint-'+side, pupil-1, y-2, .95, 1, 'fff7dc')
            self.path('brow-'+side, None, (x-w, y-10), (x, y-17+tilt, x+w, y-10+tilt), edge=(crease, 3))


def _pip(c, front):
    x = 0 if front else 14
    c.path('neck', 'b86450', (-14, -39), (15+x*.3, -37), (14, -16, 19, -8, 19, 0),
           (6, 7, -15, 5, -21, -5), (-15, -18, -18, -24, -14, -39))
    c.ears(front, 33, -46, 'd28365', '9f5349')
    c.path('face', 'edac76', (-31, -64), (-37, -84, -17, -95, 4, -91), (34, -91, 42, -72, 33+x*.2, -53),
           (39, -37, 25+x*.4, -19, 3+x*.65, -21), (-16, -19, -33, -34, -31, -64))
    c.path('cheek', 'd88162', (-29, -45), (-25, -32, -16, -27, -3, -25),
           (-15, -36, -6, -38, -29, -45), edge=None)
    c.path('swept-quiff', '743743', (-30, -49), (-37, -57, -34, -74, -42, -77),
           (-51, -76, -57, -88, -58, -98), (-47, -92, -37, -89, -32, -98), (-47, -104, -47, -109, -50, -114),
           (-34, -105, -26, -112, -17, -116), (4, -127, 29, -116, 40+x*.2, -107),
           (42+x*.3, -102, 42, -98, 48, -96), (38, -94, 35, -81, 21, -78),
           (7+x, -84, -2+x, -74, -10+x, -70), (-23, -73, -25, -57, -30, -49))
    c.path('copper-sweep', 'bc6252', (-45, -96), (-22, -104, -17, -117, 13, -115),
           (23, -113, 33+x*.2, -107, 37, -103), (12, -108, 12+x*.3, -91, -12, -93),
           (-25, -98, -34, -86, -45, -96), edge=None)
    c.path('quiff-thread', None, (-22, -93), (-10, -105, 8, -95, 23, -102), edge=('e18a61', 2.2))
    c.eyes(front, centers=(-14+x*.54, 14+x), rise=-57, size=9, iris='205754', crease='66383f', tilt=0)
    c.path('nose', 'f2b883', (x-4, -53), (x+3, -48, x+(8 if front else 17), -42),
           (x+(8 if front else 20), -36, x-4, -35, x-6, -40), edge=('9f5349', 1.7))
    c.path('mouth', None, (x-10, -33), (x-2, -27, x+8, -28, x+(13 if front else 15), -34), edge=('743a49', 2.1))
    for i, (fx, fy) in enumerate(((-21+x*.3, -43), (-17+x*.35, -41), (-12+x*.35, -42), (23+x*.54, -44))):
        c.dot('freckle' if i == 0 else f'freckle-{i}', fx, fy, 1.2, 1.15, 'a8544c')
    c.dot('ear-stud', -34 if front else -31, -39, 2.8, 2.8, 'f9d593')


def _vela(c, front):
    x = 0 if front else 13
    c.path('neck', '9e6054', (-14, -44), (15+x*.4, -41), (10, -22, 14, -12, 27, -1),
           (9, 9, -17, 8, -27, -2), (-15, -14, -13, -26, -14, -44))
    c.ears(front, 29, -48, 'ba7d66', '8f584f')
    c.path('face', 'c98c6b', (-29, -70), (-28, -94, -14, -103, 6, -101), (31, -99, 35, -78, 30+x*.3, -61),
           (30+x*.4, -39, 25+x*.5, -26, 3+x*.8, -17), (-8, -17, -26, -36, -29, -70))
    c.path('cheek-plane', 'b47a68', (-28, -53), (-18, -49, -10, -51, -8, -42), (-3, -31, 1, -25, x*.8, -22),
           (-15, -26, -23, -32, -28, -53), edge=None)
    c.path('braided-crown', '5e5578', (-27, -42), (-40, -47, -34, -67, -40, -78),
           (-53-x*.5, -78, -58-x*.55, -79, -60-x*.55, -67), (-74, -79, -68, -110, -49, -121),
           (-39, -138, -10, -139, 4, -127), (22, -133, 40, -117, 40, -98),
           (45, -85, 35, -73, 31, -72), (24, -83, 12+x*.45, -85, 3+x*.4, -86),
           (-13, -85, -22, -64, -27, -42))
    plait = ((-51, -95), (-49, -108), (-37, -117), (-23, -124), (-8, -124), (8, -118), (22, -109), (30, -96))
    for i, (bx, y) in enumerate(plait):
        bx -= x*(7-i)/9
        c.path('plait' if i == 0 else f'plait-{i}', 'd7c5d6' if i%2 == 0 else 'b5abc8', (bx-9, y+5),
               (bx-8, y-8, bx+4, y-10, bx+10, y-3), (bx+12, y+4, bx+2, y+10, bx-9, y+5), edge=('655d80', 1.35))
    c.path('silver-temple', 'e6dbdf', (25, -87), (11, -84, -8, -88, -16, -75),
           (-23, -66, -26, -59, -28, -56), (-30, -78, -13, -96, 25, -87), edge=None)
    c.eyes(front, centers=(-13+x*.45, 13+x), rise=-61, size=9, iris='423d75', crease='624253', tilt=-2)
    c.path('nose', 'd89c79', (x-3, -59), (x-2, -50, x+(5 if front else 17), -42),
           (x+7, -37, x+1, -37, x-5, -41), edge=('9e6054', 1.7))
    c.path('mouth', 'a25364', (x-9, -32), (x, -36, x+(9 if front else 13), -33),
           (x+3, -24, x-4, -27, x-9, -32), edge=('673449', 1.35))
    px = -29 if front else -25
    c.path('pendant', 'f1c48a', (px, -42), (px+6, -33, px+4, -26, px-1, -20),
           (px-6, -28, px-7, -34, px, -42), edge=('705369', 1.6))
    c.dot('pendant-inlay', px-1, -33, 2, 4, '9d7da2')


def _oro(c, front):
    x = 0 if front else 15
    c.path('neck', 'a46546', (-26+x*.2, -36), (25+x*.4, -33), (17, -20, 24, -13, 32, -1),
           (12, 8, -19, 8, -31, -3), (-23, -12, -23, -26, -26, -36))
    c.ears(front, 41, -51, 'c08459', '8b5240')
    c.path('face', 'd09760', (-39, -65), (-44, -87, -15, -102, 8, -99), (31, -101, 44, -85, 40+x*.2, -68),
           (38+x*.4, -48, 47, -33, 31+x*.4, -21), (12+x*.5, -10, -15, -11, -32, -24), (-41, -35, -43, -50, -39, -65))
    c.path('beard', '4d3d3b', (-38, -53), (-29, -52, -30, -35, -14+x*.4, -31),
           (-7+x*.5, -39, -1+x, -39, x, -39), (7+x, -38, 18+x*.8, -36, 23+x*.7, -30),
           (30+x*.35, -35, 41+x*.2, -44, 40+x*.2, -51), (49, -29, 36, -11, 23+x*.5, -9),
           (13+x*.5, -2, -15, -10, -26, -17), (-38, -25, -43, -39, -38, -53))
    c.path('jaw-light', '78604c', (-31, -33), (-21, -21, 1, -15, 17+x*.6, -15), (11+x*.5, -9, -9, -13, -18, -17),
           (-24, -22, -29, -25, -31, -33), edge=None)
    c.path('brush-cut', '4c4140', (-39, -56), (-45, -66, -43, -86, -40, -100), (-46, -106), (-33, -106),
           (-35, -113), (-20, -109), (-11, -117), (-4, -110), (10+x*.35, -113), (17+x*.3, -107),
           (38, -104, 46, -98, 43, -90), (40, -78, 32, -80, 26, -82), (4, -87, -14, -83, -23, -74),
           (-29, -66, -29, -57, -39, -56))
    c.path('silver-forelock', 'c3aa83', (-24, -101), (-3, -110, 22, -102, 36, -94),
           (40, -91, 40, -86, 37, -84), (25, -91, 16+x*.3, -97, 0, -95), (-10, -97, -21, -95, -24, -101), edge=None)
    c.eyes(front, centers=(-17+x*.42, 17+x), rise=-64, size=10, iris='3c5750', crease='503a36', tilt=2)
    c.path('nose', 'dfaa70', (x-5, -64), (x-7, -56, x+(7 if front else 20), -50),
           (x+(14 if front else 23), -41, x+4, -39, x-6, -43), (x-13, -45, x-11, -50, x-8, -53), edge=('8b5240', 2.15))
    c.path('mouth', None, (x-11, -31), (x-2, -34, x+8, -34, x+(12 if front else 14), -31), edge=('e1a278', 2.4))
    c.path('temple-nick', None, (-29+x*.45, -51), (-25+x*.45, -44), edge=('e7b77c', 2))
    c.dot('brass-earplug', -41 if front else -37, -44, 3.7, 3.6, 'e5b16b')


_PAINTERS = {'short': _pip, 'tall': _vela, 'broad': _oro}


def install_turn_art(scene: SceneGraph, actor: CharacterInstance, body: str) -> None:
    """Attach new quarter and front cels; keep the original profile and controls intact."""
    if body not in _PAINTERS:
        raise ValueError(f'unknown cast body: {body}')
    head = actor.node_id('head')
    art = Template()
    for suffix, front in (('q', False), ('f', True)):
        _PAINTERS[body](_Cel(art, f'{head}-{suffix}', head), front)
        art.set_keyframes(f'{head}-{suffix}', 'opacity', [(0, 0, 'hold')])
    # Reuse the SDK's all-or-nothing duplicate check for the complete pair.
    scene._insert(art._nodes)
