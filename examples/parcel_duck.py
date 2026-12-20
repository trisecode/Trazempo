"""Original vector set dressing and the working parcel lid for the reveal."""

from trazempo.graph import rect, stroke
from trazempo.props import PropDefinition

from .cartoon import contour, oval, rgba

BOX_W, BOX_H = 100, 140
HINGE = (-54, -BOX_H)
LID = PropDefinition('door', width=108, height=12, handle_radius=96, handle_height=3)


def workshop(scene, floor):
    wall = scene.group('workshop', order=-30)

    def block(name, x, y, w, h, color, order=0):
        scene.shape(name, rect((x, y), (w, h), fill=rgba(color)), parent=wall, order=order)

    def poly(name, color, start, *segments, order=0, edge=None):
        contour(scene, name, color, start, *segments, edge=edge, parent=wall, order=order)

    block('workshop-plaster', -800, -500, 3600, 1800, '19414a', -9)
    for i, (x, w) in enumerate(((200, 355), (627, 585), (1280, 545), (1895, 355))):
        block(f'panel-shadow-{i}', x, 58, w, 693, '122d39', -8)
        block(f'panel-inlay-{i}', x+8, 62, w-16, 682, '21505a', -7)
        block(f'panel-rim-{i}', x+14, 71, w-28, 3, '3b6467', -6)
    for i, color in enumerate(('1a3b44', '17363e', '163138')):
        block(f'wall-base-{i}', -800, 754+69*i, 3600, 69, color, -6)
    block('workshop-baseboard', -800, 956, 3600, 24, '112c35', -5)
    # Amber practicals: layered washes with hanging cables and brass shields.
    for i, x in enumerate((401, 994, 1700, 2150)):
        for j, (rx, ry) in enumerate(((178, 262), (129, 196), (86, 128))):
            oval(scene, f'lamp-wash-{i}-{j}', x, 235, rx, ry, ('fb803212', 'f2ac3420', 'ffba4f26')[j],
                 parent=wall, order=-5+j)
        block(f'lamp-wire-{i}', x-4, -500, 8, 659, '102a34', 1)
        poly(f'lamp-shade-{i}', '845637', (x-54, 186), (x-25, 152), (x+25, 152), (x+54, 186),
             edge=('132f39', 4), order=1)
        oval(scene, f'lamp-amber-{i}', x, 190, 47, 10, 'ffc25f', parent=wall, order=2)
        oval(scene, f'lamp-core-{i}', x, 190, 25, 5, 'ffe5a6', parent=wall, order=3)
    # Pinned jigs, drawers and spanners make a recognizable working room.
    for i, (x, y, w) in enumerate(((235, 392, 267), (655, 362, 246), (1590, 335, 203), (1920, 394, 268))):
        block(f'pegboard-rim-{i}', x, y, w, 172, '183942', 1)
        block(f'pegboard-{i}', x+6, y+5, w-12, 158, '315a5a', 2)
        for j in range(8):
            for k in range(4):
                oval(scene, f'peg-{i}-{j}-{k}', x+16+(w-32)*j/7, y+18+37*k, 2, 2, '1c4148',
                     parent=wall, order=3)
        for j, offset in enumerate((31, 83, 142)):
            px, py = x+offset, y+31+15*(j % 2)
            poly(f'spanner-{i}-{j}', '78948b', (px-12, py), (px-5, py+7), (px+4, py+4),
                 (px+8, py-4), (px+12, py+7), (px+4, py+17), (px+7, py+70+8*j),
                 (px-1, py+77+8*j), (px-5, py+69+8*j), (px-6, py+18), order=4)
        block(f'stock-rack-{i}', x-8, y+190, w+19, 14, '543f3a', 1)
        block(f'stock-rack-edge-{i}', x-7, y+190, w+17, 4, '947052', 2)
        for j in range(4):
            bx, height = x+9+39*j, (28, 46, 33, 23)[j]
            block(f'parts-bin-{i}-{j}', bx, y+190-height, 34, height, ('366971', '87644e')[j % 2], 1)
            block(f'bin-pull-{i}-{j}', bx+9, y+196-height, 14, 3, 'c2a27b', 2)
    for i, y in enumerate((813, 873)):
        poly(f'copper-pipe-{i}', None, (-800, y), (210, y), (232, y, 244, y+20, 244, y+37),
             (244, y+51), (252, y+67, 264, y+71, 283, y+71), (2490, y+71), edge=('5e5550', 6), order=-4)
    scene.shape('floor', rect((-800, floor), (3600, 600), fill=rgba('24434a')), order=-20)
    tiles = scene.group('workshop-floor-inlay', order=-19)
    for i in range(-10, 18):
        x = 1200+i*98
        contour(scene, f'stone-joint-{i}', None, (x, floor), (1200+i*240, 1580),
                edge=('182e39', 2), parent=tiles)
    for i, y in enumerate((floor+14, floor+50, floor+116, floor+214)):
        contour(scene, f'floor-course-{i}', None, (-800, y), (2800, y), edge=('1b333d', 2), parent=tiles)


def parcel_art(scene, box):
    """Repaint the v0.11 box around its unchanged side grips."""
    root = box.root_id
    scene.set_keyframes(box.node_id('lid'), 'opacity', [(0, 0, 'hold')])
    scene.set_fill(box.node_id('body'), rgba('ad6b41'))
    scene._nodes[box.node_id('body')]['order'] = 3
    for side in ('left', 'right'):
        scene._nodes[box.node_id(f'handle-{side}')]['order'] = 8
    for name, x, y, w, h, color, order in (
        ('cavity', -50, -148, 100, 26, '573b39', 0),
        ('front-lip', -50, -139, 100, 7, 'e1a46a', 4),
        ('front-shade', -50, -132, 11, 132, '774539', 4),
        ('paper-seam', -36, -14, 84, 2, '894f3a', 4),
        ('strap', 28, -132, 13, 132, '774736', 5),
        ('strap-stitch', 31, -131, 1.5, 128, 'bd8757', 6),
        ('paper-patch', -31, -97, 48, 32, 'e9ba82', 6),
        ('paper-corner', 8, -97, 9, 10, 'f4d396', 7),
    ):
        scene.shape(f'{root}-{name}', rect((x, y), (w, h), fill=rgba(color)), parent=root, order=order)
    for i in range(3):
        oval(scene, f'{root}-rivet-{i}', -30+25*i, -9, 2, 2, 'e1a46a', parent=root, order=7)


def lid_art(scene):
    """A rigid lift lid with a left hinge and a rectangular native grip."""
    lid = scene.group('parcel-lid', order=1)
    for name, x, y, w, h, color, order in (
        ('board', 0, -12, 108, 12, '8b5139', 0),
        ('crease', 2, -12, 104, 3, 'db9f68', 1),
        ('band', 82, -11, 13, 10, '673f33', 2),
        ('handle', 89, -7, 14, 8, '734438', 3),
    ):
        scene.shape(f'{lid}-{name}', rect((x, y), (w, h), fill=rgba(color),
                                         stroke=stroke(rgba('57392f'), 1)), parent=lid, order=order)
    oval(scene, 'lid-hinge-rim', 1, -5, 7, 7, '533b36', parent=lid, order=4)
    oval(scene, 'lid-hinge-pin', 1, -5, 5, 5, 'b48c60', parent=lid, order=5)
    return lid


def duck_art(scene, parcel):
    """Bath-toy silhouette: swept tail, molded wing and a rounded orange bill."""
    root = scene.group('rubber-duck', parent=parcel, order=2, pivot=(0, 0))
    ink = ('704126', 2.7)
    contour(scene, 'duck-rubber-body', 'ffda31', (-42, -28), (-36, -32, -23, -26, -16, -28),
            (-8, -30, -4, -39, -7, -45), (-17, -66, -7, -87, 14, -87),
            (31, -88, 41, -74, 39, -59), (38, -50, 31, -41, 25, -38),
            (36, -34, 40, -20, 32, -10), (20, 6, -13, 8, -29, -1),
            (-39, -7, -45, -19, -42, -28), edge=ink, parent=root)
    contour(scene, 'duck-undercast', 'f3aa26', (-39, -19), (-17, -5, 19, -9, 34, -17),
            (30, 0, 9, 5, -10, 3), (-28, 0, -36, -7, -39, -19), parent=root, order=1)
    contour(scene, 'duck-molded-wing', 'ffeb5f', (-26, -22), (-12, -29, 3, -33, 16, -24),
            (23, -18, 18, -12, 7, -11), (-4, -7, -19, -11, -26, -22),
            edge=('dc9128', 1.7), parent=root, order=2)
    contour(scene, 'duck-orange-bill', 'fb8a35', (32, -60), (43, -61, 43, -58, 53, -59),
            (60, -56, 56, -50, 51, -49), (42, -43, 37, -45, 30, -49),
            (27, -53, 28, -58, 32, -60), edge=ink, parent=root, order=3)
    contour(scene, 'duck-bill-line', None, (35, -52), (42, -50, 48, -51, 54, -55),
            edge=('b75d28', 1.5), parent=root, order=4)
    oval(scene, 'duck-cheek', 25, -53, 6, 3.3, 'f5a52c', parent=root, order=4)
    oval(scene, 'duck-eye', 25, -66, 4.8, 6, '422b2e', parent=root, order=4)
    oval(scene, 'duck-eye-glint', 26.3, -68, 1.6, 1.7, 'fff9d5', parent=root, order=5)
    contour(scene, 'duck-rubber-glint', None, (-3, -70), (0, -79, 9, -81, 17, -79),
            edge=('fff89b', 4), parent=root, order=4)
    return root
