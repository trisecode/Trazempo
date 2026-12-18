"""Draw Después de la lluvia as an editable, twelve-second Trazempo project."""

import argparse
from math import cos, radians, sin
from pathlib import Path

from cartoon import contour, leaf, oval, rgba, track
from trazempo.graph import GraphError, SceneGraph, ellipse, path, rect, stroke

WIDTH, HEIGHT = 1920, 1080
IMPACT = 7.42
INK, HAIR, LIT_HAIR = "57373f", "673e42", "ac6c5a"
SKIN, SHADE, LIGHT = "f3bda1", "cf8584", "ffddba"
HEAD_PIVOT, LIPS = (941, 585), (1105, 508)
HEAD_TURN = ((0, -2), (1.33, -1), (2.42, 4), (3.12, 5), (4.30, -2),
             (6.38, -4), (7.32, -2), (7.65, 5), (8.95, 3), (10.7, -1), (12, -2))
HEAD_DIP = ((0, 0), (1.84, 0), (2.65, 5), (3.36, 5), (4.46, 0), (6.53, -4), (7.29, -2),
            (7.73, 6), (8.78, 3), (12, 0))
CUP_REST, CUP_RIM, CUP_WRIST = (1260, 746), (-65, 1), (-77, 66)
UPPER_ARM, FOREARM = 176, 253


def line(scene, name, color, width, start, *segments, **layer):
    return contour(scene, name, None, start, *segments, edge=(color, width), **layer)


def box(scene, name, x, y, w, h, color, **layer):
    return scene.shape(name, rect((x, y), (w, h), fill=rgba(color)), **layer)


def landscape(scene):
    box(scene, "morning-sky", 0, 0, WIDTH, HEIGHT, "c7dfd3", order=-60)
    oval(scene, "sun-wash", 1530, 146, 660, 332, "f9e5b76b", order=-59)
    oval(scene, "hazy-sun", 1578, 129, 95, 87, "fff0c497", order=-58)
    clouds = scene.group("clouds", order=-57)
    for i, (x, y, w, color) in enumerate(((72, 243, 576, "e4eee1"), (692, 186, 554, "f4efda"),
                                           (1405, 247, 487, "f8ecd2"), (1000, 300, 738, "eff2dc"))):
        contour(scene, f"cloud-{i}", color, (x, y), (x+w*.20, y-20, x+w*.39, y-16),
                (x+w*.44, y-43, x+w*.52, y-41, x+w*.59, y-23),
                (x+w*.64, y-31, x+w*.74, y-14, x+w*.79, y-11), (x+w, y+2, x+w*.98, y+9),
                (x+w*.36, y+22, x+w*.24, y+4, x, y), parent=clouds, order=i)
    track(scene, clouds, "x", (0, -25), (12, 36), curve="linear")
    ridges = (
        ("mountains-far", "93b7b5", 397, ((116, 377), (220, 272), (257, 285), (321, 244), (358, 267),
          (401, 278), (511, 371), (620, 327), (714, 379), (852, 355), (979, 274), (1044, 251),
          (1152, 313), (1193, 307), (1314, 373), (1404, 314), (1455, 323), (1518, 275), (1619, 333), (1960, 428))),
        ("mountains-middle", "77a9a5", 477, ((149, 415), (314, 461), (456, 372), (533, 354), (612, 407),
          (788, 458), (908, 384), (974, 397), (1100, 468), (1230, 413), (1325, 424), (1460, 367),
          (1596, 408), (1725, 379), (1810, 398), (1960, 346))),
        ("mountains-near", "628e89", 528, ((125, 479), (269, 500), (425, 552), (568, 491), (658, 515),
          (770, 575), (981, 547), (1100, 512), (1206, 521), (1366, 484), (1442, 453),
          (1609, 492), (1840, 475), (1960, 417))),
    )
    for i, (name, color, y, points) in enumerate(ridges):
        contour(scene, name, color, (-40, y), *points, (1960, 899), (-40, 899), order=-53+i*3)
        track(scene, name, "x", (0, -3*i), (12, 3*i), curve="linear")
    for i, (x, y, color, points) in enumerate(((321, 244, "bed0c1", ((358, 267), (401, 278), (445, 314), (376, 294), (347, 291))),
            (1044, 251, "bacfc3", ((1152, 313), (1193, 307), (1234, 330), (1139, 330), (1076, 292))),
            (1518, 275, "b9caba", ((1619, 333), (1653, 357), (1568, 330), (1544, 326))),
            (533, 354, "95bcb0", ((612, 407), (659, 419), (588, 428), (561, 416))),
            (1460, 367, "a3beb0", ((1532, 388), (1600, 404), (1510, 408), (1498, 394))))):
        contour(scene, f"wet-scree-{i}", color, (x, y), *points, order=-52 if i < 3 else -49)
    for i, (x, y, w, opacity) in enumerate(((177, 367, 491, "42"), (779, 418, 870, "55"), (93, 495, 1170, "46"),
                                   (1355, 454, 537, "5c"), (30, 576, 920, "64"), (606, 595, 1272, "53"),
                                   (191, 642, 1600, "62"))):
        contour(scene, f"valley-mist-{i}", "eaf2df"+opacity, (x, y),
                (x+w*.28, y-24, x+w*.47, y+12, x+w*.68, y-4), (x+w*.83, y-11, x+w*.93, y-11, x+w, y-12),
                (x+w*.76, y+16, x+w*.34, y+28, x, y), order=-51+min(i, 5)*2)
    contour(scene, "garden-terrace", "82a290", (-30, 659), (247, 593, 376, 765, 669, 715),
            (1014, 647, 1446, 695, 1950, 577), (1950, 1080), (-30, 1080), order=-39)
    contour(scene, "valley-path", "b4bba6", (523, 1080), (517, 873, 543, 751, 719, 695),
            (597, 762, 627, 928, 683, 1080), order=-38)
    for i, (x, y, w) in enumerate(((21, 692, 227), (167, 731, 438), (1351, 685, 469), (1639, 629, 285))):
        contour(scene, f"meadow-wash-{i}", "a9b599", (x, y), (x+w*.31, y-48, x+w*.43, y-33, x+w*.55, y-53),
                (x+w*.67, y-76, x+w*.91, y-51, x+w, y-59), (x+w*.74, y+15, x+w*.31, y+5, x, y), order=-37)


def greenhouse(scene):
    frame = scene.group("greenhouse", order=-22)
    # Light comes through a roof pane; rays cross behind the sitter, not over her face.
    for i, (start, end) in enumerate(((1410, 792), (1490, 931), (1665, 1150))):
        contour(scene, f"sun-shaft-{i}", "fff0bf29", (start, 0), (start+65, 0), (end+293, 888),
                (end, 888), order=-25+i)
    for i, (a, b) in enumerate((((-58, 220), (637, -32)), ((-30, 284), (742, 60)), ((742, 60), (1953, 204)),
                               ((-14, 664), (742, 593)), ((742, 593), (1940, 658)), ((276, -38), (300, 1002)),
                               ((742, -30), (742, 819)), ((1588, -18), (1588, 832)), ((-20, 831), (1950, 797)))):
        line(scene, f"glazing-bar-{i}", "52756a", 20 if i in (2, 6, 7) else 15, a, b, parent=frame)
        line(scene, f"bar-inset-{i}", "7e9780", 5, (a[0]-2, a[1]-1), (b[0]-2, b[1]-1), parent=frame, order=1)
        line(scene, f"lit-bar-edge-{i}", "d6d8abb0", 2.5, (a[0]+4, a[1]-4), (b[0]+4, b[1]-4), parent=frame, order=2)
    contour(scene, "near-window-post", "385e56", (-36, 0), (55, 0), (23, 756), (38, 1080), (-36, 1080), order=-19)
    contour(scene, "inner-cut-of-post", "789784", (40, 0), (55, 0), (23, 756), (38, 1080), (21, 1080), (10, 756), order=-18)
    for i, (x, y) in enumerate(((742, 60), (742, 595), (1588, 160), (1588, 639), (290, 639))):
        oval(scene, f"brass-bolt-{i}", x, y, 4.4, 4.5, "b9b28a", parent=frame, order=4)
    for i, (x, y, w, h) in enumerate(((344, 244, 310, 60), (906, 205, 481, 84), (1625, 251, 135, 25),
                                      (912, 243, 449, 79), (342, 272, 155, 30))):
        contour(scene, f"glass-reflection-{i}", "faf6dc59", (x, y), (x+w, y-h), (x+w-10, y-h+11),
                (x, y+11), parent=frame, order=2)
    for i, (x, y, size) in enumerate(((335, 286, 6), (354, 306, 3), (548, 245, 4), (563, 240, 2),
                                      (914, 267, 4), (1347, 176, 6), (1713, 256, 4), (1790, 239, 6))):
        oval(scene, f"bead-on-glass-{i}", x, y, size, 1.6*size, "66988c8a", parent=frame, order=3)
        oval(scene, f"bead-glint-{i}", x-1.1, y-2, size*.38, size*.54, "fff9d6df", parent=frame, order=4)


def spray(scene, name, x, y, dx, dy, size, order, colors, phase, blooms=False):
    """One independently hinged stem, with alternating blades and lit veins."""
    stem = scene.group(name, order=order, pivot=(x, y))
    track(scene, stem, "rotation", (0, -2), (1.62+phase, 2.5), (3.24+phase, -1), (5.89+phase, 0),
          (6.58+phase, -9+3*phase), (7.09+phase, 4), (8.25+phase, -1.9), (10+phase, 2), (12, -1))
    line(scene, f"{name}-stem", colors[0], size*.046, (x, y), (x+dx*.16, y+dy*.62, x+dx, y+dy), parent=stem)
    for i, t in enumerate((.25, .37, .49, .61, .72, .83, .94)):
        a, b = x+dx*(.32*t+.68*t*t), y+dy*(1.24*t-.24*t*t)
        s = size*(1.13-.54*t)
        side = -1 if i % 2 else 1
        u, v = s*(.17*dx-size*.44*side)/size, s*(.18*dy+size*.31*side)/size
        leaf(scene, f"{name}-blade-{i}", a, b, u, v, colors[1+i%3], parent=stem, order=1)
        line(scene, f"{name}-vein-{i}", colors[4], max(1.1, size*.011), (a, b),
             (a+u*.46+v*.07, b+v*.5, a+u*.83, b+v*.83), parent=stem, order=2)
        if blooms and i % 2 == 0:
            for j, (ox, oy, hue) in enumerate(((-.17, -.1, "dbaa9c"), (.14, -.14, "efc5aa"), (.02, .08, "f3d1b1"))):
                oval(scene, f"{name}-petal-{i}-{j}", a+u+ox*s, b+v+oy*s, s*.12, s*.088, hue, parent=stem, order=3)


def plants(scene):
    sage = ("4f7970", "7ca48b", "a1b48d", "678d78", "d2d097af")
    fern = ("416c62", "548875", "779e7d", "3c7067", "b7b985ac")
    shadow = ("2d5d55", "447e6c", "669778", "356d63", "aeb889a6")
    honey = ("637957", "a7ad71", "d1c785", "7d9b73", "eedda0c2")
    for data in (("sill-fern", 36, 935, 423, -390, 160, -17, sage, .13, True),
                 ("sill-daisies", 523, 944, -257, -430, 123, -16, sage, .54, True),
                 ("right-fern", 1788, 931, -233, -524, 159, -17, sage, .21, False),
                 ("right-verbena", 1811, 932, 174, -452, 136, -16, honey, .62, True),
                 ("left-hanging", 8, -15, 578, 213, 186, -14, fern, .47, False),
                 ("roof-trailing", 1314, -79, -68, 304, 124, -13, honey, .07, False),
                 ("roof-sibling", 1400, -35, -205, 175, 124, -14, fern, .32, False),
                 ("near-left", -89, 1090, 551, -360, 277, 30, shadow, .30, False),
                 ("near-left-flowers", 170, 1171, -221, -447, 173, 31, fern, .6, True),
                 ("near-right", 1965, 1112, -497, -249, 253, 34, shadow, .53, False),
                 ("near-right-gold", 1985, 1089, -180, -429, 169, 33, honey, .16, True)):
        spray(scene, *data)
    for i, (x, y, w, color) in enumerate(((105, 821, 117, "ad807a"), (405, 842, 103, "c29b83"), (1730, 795, 124, "bd917b"))):
        contour(scene, f"terracotta-{i}", color, (x-w*.5, y), (x+w*.5, y), (x+w*.43, y+56, x+w*.31, y+82),
                (x, y+96, x-w*.31, y+82), (x-w*.45, y+65, x-w*.5, y), edge=("805e57", 2.5), order=-18)
        oval(scene, f"pot-lip-{i}", x, y, w*.52, 14, "c39c83", order=-18)
        oval(scene, f"pot-soil-{i}", x, y, w*.43, 8, "69735d", order=-18)
    for i, (x, y, u, v, color) in enumerate(((13, 994, 255, -102, "527e6b"), (98, 1035, 262, -65, "62947b"),
            (28, 1025, 48, -213, "3d7268"), (110, 1073, 304, -10, "477d71"), (1869, 1063, -290, -36, "528b73"),
            (1932, 1041, -102, -232, "477b68"), (1902, 1085, -212, -159, "396d63"))):
        blade = scene.group(f"wide-blade-{i}", order=35+i, pivot=(x, y))
        track(scene, blade, "rotation", (0, i-3), (3+i*.18, 2), (6.2+i*.05, 0), (6.91+i*.06, -9+i*.4),
              (7.53+i*.10, 4), (9.1+i*.09, 0), (12, i-3))
        contour(scene, f"split-blade-{i}", color, (x, y), (x+u*.14-v*.4, y+v*.14+u*.4, x+u*.66, y+v*.49, x+u, y+v),
                (x+u*.8+v*.23, y+v*.94-u*.24, x+u*.63+v*.23, y+v*.64-u*.24),
                (x+u*.58+v*.13, y+v*.57-u*.13), (x+u*.40+v*.31, y+v*.41-u*.29),
                (x+u*.23+v*.28, y+v*.19-u*.29, x, y), edge=("38675c", 2), parent=blade)
        line(scene, f"split-blade-vein-{i}", "bbca8c9e", 2.4, (x, y), (x+u*.49, y+v*.24, x+u*.87, y+v*.83), parent=blade, order=1)
    leaf(scene, "rain-catching-leaf", 1175, 163, 85, 42, "a3ad72", order=-12)
    line(scene, "rain-catching-leaf-vein", "dfe1a1", 2, (1186, 170), (1214, 180, 1260, 205), order=-11)


def table(scene):
    contour(scene, "table-apron", "74574d", (1006, 841), (1817, 818), (1823, 860), (1003, 936), order=3)
    contour(scene, "cypress-tabletop", "b88d68", (1070, 777), (1740, 759), (1827, 825), (1010, 904),
            (970, 868), edge=("7e6450", 3), order=4)
    contour(scene, "table-patch-of-sun", "e5b782", (1402, 769), (1592, 765), (1740, 832), (1477, 857), order=5)
    for i, (x, y, w) in enumerate(((1101, 806, 618), (1068, 841, 550), (1129, 868, 348), (1510, 848, 238))):
        line(scene, f"cypress-grain-{i}", "8d6a546f", 2, (x, y), (x+w*.45, y-35, x+w*.68, y-24, x+w, y-35), order=6)
    for i, (x, y, u, v) in enumerate(((1440, 825, 66, -24), (1544, 803, 88, -17), (1631, 816, 80, -15))):
        reflection = leaf(scene, f"gold-dapple-{i}", x, y, u, v, "ffe0a674", order=6)
        track(scene, reflection, "x", (0, 0), (5.7+i*.2, 2), (6.78+i*.2, -22), (8.23+i*.2, 4), (12, 0))
    line(scene, "lit-table-edge", "e7bb8e", 2.5, (1075, 891), (1165, 883), (1418, 859), order=6)
    oval(scene, "saucer-shadow", 1288, 820, 115, 20, "76574c75", order=7)
    oval(scene, "saucer-rim", 1266, 815, 113, 21, "8c6672", order=8)
    oval(scene, "saucer-glaze", 1266, 811, 111, 18, "f2caba", order=9)
    oval(scene, "saucer-well", 1258, 811, 62, 10, "c3908d", order=10)


def portrait(scene):
    sitter = scene.group("tea-drinker", order=12)

    def fill(name, color, start, *segments, edge=None, order=0, parent=sitter):
        return contour(scene, name, color, start, *segments, edge=edge, parent=parent, order=order)

    fill("cardigan", "c68068", (607, 1080), (649, 924, 683, 735, 737, 663),
         (784, 605, 840, 581, 919, 602), (973, 618, 997, 699, 1012, 785),
         (1009, 921, 1027, 1015, 1053, 1080), edge=(INK, 4))
    fill("cardigan-lit-plane", "e6a281", (649, 1029), (682, 840, 730, 672, 813, 633),
         (858, 608, 897, 619, 915, 647), (842, 646, 800, 706, 780, 792), (753, 843, 710, 922, 649, 1029), order=1)
    fill("linen-blouse", "efdfc0", (876, 625), (916, 601, 957, 642, 969, 677), (983, 710, 980, 756, 991, 813),
         (949, 778, 940, 717, 913, 689), (878, 653, 876, 625), edge=("875b55", 3), order=2)
    fill("lapel", "f3bd91", (829, 638), (861, 601, 892, 601, 922, 617), (885, 630, 873, 649, 879, 675),
         (891, 711, 927, 747, 941, 801), (898, 770, 854, 717, 829, 638), edge=("a3695c", 2.3), order=3)
    for i, (x, y, a, b) in enumerate(((690, 868, 75, -146), (707, 913, 59, -102), (722, 952, 88, -116),
                                      (851, 914, 93, 15), (804, 994, 105, 8), (872, 1043, 134, -24))):
        line(scene, f"cardigan-fold-{i}", "985852", 2.6, (x, y), (x+a*.63, y+b*.3, x+a, y+b), parent=sitter, order=3)
    for i, (x, y) in enumerate(((927, 739), (945, 788), (963, 855), (967, 916), (974, 981))):
        oval(scene, f"cardigan-button-{i}", x, y, 5.5, 6.5, "a1685b", parent=sitter, order=4)
        oval(scene, f"button-glance-{i}", x-1, y-2, 2, 2.2, "e8b48b", parent=sitter, order=5)
    head = scene.group("profile", parent=sitter, pivot=HEAD_PIVOT, order=4)
    track(scene, head, "rotation", *HEAD_TURN)
    track(scene, head, "y", *HEAD_DIP)
    fill("neck", SKIN, (886, 516), (942, 516, 980, 530, 992, 558), (963, 581, 955, 613, 967, 650),
         (944, 658, 915, 636, 886, 623), (865, 592, 881, 555, 886, 516), edge=(INK, 3.4), parent=head)
    fill("neck-shadow", SHADE, (894, 535), (964, 521, 995, 549), (966, 572, 954, 597, 952, 624),
         (929, 610, 915, 562, 894, 535), parent=head, order=1)
    hair = scene.group("windblown-hair", parent=head, pivot=(865, 476), order=2)
    track(scene, hair, "rotation", (0, -2), (2.3, 2), (4, -1), (6.04, 0), (6.62, 11), (7.34, -4),
          (8.17, 3), (9.32, -1.8), (12, 2))
    fill("loose-hair-mass", HAIR, (911, 411), (849, 379, 793, 402, 788, 456), (788, 503, 748, 553, 686, 550),
         (708, 567, 733, 570, 764, 555), (751, 575, 725, 590, 688, 596), (773, 621, 850, 580, 861, 552),
         (864, 579, 832, 611), (905, 588, 934, 537, 935, 479), edge=(INK, 4), parent=hair)
    fill("ponytail-cel-light", LIT_HAIR, (825, 456), (813, 495, 790, 551, 744, 573), (793, 569, 843, 517, 852, 481),
         (846, 466, 840, 460, 825, 456), parent=hair, order=1)
    for i, (x, y) in enumerate(((789, 485), (787, 505), (805, 511))):
        line(scene, f"loose-strand-{i}", "b67a647f", 2, (x, y), (x-35, y+44, x-66, y+58, x-97, y+49), parent=hair, order=2)
    scarf = scene.group("loose-fabric", parent=head, pivot=(845, 482), order=3)
    track(scene, scarf, "rotation", (0, -5), (1.96, 1), (4.12, -7), (6.12, -4), (6.79, 20), (7.23, -12), (7.94, 5), (9.33, -6), (12, 1))
    fill("ribbon-tails", "c95e62", (851, 477), (797, 467, 761, 507, 704, 491), (723, 514, 756, 514, 777, 510),
         (754, 522, 733, 541, 710, 539), (756, 551, 793, 508, 851, 495), edge=("8c4955", 2.3), parent=scarf)
    line(scene, "ribbon-sun-edge", "e79a86", 2.3, (715, 497), (771, 510, 788, 479, 840, 484), parent=scarf, order=1)
    fill("face-profile-silhouette", SKIN, (853, 381), (886, 334, 974, 318, 1028, 355),
         (1063, 377, 1073, 403, 1081, 431), (1089, 452, 1099, 465, 1121, 473), (1136, 481, 1122, 488, 1109, 490),
         (1103, 492, 1102, 497, 1106, 502), (1115, 510, 1100, 513, 1098, 520), (1103, 530, 1094, 549, 1085, 558),
         (1073, 573, 1048, 577, 1024, 575), (980, 576, 947, 553, 921, 529), (877, 507, 844, 456, 853, 381),
         edge=(INK, 3.7), parent=head, order=4)
    fill("face-cel-shadow", "d9938d", (877, 398), (897, 395, 917, 401, 940, 405),
         (934, 452, 950, 493, 986, 521), (1009, 545, 1057, 563, 1087, 550),
         (1062, 581, 999, 568, 963, 548), (918, 520, 883, 478, 877, 398), parent=head, order=5)
    fill("nose-light", LIGHT, (1081, 447), (1092, 467, 1108, 471, 1119, 477), (1105, 478, 1092, 468, 1081, 447), parent=head, order=6)
    oval(scene, "cheek-warmth", 1051, 489, 24, 10, "e9998baf", parent=head, order=6)
    for i, (x, y) in enumerate(((1040, 479), (1049, 482), (1058, 480), (1066, 484))):
        oval(scene, f"cheek-freckle-{i}", x, y, 1.7, 1.3, "b7766f", parent=head, order=7)
    oval(scene, "ear-shell", 937, 477, 22, 29, "e9aa98", parent=head, order=7)
    line(scene, "ear-fold", "ac686c", 2.4, (925, 481), (924, 455, 946, 453), (954, 470, 939, 477, 938, 488), parent=head, order=8)
    oval(scene, "earring-pin", 929, 500, 5, 6, "f5cf8d", parent=head, order=11)
    leaf(scene, "earring-petal", 929, 504, 0, 28, "e9bf87", parent=head, order=11)
    fill("auburn-crown", HAIR, (831, 473), (805, 447, 813, 390, 845, 351), (878, 309, 928, 302, 973, 315),
         (1020, 305, 1066, 347, 1081, 388), (1068, 381, 1056, 373, 1048, 369),
         (1056, 394, 1046, 414, 1034, 428), (1041, 401, 1032, 389, 1020, 380),
         (991, 424, 967, 407, 940, 439), (911, 464, 902, 506, 911, 532),
         (887, 518, 870, 495, 869, 467), (857, 486, 845, 485, 831, 473), edge=(INK, 4), parent=head, order=9)
    fill("crown-copper-cel", LIT_HAIR, (839, 399), (877, 329, 956, 309, 1002, 332), (1030, 337, 1049, 351, 1058, 367),
         (1035, 354, 1005, 354, 989, 354), (925, 339, 881, 372, 839, 399), parent=head, order=10)
    fill("sideburn-warm-plane", "885249", (867, 424), (904, 396, 938, 399, 967, 380), (950, 414, 917, 409, 901, 449),
         (897, 462, 895, 481, 899, 497), (880, 483, 875, 452, 867, 424), parent=head, order=10)
    for i, (a, b) in enumerate((((833, 415), (873, 342, 921, 326, 952, 326)), ((828, 390), (855, 334, 889, 324, 915, 321)),
                                ((907, 436), (925, 412, 984, 411, 1014, 378)), ((1011, 337), (1041, 343, 1061, 367, 1067, 380)),
                                ((826, 373), (799, 353, 826, 323, 871, 318)))):
        line(scene, f"crown-strand-{i}", "cb8a68b2", 1.8, a, b, parent=head, order=11)
    eye = scene.group("eye-open", parent=head, order=12, pivot=(1061, 449))
    fill("eye-white", "fff0d8", (1037, 449), (1052, 437, 1069, 434, 1080, 444), (1079, 461, 1061, 466, 1037, 449), parent=eye)
    gaze = scene.group("gaze", parent=eye, order=1)
    oval(scene, "iris", 1069, 449, 7.3, 10.8, "686d60", parent=gaze)
    oval(scene, "pupil", 1072, 447, 4.2, 7.3, "493c46", parent=gaze, order=1)
    oval(scene, "eye-catchlight", 1068.5, 444, 3, 3.4, "fff2db", parent=gaze, order=2)
    track(scene, gaze, "y", (0, 2), (5.95, 0), (6.72, -3), (7.39, 1), (7.6, 2.6), (11, .5), (12, 0))
    line(scene, "upper-lashes", INK, 3.4, (1037, 450), (1054, 436, 1069, 435, 1079, 443), (1081, 446, 1085, 440), parent=eye, order=3)
    line(scene, "lower-lash", "aa6e68", 1.6, (1049, 457), (1067, 465, 1077, 453), parent=eye, order=3)
    lid = line(scene, "eye-closed", INK, 2.8, (1038, 449), (1058, 463, 1081, 445), parent=head, order=12)
    blink = ((0, 1), (1.48, 0), (1.61, 1), (2.57, 0), (3.34, 1), (5.13, 0), (5.24, 1), (9.66, 0), (9.80, 1))
    track(scene, eye, "opacity", *blink, curve="hold")
    track(scene, lid, "opacity", *((t, 1-value) for t, value in blink), curve="hold")
    track(scene, eye, "scale", (0, 1), (7.31, 1), (7.63, 1.18), (8.35, 1.03), (12, 1))
    brow = line(scene, "expressive-brow", "74464b", 3.6, (1038, 429), (1055, 418, 1071, 426), parent=head, order=12)
    track(scene, brow, "y", (0, 1), (6.12, 1), (6.65, -4), (7.37, -1), (7.68, -6), (8.49, 0), (12, 1))
    line(scene, "nostril", "a46b68", 2, (1102, 486), (1107, 482, 1112, 485), parent=head, order=12)
    mouth = line(scene, "quiet-mouth", "a35c61", 2.4, (1079, 511), (1095, 509, 1105, 510), parent=head, order=12)
    smile = line(scene, "small-smile", "9a565d", 2.4, (1075, 507), (1090, 517, 1105, 509), parent=head, order=12)
    track(scene, mouth, "opacity", (0, 1), (8.16, 1), (8.48, 0))
    track(scene, smile, "opacity", (0, 0), (8.16, 0), (8.48, 1))
    return sitter


def ease(t, start, end):
    u = max(0, min(1, (t-start)/(end-start)))
    return u*u*(3-2*u)


def eased_value(t, keys):
    for (start, a), (end, b) in zip(keys, keys[1:]):
        if t <= end:
            return a + (b-a)*ease(t, start, end)
    return keys[-1][1]


def rotate(point, angle):
    x, y = point
    a = radians(angle)
    return x*cos(a)-y*sin(a), x*sin(a)+y*cos(a)


def joint_path(scene, arm, name, color, start, *segments, folded=None, edge=None, order=0):
    """Author one contour in joint coordinates, with an optional tighter fold."""
    def commands(segments):
        result = [{"op": "move_to", "to": start[1:]}]
        for segment in segments:
            op, fields = {1: ("line_to", ("to",)),
                          2: ("quad_to", ("control", "to")),
                          3: ("cubic_to", ("control1", "control2", "to"))}[len(segment)]
            result.append({"op": op, **{field: point[1:] for field, point in zip(fields, segment)}})
        if color:
            result.append({"op": "close"})
        return result

    anchors = (start[0], *(point[0] for segment in segments for point in segment))
    node = scene.shape(name, path(commands(segments), fill=rgba(color) if color else None,
                                 stroke=stroke(rgba(edge[0]), edge[1]) if edge else None),
                       parent=arm, order=order)
    if folded is None:
        scene.set_deform(node, anchors)
    else:
        # The first curve's endpoint gathers toward the elbow as the arm folds.
        bent = ((*segments[0][:-1], folded), *segments[1:])
        scene.set_deform(node, anchors, bend_angles=(67.35, 112), bend_commands=commands(bent))


def sleeve(scene, arm):
    def u(distance, width):
        return "upper", distance, width

    def f(distance, width):
        return "forearm", distance, width

    def cloth(name, color, start, *segments, **style):
        return joint_path(scene, arm, name, color, start, *segments, **style)

    l, r = UPPER_ARM, FOREARM
    start = u(0, -54)
    cloth("sip-sleeve-contour", "cb856e", start,
          (u(33, -54), u(79, -42), u(l-64, -37)),
          (u(l-36, -22), f(42, -31), f(65, -31)),
          (f(116, -31), f(r-45, -22), f(r, -17)),
          (f(r, 17),),
          (f(r-50, 23), f(86, 39), f(33, 38)),
          (f(-19, 39), u(l+21, 44), u(l-38, 44)),
          (u(96, 53), u(42, 65), u(3, 61)),
          (u(-49, 55), u(-47, -37), start))
    cloth("sip-sleeve-shadow", "b47264", u(65, 40),
          (u(121, 35), f(4, 29), f(58, 27)),
          (f(118, 27), f(r-47, 10), f(r-10, 12)),
          (f(r-53, 23), f(84, 37), f(32, 36)),
          (f(-15, 37), u(l+15, 42), u(l-38, 42)),
          (u(107, 48), u(79, 45), u(65, 40)), order=1)
    cloth("sip-shoulder-seam", None, u(-20, 32), (u(-32, 4), u(-31, -46), u(14, -47)),
          (u(44, -48), u(68, -38), u(83, -36)), edge=("a3655a", 2.5), order=2)
    cloth("sip-inner-fold", None, u(l-79, -24), (u(l-33, -17), f(42.47, -14)),
          (f(47, -9), f(63, -4), f(84, -6)), folded=f(30.69, -14), edge=("a6645b", 2.4), order=2)
    cloth("sip-gather", None, u(l-60, -7), (u(l-15, 17), f(39.85, 12)),
          folded=f(32.25, 12), edge=("a6645b", 2.1), order=2)
    cloth("sip-lit-fold", None, f(77, -19), (f(121, -24), f(r-57, -13), f(r-29, -13)),
          edge=("ecad8d", 3.1), order=2)

    # Lay the knit edge over the hand's short skin bridge so it stays tucked.
    cuff = scene.group("sip-cuff", parent=arm, order=15)
    scene.set_socket(cuff, "forearm")
    track(scene, cuff, "x", (0, r))
    contour(scene, "sip-cuff-knit", "f4dcc3", (-22, -20), (-9, -21, 2, -17),
            (5, 0, 2, 16), (-9, 20, -22, 22), (-16, 0, -22, -20),
            edge=("a36b5d", 2.4), parent=cuff)
    for i in range(3):
        at = -17+i*5
        line(scene, f"sip-cuff-weave-{i}", "c8a08a", 1.3, (at, -17), (at+5, 0, at, 17),
             parent=cuff, order=1)


def grip(scene, cup):
    # Keep the fingers in porcelain space. The bridge overlaps the cuff around the
    # solved wrist, so the cup can stay level or tilt independently of the forearm.
    hand = scene.group("sip-grip", parent=cup, pivot=CUP_WRIST, order=7)
    contour(scene, "sip-fingers", SKIN, (-84.12, 55.69),
            (-75.17, 54.75, -73, 48, -66, 38), (-58, 32, -51, 26, -47, 17),
            (-41, 9, -33, 12, -35, 19), (-35, 23, -38, 27, -41, 31),
            (-23, 25, -12, 22, -12, 29), (-11, 34, -29, 42, -35, 46),
            (-21, 41, -13, 42, -14, 47), (-14, 53, -29, 55, -37, 61),
            (-48, 70, -62, 67, -68, 64), (-73, 63, -72.87, 76.63, -81.92, 76.57),
            (-84.12, 55.69), edge=("9b605e", 2.2), parent=hand)
    line(scene, "sip-knuckle", "bd7b73", 1.65, (-42, 47), (-35, 45, -29, 41), parent=hand, order=1)
    line(scene, "sip-nail", LIGHT, 2, (-42, 17), (-39, 15, -38, 17), parent=hand, order=1)
    line(scene, "sip-hand-glance", LIGHT, 2.6, (-67, 46), (-60, 39, -55, 38, -52, 33), parent=hand, order=1)
    return hand


def sip_motion(scene, sitter, shoulder, arm, cup, hand):
    # Keep the retake's sampled acting beats, but key transforms only. The graph
    # solves the sleeve and grip attachments between these times as well.
    poses = []
    for frame in (0, *range(38, 111)):
        t = frame/scene.fps
        lean = ease(t, 1.66, 2.57) - ease(t, 3.45, 4.56)
        gather = ease(t, 1.62, 2.37) - ease(t, 3.62, 4.52)
        body_x, body_y = 6*lean, -3*lean
        shoulder_x, shoulder_y = body_x+4*gather, body_y-7*gather
        angle = eased_value(t, HEAD_TURN)
        lip = rotate((LIPS[0]-HEAD_PIVOT[0], LIPS[1]-HEAD_PIVOT[1]), angle)
        lip_x = lip[0]+HEAD_PIVOT[0]+body_x
        lip_y = lip[1]+HEAD_PIVOT[1]+body_y+eased_value(t, HEAD_DIP)
        tilt = (10*ease(t, 2.18, 2.70) + 4*ease(t, 2.72, 3.12)
                - 3*ease(t, 3.12, 3.29) - 11*ease(t, 3.30, 4.39))
        rim_x, rim_y = rotate(CUP_RIM, tilt)
        # Separate the lift and inward travel so the rim approaches from below.
        inward = ease(t, 1.95, 2.69) - ease(t, 3.24, 4.30)
        lift = ease(t, 1.84, 2.69) - ease(t, 3.25, 4.42)
        x = CUP_REST[0] + (lip_x-rim_x-CUP_REST[0])*inward
        y = CUP_REST[1] + (lip_y-rim_y-CUP_REST[1])*lift
        wx, wy = rotate(CUP_WRIST, tilt)
        squeeze = ease(t, 1.56, 1.93) - .42*ease(t, 2.69, 3.09) - .58*ease(t, 4.16, 4.54)
        poses.append((t, body_x, body_y, shoulder_x, shoulder_y,
                      x+wx-shoulder_x, y+wy-shoulder_y, -wx, -wy, tilt, 1-.04*squeeze))

    channels = ((sitter, "x"), (sitter, "y"), (shoulder, "x"), (shoulder, "y"),
                (arm, "x"), (arm, "y"), (cup, "x"), (cup, "y"), (cup, "rotation"), (hand, "scale"))
    for i, (node, channel) in enumerate(channels, start=1):
        track(scene, node, channel, *((p[0], p[i]) for p in poses), curve="linear")


def tea(scene, sitter):
    # Retain the existing transform IDs; only the new wrist target restricts channels.
    shoulder = scene.group("sipping-sleeve", order=13)
    arm = scene.arm("sip-wrist-target", shoulder=(847, 684), lengths=(UPPER_ARM, FOREARM),
                    bend="clockwise", parent=shoulder)
    sleeve(scene, arm)
    cup = scene.group("tea-cup", parent=arm, order=14)
    scene.set_socket(cup, "wrist")
    sip_motion(scene, sitter, shoulder, arm, cup, grip(scene, cup))
    line(scene, "handle-dark", "9f6571", 13, (50, 18), (110, -5, 103, 48, 53, 51), parent=cup, order=-1)
    line(scene, "handle-enamel", "efb6a9", 6, (53, 16), (105, 0, 98, 42, 62, 47), parent=cup, order=-1)
    contour(scene, "palm-support", SKIN, (-78, 44), (-73, 36, -61, 29, -52, 35),
            (-35, 43, -34, 54, -9, 55), (19, 54, 35, 51, 41, 57), (48, 64, 34, 71, 19, 72),
            (-16, 81, -40, 72, -64, 67), (-76, 64, -85, 54, -78, 44), edge=("9b605e", 2.6), parent=cup)
    contour(scene, "porcelain-bowl", "df9d9b", (-64, 0), (65, 0), (64, 40, 45, 63, 16, 65),
            (-39, 73, -60, 47, -64, 0), edge=("926170", 3), parent=cup, order=1)
    contour(scene, "enamel-sunlit-plane", "f3b8a5", (-49, 12), (-37, 15, -22, 17, -10, 17),
            (-9, 34, 0, 57, 20, 61), (-18, 64, -42, 51, -49, 12), parent=cup, order=2)
    line(scene, "porcelain-band", "f5c6af", 2.5, (-52, 33), (-27, 47, 26, 49, 50, 34), parent=cup, order=3)
    oval(scene, "porcelain-lip", 0, 0, 65, 20, "f8d5b4", parent=cup, order=4)
    oval(scene, "amber-tea", 0, 1, 56, 14, "ab6851", parent=cup, order=5)
    line(scene, "tea-sky-reflection", "eaa477", 2.5, (-46, 3), (-34, 11, -9, 13, 13, 10), parent=cup, order=6)
    for i, color in enumerate(("fff3d4b9", "ffe7c88f", "fff1db7c")):
        steam = contour(scene, f"steam-{i}", color, (-18+i*18, -12), (-60+i*29, -51, 39+i*18, -67, 7+i*21, -110),
                        (-36+i*21, -141, 13+i*26, -162, 38+i*24, -177), (5+i*26, -147, -13+i*21, -140, 15+i*21, -110),
                        (63+i*18, -60, -37+i*24, -47, -18+i*18, -12), parent=cup, order=10+i)
        track(scene, steam, "x", (0, -3*i), (3, 1), (5.95, -7), (6.86, -47+9*i), (7.73, -19), (12, 8*i))
        track(scene, steam, "opacity", *((t, .92 if j % 2 else .22) for j, t in enumerate((0, 1.34+i*.12, 2.7+i*.15,
              4.79+i*.16, 6.72+i*.13, 8.57+i*.17, 10+i*.22, 12))))
    return cup


def rain(scene, cup):
    drop = scene.group("roof-droplet", order=21)
    contour(scene, "water-body", "d8f5dfd9", (0, -14), (4, -6, 10, 0, 9, 5), (8, 17, -12, 17, -11, 4),
            (-11, -1, -4, -6, 0, -14), edge=("739e99", 1.6), parent=drop)
    oval(scene, "water-caustic", -4, 3, 2.7, 5, "fff9df", parent=drop, order=1)
    track(scene, drop, "x", (0, 1252), (5.76, 1256), (6.85, 1260), (IMPACT, 1260))
    track(scene, drop, "y", (0, 209), (5.8, 213), (6.77, 222), (6.92, 244), (7.16, 393), (7.3, 583), (IMPACT, 746), curve="linear")
    track(scene, drop, "scale", (0, .32), (5.8, .77), (6.78, 1.15), (7.29, .9), (IMPACT, .65))
    track(scene, drop, "opacity", (0, 1), (IMPACT-.024, 1), (IMPACT, 0))
    for i in range(2):
        t = IMPACT+i*.13
        name = "tea-ripple" if not i else "tea-ripple-echo"
        ring = scene.shape(name, ellipse((-50, -11), (100, 22), stroke=stroke(rgba("ffd5a1"), 2.8)), parent=cup, order=12)
        track(scene, ring, "scale", (0, .05), (t, .09), (t+.51, 1), curve="ease_out")
        scene.set_keyframes(ring, "opacity", [(0, 0, "hold"), (t, 1, "linear"), (t+.10, .88, "linear"), (t+.64, 0, "linear")])
    for i, (u, v) in enumerate(((-21, -22), (-10, -32), (12, -25), (24, -11))):
        pin = oval(scene, f"splash-{i}", 0, 0, 2.7, 3.8, "ffe9bb", parent=cup, order=15)
        track(scene, pin, "opacity", (0, 0), (IMPACT-.026, 0), (IMPACT+.024, 1), (IMPACT+.25, 0))
        track(scene, pin, "x", (IMPACT, 0), (IMPACT+.25, u), curve="ease_out")
        track(scene, pin, "y", (IMPACT, 0), (IMPACT+.10, v), (IMPACT+.25, 0))
    for i, (x, y, r) in enumerate(((557, 243, 6), (1249, 208, 6), (1505, 292, 5), (1304, 741, 7), (1670, 559, 4))):
        gleam = contour(scene, f"glint-{i}", "fff5d0", (x, y-2*r), (x+2, y-2, x+r, y), (x+2, y+2, x, y+2*r),
                        (x-2, y+2, x-r, y), (x-2, y-2, x, y-2*r), order=24)
        t = (2.48, 6.64, 5.19, 7.57, 10.03)[i]
        track(scene, gleam, "opacity", (0, 0), (t-.18, 0), (t, .93), (t+.22, 0))
    for i, (x, y, size) in enumerate(((1320, 253, 2.5), (1380, 328, 3), (1280, 560, 2.4), (1430, 463, 2),
                                      (1136, 679, 2), (1308, 246, 1.6), (1471, 304, 2.2), (1211, 608, 2.3))):
        mote = oval(scene, f"sun-mote-{i}", x, y, size, size*.64, "fff1bf", order=22)
        t = 4.6+i*.51
        track(scene, mote, "opacity", (0, 0), (t-1.6, 0), (t, .61), (t+1.6, 0))
        track(scene, mote, "x", (0, 7), (6.1, 0), (7.4, -62-i*5), (12, -97))
        track(scene, mote, "y", (0, 0), (12, -44-i*7), curve="linear")


def build() -> SceneGraph:
    scene = SceneGraph(WIDTH, HEIGHT, duration=12, fps=24)
    landscape(scene)
    greenhouse(scene)
    plants(scene)
    table(scene)
    sitter = portrait(scene)
    rain(scene, tea(scene, sitter))
    return scene


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new project directory for graph.json")
    parser.add_argument("--validator", required=True, type=Path, help="prebuilt validate_graph executable")
    args = parser.parse_args()
    try:
        build().save(args.output, validator=args.validator)
    except (GraphError, OSError, ValueError) as error:
        parser.exit(1, f"error: {error}\n")
    print("Saved graph.json.")


if __name__ == "__main__":
    main()
