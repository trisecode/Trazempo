"""Vector sets for the approach, threshold and reverse into the workshop."""
from trazempo.graph import rect, stroke
from trazempo.props import PropDefinition

from .cartoon import contour, oval, rgba

FLOOR = 980
HINGE = (1235, FLOOR)
DOOR = PropDefinition('door', width=260, height=710, handle_radius=218, handle_height=448)


def _block(scene, name, x, y, w, h, color, order, *, parent=None, edge=None):
    return scene.shape(name, rect((x, y), (w, h), fill=rgba(color),
                                  stroke=stroke(rgba(edge), 4) if edge else None),
                       parent=parent, order=order)


def _window(scene, name, x, y, w, h):
    sill = y + h
    _block(scene, name + '-recess', x - 11, y - 11, w + 22, h + 29, '213d47', -24)
    _block(scene, name + '-glass', x, y, w, h, 'ecae68', -23)
    contour(scene, name + '-reflection', 'ffdb95', (x+8, y+9), (x+w-19, y+9),
            (x+w*.55, sill-8), (x+8, sill-8), order=-22)
    for i, dx in enumerate((w/3, 2*w/3)):
        _block(scene, f'{name}-mullion-{i}', x + dx - 4, y, 8, h, '71544d', -21)
    _block(scene, name + '-rail', x, y + h*.58, w, 7, '71544d', -21)
    _block(scene, name + '-sill', x - 20, sill, w + 40, 15, '72958c', -20)
    _block(scene, name + '-sill-edge', x - 20, sill + 13, w + 40, 7, '274954', -20)


def _floor(scene, inside):
    _block(scene, 'floor', -1700, FLOOR, 5700, 500, '343343' if inside else '303b48', -16)
    _block(scene, 'floor-lip', -1700, FLOOR, 5700, 4, '7e6a65' if inside else '767773', -15)
    for i in range(13):
        x = -800 + i * 325
        contour(scene, f'floor-joint-{i}', None, (x, FLOOR + 5), (x + (x - 1020)/4, 1160),
                edge=('262838' if inside else '273443', 3), order=-14)
    for i, y in enumerate((1000, 1038, 1094)):
        _block(scene, f'floor-course-{i}', -1700, y, 5700, 2, '45414b' if inside else '40505a', -13)


def exterior(scene):
    """Late sun over a teal frontage; return the v0.11 leaf/contact prop."""
    _block(scene, 'cream-sky', -1700, -500, 5700, 1600, 'efe0c3', -50)
    oval(scene, 'sun-halo', 242, 265, 142, 142, 'f5e7c5', order=-49)
    oval(scene, 'sun', 242, 265, 69, 69, 'ffedba', order=-48)
    for i, (x, y, w) in enumerate(((-270, 141, 280), (287, 153, 430), (20, 339, 131))):
        contour(scene, f'sky-cloud-{i}', 'f8ead2', (x, y),
                (x+w*.35, y-36, x+w*.67, y-32, x+w, y-8),
                (x+w*.72, y+3, x+w*.35, y+10, x, y), order=-47)
    contour(scene, 'distant-ridge', 'c2bba4', (-1700, 830), (-90, 583, 88, 590, 452, 741),
            (659, 805, 709, 635, 1090, 724), (4000, 810), (4000, 1000), (-1700, 1000), order=-45)
    contour(scene, 'distant-gardens', 'a2aa97', (-1700, 805), (-130, 819, -51, 668, 214, 744),
            (381, 785, 480, 816, 672, 788), (1700, 829), (1700, 1000), (-1700, 1000), order=-44)
    for i, (x, y, w, h) in enumerate(((-190, 690, 217, 290), (44, 760, 127, 220),
                                      (202, 697, 170, 283), (397, 788, 117, 192))):
        contour(scene, f'distant-house-roof-{i}', '818d87', (x-13, y+8), (x+w*.48, y-45),
                (x+w+13, y+8), order=-43)
        _block(scene, f'distant-house-{i}', x, y+8, w, h, 'aab2a1', -42)
        for column in (.23, .53, .76):
            _block(scene, f'distant-light-{i}-{int(column*100)}', x+w*column, y+46,
                   w*.09, 27, 'd3c1a0', -41)
    _block(scene, 'facade-side', 603, 335, 235, 645, '305358', -36)
    contour(scene, 'side-roof', '30434a', (551, 349), (738, 192), (905, 155), (844, 345), order=-34)
    _block(scene, 'facade-main', 813, 209, 2800, 771, '3c736e', -35)
    _block(scene, 'facade-light', 838, 238, 2800, 546, '4a8178', -34)
    _block(scene, 'facade-skirt-shadow', 813, 827, 2800, 153, '315954', -33)
    for i, y in enumerate((307, 361, 415, 469, 523, 577, 631, 685, 739, 793, 858, 913, 958)):
        _block(scene, f'facade-board-{i}', 818, y, 2800, 2, '34655f', -32)
    _block(scene, 'front-roof-shadow', 785, 229, 2860, 40, '294f51', -30)
    _block(scene, 'front-roof', 780, 179, 2865, 56, '304752', -29)
    _block(scene, 'front-roof-trim', 776, 179, 2865, 8, '88a293', -28)
    _block(scene, 'facade-corner-post', 810, 234, 24, 746, '729588', -26)
    _window(scene, 'front-window-small', 881, 375, 214, 219)
    _window(scene, 'front-window-main', 1615, 355, 397, 260)
    _block(scene, 'front-window-base', 1604, 648, 418, 13, '2c5554', -20)
    _block(scene, 'door-recess', 1198, 244, 328, 736, '25444c', -24)
    _block(scene, 'door-lit-interior', 1235, 270, 260, 710, 'be8961', -23)
    _block(scene, 'door-inner-side', 1409, 269, 86, 711, '6c6056', -22)
    _block(scene, 'door-inner-lintel', 1235, 270, 260, 31, '815e52', -22)
    _block(scene, 'door-header', 1196, 242, 336, 26, '789287', -21)
    _block(scene, 'door-left-jamb', 1207, 267, 28, 713, '7a907f', -20)
    _block(scene, 'door-right-jamb', 1495, 267, 25, 713, '8c9c87', -20)
    _floor(scene, False)
    contour(scene, 'lit-threshold', 'c48f6250', (1238, 980), (1494, 980), (1576, 1032), (1302, 1032), order=-12)
    _block(scene, 'doorstep', 1187, 976, 352, 6, 'a59173', -11)
    door = DOOR.instantiate(scene, 'front-door', at=HINGE, order=-10)
    scene.set_fill(door.node_id('leaf'), rgba('345764'))
    scene.set_fill(door.node_id('handle'), rgba('efd081'))
    for i, y in enumerate((-673, -385)):
        _block(scene, f'leaf-panel-{i}', 27, y, 205, 259, '456d70', 1, parent=door.root_id, edge='263f4f')
        _block(scene, f'leaf-panel-light-{i}', 35, y+9, 4, 241, '66918a', 2, parent=door.root_id)
    for i, y in enumerate((-651, -124)):
        _block(scene, f'leaf-hinge-{i}', 0, y, 18, 35, 'b69b71', 3, parent=door.root_id, edge='314b56')
    scene._nodes[door.node_id('handle')]['order'] = 4
    _block(scene, 'lamp-stem', 1549, 334, 49, 9, '263e44', -18)
    contour(scene, 'lamp-bezel', '2a4249', (1550, 347), (1586, 347), (1578, 389), (1557, 389), order=-18)
    _block(scene, 'lamp-glass', 1558, 350, 20, 27, 'f2ba6f', -17)
    for i, x in enumerate((530, 1962, 2030)):
        _block(scene, f'planter-{i}', x-46, 910, 92, 70, 'a17a61', -11, edge='526459')
        for j, dx in enumerate((-49, -21, 4, 33)):
            contour(scene, f'planter-{i}-shoot-{j}', ('426755', '537860')[j % 2],
                    (x+dx*.15, 918), (x+dx*1.1, 871-j*6, x+dx-19, 830+j*10, x+dx, 831+j*7),
                    (x+dx+34, 862+j*2, x+dx*.58, 898, x+dx*.15, 918), order=-10)
    return door


def interior(scene):
    """Reverse angle: threshold at left, shelves and work light at right."""
    _block(scene, 'plaster-wall', -1700, -500, 5700, 1500, '8d746b', -50)
    _block(scene, 'interior-light-wall', 540, 165, 2400, 696, 'ab8c76', -49)
    _block(scene, 'interior-plinth', -1700, 826, 5700, 159, '655960', -45)
    _block(scene, 'interior-baseboard', -1700, 946, 5700, 34, '504c56', -44)
    for i, y in enumerate((854, 884, 914)):
        _block(scene, f'interior-plinth-course-{i}', -1700, y, 5700, 2, '81716b', -43)
    for i, x in enumerate((588, 1038, 1552, 2182, 2684)):
        _block(scene, f'rafter-{i}', x, -380, 23, 1206, '695860', -47)
        _block(scene, f'rafter-highlight-{i}', x+3, -380, 4, 1206, 'ae8e75', -46)
    _block(scene, 'ceiling-beam', -1700, 131, 5700, 44, '554b59', -44)
    _block(scene, 'ceiling-beam-edge', -1700, 167, 5700, 8, '896d64', -43)
    _block(scene, 'interior-opening-frame', 641, 243, 306, 737, '4a5355', -42)
    _block(scene, 'interior-opening-sky', 668, 278, 253, 702, 'ead7ad', -41)
    contour(scene, 'outside-through-threshold', '909c88', (668, 784), (767, 746, 840, 854, 921, 808),
            (921, 980), (668, 980), order=-40)
    _block(scene, 'interior-entry-jamb', 887, 278, 34, 702, '458077', -39)
    _window(scene, 'interior-window', 1134, 283, 322, 220)
    _floor(scene, True)
    contour(scene, 'threshold-light', 'dba66a35', (667, 980), (904, 980), (1132, 1080), (693, 1080), order=-12)
    _block(scene, 'tool-board', 1699, 373, 351, 273, '596468', -28, edge='524a55')
    for i, x in enumerate(range(1722, 2032, 28)):
        for j, y in enumerate(range(395, 627, 27)):
            oval(scene, f'peg-{i}-{j}', x, y, 2.2, 2.2, '7d8580', order=-27)
    for i, (x, y, h, color) in enumerate(((1761, 433, 143, 'c6a07a'), (1812, 407, 150, 'c0b2a4'),
                                           (1887, 470, 110, 'cf9568'), (1974, 424, 171, 'b8a790'))):
        _block(scene, f'tool-{i}-handle', x-6, y+20, 12, h-20, color, -26, edge='485456')
        contour(scene, f'tool-{i}-head', color, (x-25, y+4), (x-16, y-15),
                (x+22, y-10), (x+25, y+7), (x+6, y+16), (x-10, y+16), order=-25)
    _block(scene, 'interior-shelf', 1672, 658, 436, 18, '725a59', -23)
    PropDefinition('table', width=440, height=234).instantiate(scene, 'interior-bench', at=(1877, FLOOR), order=-4)
    _block(scene, 'interior-bench-shelf', 1696, 897, 359, 15, '76625a', -3)
    for i, (x, w, h, color) in enumerate(((1687, 59, 33, 'bd906b'), (1782, 37, 57, '71988a'),
                                           (1834, 86, 48, 'bca17a'), (2029, 49, 66, '648b84'))):
        _block(scene, f'bench-stock-{i}', x, 746-h, w, h, color, -5, edge='665650')
    _block(scene, 'lamp-cord', 1942, -380, 5, 677, '413e49', -21)
    contour(scene, 'bench-light-pool', 'ecad6b25', (1904, 311), (1983, 311), (2131, 747), (1744, 747), order=-22)
    contour(scene, 'bench-lamp-shade', '3f6160', (1910, 283), (1967, 283), (1995, 316), (1884, 316), order=-20)
    oval(scene, 'bench-lamp-light', 1940, 316, 53, 6, 'ffd089', order=-19)
    for i, (x, y, w, h) in enumerate(((2204, 806, 115, 174), (2325, 844, 95, 136), (2230, 721, 84, 85))):
        _block(scene, f'stock-crate-{i}', x, y, w, h, '99735f', -10, edge='5c5054')
        _block(scene, f'stock-crate-trim-{i}', x, y+h*.24, w, 8, 'b28a6b', -9)
