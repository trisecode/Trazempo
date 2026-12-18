"""Author El último compás, a silent 120 BPM rubber-hose short, as an editable v3 graph."""

import argparse
from math import cos, radians, sin
from pathlib import Path
from random import Random

from trazempo.graph import GraphError, SceneGraph, path, rect, stroke

if __package__:
    from .cartoon import contour, oval, rgba, track
else:
    from cartoon import contour, oval, rgba, track

WIDTH, HEIGHT, FPS, SECONDS = 1920, 1080, 24, 10
FRAMES = FPS * SECONDS
INK, PAPER, ASH = "171717", "eeeeee", "333333"
MOTION_DIGITS = {"x": 2, "y": 2, "rotation": 2, "scale": 5}


def pen(scene, name, start, *segments, color=INK, width=4, **layer):
    return contour(scene, name, None, start, *segments, edge=(color, width), **layer)


def cut(scene, name, fill, start, *segments, width=6, **layer):
    return contour(scene, name, fill, start, *segments, edge=(INK, width), **layer)


def stage(scene):
    back = scene.group("proscenium", order=-20)
    scene.shape("painted-backdrop", rect((0, 0), (WIDTH, HEIGHT), fill=rgba("515151")), parent=back)
    for i in range(18):
        shade = f"{88 + 4*i:02x}" * 3
        oval(scene, f"limelight-wash-{i}", 964, 557, 815 - 16*i, 482 - 9*i, shade, parent=back, order=1 + i)
    for i, x in enumerate((380, 486, 598, 719, 843, 962, 1089, 1210, 1326, 1435, 1534)):
        pen(scene, f"cyclorama-seam-{i}", (x, 160), (x - 7, 490, x + 6, 747),
            color="16161622", width=3, parent=back, order=19)
    contour(scene, "raked-floor", "777777", (0, 784), (490, 755, 1430, 755, 1920, 784),
            (1920, 1080), (0, 1080), parent=back, order=20)
    for i, y in enumerate((772, 794, 833, 888, 951)):
        pen(scene, f"floor-plank-{i}", (0, y + 11), (535, y - 10, 1434, y - 10, 1920, y + 11),
            color="434343", width=3, parent=back, order=21)
    for row, (top, bottom, count, spacing) in enumerate(((777, 795, 10, 190), (795, 834, 8, 230),
                                                         (834, 889, 7, 272), (889, 952, 6, 332))):
        for i in range(count):
            x = 960 + (i - (count - 1)/2 + (row % 2)*.36)*spacing
            pen(scene, f"plank-joint-{row}-{i}", (x, top - 3), (960 + (x - 960)*1.15, bottom - 5),
                color="4e4e4e", width=3, parent=back, order=22)
    apron = scene.group("foreground-arch", order=12)
    contour(scene, "stage-lip", ASH, (0, 1004), (565, 967, 1355, 967, 1920, 1004),
            (1920, 1080), (0, 1080), parent=apron)
    pen(scene, "apron-molding", (0, 1036), (560, 998, 1370, 998, 1920, 1036),
        color="6a6a6a", width=9, parent=apron, order=1)
    for i in range(11):
        x = 260 + 140*i
        y = 986 + 19*((x - 960)/700)**2
        oval(scene, f"footlight-housing-{i}", x, y, 33, 14, INK, parent=apron, order=2)
        contour(scene, f"footlight-{i}", "dedede", (x - 21, y - 2), (x - 19, y - 25, x + 19, y - 25, x + 21, y - 2),
                (x, y + 4, x - 21, y - 2), parent=apron, order=3)
    for side, edge in ((1, 0), (-1, WIDTH)):
        def p(*coords):
            return tuple(edge + side*v if i % 2 == 0 else v for i, v in enumerate(coords))

        tag = "left" if side == 1 else "right"
        cut(scene, f"{tag}-curtain", "484848", p(0, 0), p(388, 0), p(364, 168, 282, 396, 165, 503),
            p(184, 690, 234, 932, 294, 1080), p(0, 1080), parent=apron, order=4)
        for j, shade in enumerate(("222222", "666666", "2a2a2a", "5a5a5a", "242424")):
            x = 28 + 65*j
            hem = 29 + 51*j
            pinch = 22 + 30*j
            contour(scene, f"{tag}-velvet-fold-{j}", shade, p(x, 0), p(x + 49, 0),
                    p(x + 32, 187, pinch + 36, 390, pinch + 14, 505),
                    p(pinch + 51, 717, hem + 14, 973, hem + 37, 1080), p(hem, 1080),
                    p(hem - 31, 886, pinch + 14, 683, pinch, 506), p(x + 24, 290, x - 19, 135, x, 0),
                    parent=apron, order=5)
        pen(scene, f"{tag}-curtain-tie-shadow", p(15, 442), p(92, 497, 132, 502, 174, 479),
            color=INK, width=18, parent=apron, order=6)
        pen(scene, f"{tag}-curtain-cord", p(14, 439), p(89, 490, 134, 499, 172, 475),
            color="a9a9a9", width=8, parent=apron, order=7)
        contour(scene, f"{tag}-tassel", "a0a0a0", p(163, 477), p(163, 525, 183, 564),
                p(165, 591, 142, 566), p(156, 528, 163, 477), edge=(INK, 5), parent=apron, order=7)
    for i, (a, b, depth) in enumerate(((0, 684, 150), (587, 1333, 174), (1236, 1920, 150))):
        cut(scene, f"valance-swag-{i}", "393939", (a, -8), (b, -8), (b - 91, depth, a + 91, depth, a, -8),
            parent=apron, order=8)
        for j, shade in enumerate(("747474", "5d5d5d", "535353")):
            pen(scene, f"valance-braid-{i}-{j}", (a + 29 + 13*j, 8),
                (a + 188, depth - 9 - 25*j, b - 188, depth - 9 - 25*j, b - 29 - 13*j, 8),
                color=shade, width=3 if j else 6, parent=apron, order=9)


def shoe(scene, tag, parent, pivot):
    root = scene.group(tag, parent=parent, pivot=pivot, order=1)
    cut(scene, f"{tag}-leather", INK, (-32, -43), (-25, -58, 6, -56, 14, -37),
        (31, -45, 65, -44, 78, -24), (90, -8, 77, 4, 60, 5), (-42, 5), (-53, -8, -34, -28, -32, -43),
        parent=root)
    contour(scene, f"{tag}-spat", PAPER, (-30, -47), (-17, -53, 6, -53, 10, -43),
            (13, -25, 30, -17), (-15, -14, -35, -20), parent=root, order=1)
    pen(scene, f"{tag}-sole", (-38, -5), (-12, 0, 42, 0, 73, -5), color="a3a3a3", width=5, parent=root, order=2)
    pen(scene, f"{tag}-shine", (37, -34), (59, -40, 70, -24), color="bfbfbf", width=5, parent=root, order=2)
    oval(scene, f"{tag}-button", -12, -36, 4, 4, INK, parent=root, order=2)
    return root


def glove(scene, tag, parent, pivot):
    root = scene.group(tag, parent=parent, pivot=pivot, order=1)
    cut(scene, f"{tag}-cuff", "c5c5c5", (-47, -14), (-19, -20), (-16, 18), (-42, 21),
        (-47, 14, -50, -6, -47, -14), parent=root)
    cut(scene, f"{tag}-palm", PAPER, (-24, -8), (-32, -25, -17, -29, -4, -17),
        (13, -33, 39, -26, 32, -15), (47, -16, 47, 0, 35, 3), (47, 11, 33, 24, 23, 17),
        (17, 31, -19, 27, -24, 15), (-30, 9, -29, 0, -24, -8), parent=root, order=1)
    for i in range(3):
        pen(scene, f"{tag}-knuckle-{i}", (8 + 7*i, -11 + 8*i), (0 + 5*i, -3 + 8*i, -6 + 5*i, -3 + 8*i),
            width=2.5, parent=root, order=2)
    return root


def pie_eye(scene, tag, x, y, scale, head, flip=False):
    lid = scene.group(tag, parent=head, order=5)
    oval(scene, f"{tag}-socket", x, y, 29*scale, 47*scale, INK, parent=lid)
    oval(scene, f"{tag}-white", x + 2, y - 2, 25*scale, 42*scale, PAPER, parent=lid, order=1)
    pupil = scene.group(f"{tag}-gaze", parent=lid, order=2)
    # The white wedge is the missing slice, not a separate highlight painted over a disc.
    d = -1 if flip else 1
    def p(*coords):
        return tuple((x + d*k*scale) if i % 2 == 0 else (y + k*scale) for i, k in enumerate(coords))

    contour(scene, f"{tag}-pie-cut", INK, p(0, 1), p(-15, -17), p(-6, -43, 18, -31, 19, -2),
            p(21, 34, -16, 41, -17, 13), p(-17, 8), parent=pupil)
    return lid, pupil


def player(scene):
    root = scene.group("bandleader", order=2)
    cut(scene, "swallowtail-jacket", INK, (-99, -171), (-66, -204, 59, -208, 96, -158),
        (122, -118, 95, -57, 65, -21), (47, 2, 4, 11, -23, -5), (-70, 26, -131, 21, -145, 6),
        (-125, -12, -116, -49, -121, -84), (-126, -124, -117, -157, -99, -171), parent=root)
    contour(scene, "jacket-rim", "484848", (-98, -159), (-115, -120, -92, -57, -111, -14),
            (-116, -9, -125, -1), (-91, -5, -73, -17), (-65, -56, -108, -127, -98, -159), parent=root, order=1)
    cut(scene, "shirtfront", PAPER, (-48, -180), (29, -187, 76, -160), (52, -91, 18, -64),
        (-3, -87, -30, -121, -48, -180), width=5, parent=root, order=2)
    contour(scene, "bow-tie", INK, (4, -155), (-26, -177, -32, -169), (-36, -149, -22, -137, 7, -149),
            (42, -130, 47, -147, 42, -173), (32, -178, 13, -161, 4, -155), parent=root, order=3)
    oval(scene, "bow-knot", 8, -153, 7, 8, "828282", parent=root, order=4)
    for i in range(3):
        oval(scene, f"pearl-button-{i}", 33 - 6*i, -68 + 16*i, 5, 5, "d5d5d5", parent=root, order=3)
    head = scene.group("terrier-head", parent=root, pivot=(5, -194), order=5)
    ear = scene.group("terrier-ear", parent=head, pivot=(-104, -317))
    cut(scene, "lop-ear", ASH, (-74, -334), (-121, -350, -159, -307, -158, -259),
        (-182, -181, -122, -179, -103, -223), (-83, -246, -77, -285), parent=ear)
    pen(scene, "ear-sheen", (-127, -303), (-149, -255, -144, -231), color="7c7c7c", width=6, parent=ear, order=1)
    on_frames(scene, ear, "rotation", (0, -4), (8, 19), (12, -17), (20, 23), (25, -10), (34, 13),
              (46, -9), (52, 26), (57, -22), (66, 17), (79, -12), (93, 26), (105, -20),
              # The loose ear catches up after the launch, then overshoots the body on the rebound.
              (129, -13), (140, 6), (146, -19), (150, 51), (155, 35), (162, 25), (168, -33),
              (174, 45), (180, -25), (185, 18), (195, -10), (200, 3), (212, 29), (220, -26),
              (224, 11), (230, -9), (235, 2))
    cut(scene, "terrier-mask", PAPER, (-102, -308), (-92, -387, 26, -401, 77, -338),
        (100, -314, 83, -280, 107, -272), (122, -267, 152, -286, 168, -265),
        (190, -231, 146, -217, 121, -220), (104, -176, 8, -171, -36, -186),
        (-68, -194, -84, -216, -88, -246), (-105, -254, -116, -282, -102, -308), parent=head, order=2)
    cap = scene.group("cap-follow-through", parent=head, pivot=(12, -353), order=6)
    cut(scene, "pageboy-cap", "acacac", (-109, -321), (-128, -387, -67, -421, 4, -412),
        (61, -414, 90, -390, 96, -352), (124, -355, 144, -341, 118, -328),
        (57, -323, 20, -346, -38, -337), (-76, -333, -95, -315, -109, -321), parent=cap)
    pen(scene, "cap-stitching", (-91, -350), (-36, -387, 23, -395, 73, -374), color=PAPER, width=5, parent=cap, order=1)
    pen(scene, "cap-band", (-111, -335), (-51, -362, 30, -364, 96, -349), width=6, parent=cap, order=1)
    on_frames(scene, cap, "rotation", (0, 0), (10, -4), (21, 6), (30, 0), (51, -7), (56, 5),
              (65, 0), (147, -4), (152, 9), (159, -5), (166, 9), (171, -10), (177, 5), (192, 0),
              (210, -6), (219, 8), (224, -4), (231, 0))
    oval(scene, "nose", 148, -252, 29, 17, INK, parent=head, order=6)
    oval(scene, "nose-sheen", 151, -258, 12, 4, "d8d8d8", parent=head, order=7)
    smile = contour(scene, "grin", INK, (18, -243), (43, -220, 92, -220, 124, -235),
                    (105, -184, 57, -186, 30, -209), (23, -218, 18, -243), parent=head, order=4)
    contour(scene, "grin-teeth", PAPER, (27, -234), (49, -220, 93, -218, 115, -229),
            (100, -213, 54, -205, 27, -234), parent=smile, order=1)
    shock = oval(scene, "gasp", 75, -220, 30, 26, INK, parent=head, order=4)
    clench = cut(scene, "gritted-teeth", PAPER, (41, -218), (58, -243, 100, -245, 122, -233),
                 (113, -212, 65, -219, 41, -218), parent=head, order=4)
    pen(scene, "clenched-jaw", (62, -229), (89, -231, 113, -231), width=3, parent=clench, order=1)
    states = ((0, smile), (49, shock), (71, clench), (91, shock), (104, clench), (144, shock),
              (165, clench), (175, shock), (191, smile))
    for mouth in (smile, shock, clench):
        on_frames(scene, mouth, "opacity", *((f, int(state == mouth)) for f, state in states), curve="hold")
    for i, (x, y, s) in enumerate(((-24, -296, 1.05), (43, -298, .99))):
        eye, pupil = pie_eye(scene, f"terrier-eye-{i}", x, y, s, head)
        lid = pen(scene, f"terrier-lid-{i}", (x - 23, y + 3), (x, y - 20, x + 23, y + 3),
                  width=6, parent=head, order=5)
        blink = ((0, 1), (14, 0), (16, 1), (72, 0), (74, 1), (164, 0), (167, 1), (207, 0), (216, 1))
        on_frames(scene, eye, "opacity", *blink, curve="hold")
        on_frames(scene, lid, "opacity", *((f, 1-v) for f, v in blink), curve="hold")
        on_frames(scene, pupil, "x", (0, 1), (7, 6), (18, -5), (24, 5), (40, 1), (46, 8), (91, 7),
                  (141, 4), (148, 8), (189, 3), (195, -7), (205, -6), (218, 7), (231, 2))
        brow = pen(scene, f"terrier-brow-{i}", (x - 22, y - 48), (x - 3, y - 63, x + 21, y - 49),
                   parent=head, order=5)
        on_frames(scene, brow, "y", (0, 0), (44, -1), (50, -10 + 2*i), (60, -7), (73, 6), (92, -8),
                  (106, 6), (141, 4), (147, -10), (159, -5), (165, 7), (174, -6), (189, 0),
                  (199, -6*i), (218, 2), (226, -8*i), (234, 0))
    on_frames(scene, head, "rotation", (0, -6), (5, 5), (9, -8), (15, 3), (20, -12), (25, 4),
              (34, -4), (41, 8), (47, 11), (51, -17), (58, 15), (64, -2), (76, 15), (83, -3),
              (92, 20), (101, 3), (108, 14), (125, 6), (135, -3), (141, 6), (146, -14), (151, -17),
              (155, -6), (162, -4), (165, 14), (170, -12), (174, 13), (180, -14), (188, 5),
              (196, -4), (201, -12), (210, 13), (215, 12), (220, -11), (224, 4), (232, -3), (240, -2))
    return root


def bass(scene):
    root = scene.group("runaway-upright", order=1)
    pen(scene, "endpin", (8, 127), (12, 194), color=INK, width=11, parent=root)
    start = (-24, -159)
    bouts = ((-98, -173, -137, -136, -112, -78), (-89, -30, -101, -23, -131, 2),
             (-176, 40, -160, 129, -99, 151), (-46, 177, 59, 171, 104, 143),
             (164, 111, 166, 35, 123, 1), (87, -28, 91, -40, 107, -67),
             (139, -125, 104, -170, 42, -158), (17, -149, -3, -149, -24, -159))
    cut(scene, "rib-stock", ASH, start, *bouts, parent=root, order=1)
    front = scene.group("soundboard", parent=root, order=2)
    track(scene, front, "x", (0, -13))
    track(scene, front, "y", (0, -9))
    cut(scene, "ivory-binding", "d1d1d1", start, *bouts, width=8, parent=front)
    pen(scene, "dark-purfling", (-112, -119), (-124, -84, -77, -48, -95, -14),
        (-106, 10, -156, 38, -143, 87), (-124, 155, -3, 176, 77, 141), color="707070", width=4, parent=front, order=1)
    for i, x in enumerate((-112, -82, -57, 57, 79, 109)):
        pen(scene, f"soundboard-grain-{i}", (x, 33 - (i % 3)*21), (x - 9, 56, x + 15, 92, x*.83, 122),
            color="adadad", width=2.5, parent=front, order=1)
    for i, x in enumerate((-95, 106)):
        cut(scene, f"f-hole-{i}", INK, (x - 14, 22), (x + 13, -8, x + 14, 28, x + 6, 32),
            (x - 7, 39, x + 7, 60, x - 6, 78), (x - 32, 102, x - 33, 67, x - 20, 68),
            (x - 4, 66, x - 24, 40, x - 14, 22), width=2, parent=root, order=3)
        pen(scene, f"f-hole-notch-{i}", (x - 22, 52), (x + 6, 50), width=4, parent=root, order=3)
    cut(scene, "ebony-fingerboard", ASH, (-131, -386), (-103, -391), (-8, -65), (-5, -35),
        (-44, -28), (-50, -68), parent=root, order=3)
    cut(scene, "carved-scroll", "7c7c7c", (-112, -362), (-138, -367, -167, -410, -145, -433),
        (-126, -457, -88, -456, -81, -425), (-75, -403, -93, -394, -104, -399),
        (-109, -389, -98, -377, -112, -362), parent=root, order=4)
    pen(scene, "scroll-helix", (-137, -412), (-136, -435, -101, -436, -98, -417),
        (-97, -408, -116, -406, -116, -419), width=5, parent=root, order=5)
    for i in range(3):
        y = -392 + 13*i
        pen(scene, f"tuner-stem-{i}", (-120 + 3*i, y), (-141 + 3*i, y + 5), width=5, parent=root, order=5)
        oval(scene, f"tuner-peg-{i}", -142 + 3*i, y + 5, 8, 5, ASH, parent=root, order=6)
    cut(scene, "bridge", "f3f3f3", (-35, 64), (-20, 45, 22, 39, 34, 56), (29, 78), (14, 74),
        (12, 61, -9, 61, -12, 76), (-30, 81), width=4, parent=root, order=3)
    cut(scene, "tailpiece", ASH, (-20, 93), (5, 84, 22, 89), (21, 119, 12, 152), (-3, 153), parent=root, order=3)
    for i in range(4):
        x = (i - 1.5)*6
        pen(scene, f"string-{i}", (-115 + x, -386), (-5 + x, 54), (x + 2, 117),
            color="787878" if i % 2 else "f1f1f1", width=2.5, parent=root, order=4)
    for i, (x, y, s) in enumerate(((21, -116, .63), (65, -111, .68))):
        eye, gaze = pie_eye(scene, f"bass-eye-{i}", x, y, s, root, flip=True)
        on_frames(scene, gaze, "x", (0, -4), (13, -5), (20, 3), (33, -4), (42, 3), (53, 4), (65, -5),
                  (78, 4), (89, -5), (116, -5), (127, 4), (138, -5), (151, -5), (170, -2),
                  (192, 0), (201, -5), (218, -4), (226, -5), (235, 0))
        wink = pen(scene, f"bass-lid-{i}", (x - 16, y + 1), (x, y - 14, x + 16, y + 1), parent=root, order=5)
        eyes = ((0, 1), (30, 0), (33, 1), (161, 0), (164, 1), (210, 0), (217, 1), (225, int(not i)), (231, 1))
        on_frames(scene, eye, "opacity", *eyes, curve="hold")
        on_frames(scene, wink, "opacity", *((f, 1-v) for f, v in eyes), curve="hold")
        pen(scene, f"bass-brow-{i}", (x - 13, y - 29), (x, y - 43, x + 16, y - 28), parent=root, order=5)
    cut(scene, "bass-smirk", INK, (17, -77), (44, -59, 75, -64, 85, -86),
        (82, -30, 38, -36, 17, -77), width=3, parent=root, order=5)
    contour(scene, "bass-toothy-grin", PAPER, (22, -73), (46, -61, 71, -68, 80, -78),
            (70, -57, 47, -53, 22, -73), parent=root, order=6)
    quiver = pen(scene, "plucked-string-quiver", (-40, -84), (-53, -64, -41, -48), (-6, -28, -21, 1),
                 color="ffffffb9", width=4, parent=root, order=4)
    on_frames(scene, quiver, "opacity", (0, 0), *((f, v) for note in NOTES
              for f, v in ((note, 1), (note + 3, 0))), curve="hold")
    return root


# Frame, x, y, tilt, scale. Stagger the two performances instead of moving them as a unit.
# Opening riff; tiptoe escape; tug of war; slingshot, overshoot and recovery; bow and wink.
PLAYER = (
    (0, 735, 688, 2, 1), (5, 703, 713, -9, .95), (8, 727, 644, 14, 1.07), (12, 749, 703, 4, .97),
    (16, 785, 719, 15, .94), (19, 754, 642, -12, 1.07), (24, 716, 697, -7, .98),
    (29, 700, 720, -12, .95), (33, 737, 652, 11, 1.05), (38, 753, 687, 3, 1),
    (43, 750, 686, 8, 1), (48, 744, 692, 9, .99), (51, 720, 710, -13, .94),
    (55, 734, 658, 9, 1.05), (60, 750, 683, 12, 1), (65, 741, 706, 5, .96),
    (70, 726, 675, -10, 1.02), (74, 684, 725, -24, .95), (78, 713, 678, -5, 1.03),
    (84, 709, 695, -7, 1), (89, 689, 720, -15, .95), (94, 636, 721, -31, .96),
    (99, 663, 690, -20, 1.02), (104, 636, 714, -26, .98), (110, 602, 743, -38, .94),
    (116, 604, 729, -36, .98), (121, 628, 711, -22, 1.02), (125, 613, 737, -35, .95),
    (131, 601, 739, -39, .94), (138, 601, 741, -39, .94), (143, 622, 750, -30, .92),
    (146, 631, 749, -28, .92), (148, 781, 632, 14, 1.06), (151, 946, 557, 30, 1.04),
    (154, 975, 554, 23, 1.01), (158, 965, 588, 15, 1.01), (162, 950, 701, 13, .99),
    (165, 936, 766, 18, .89), (170, 885, 660, -16, 1.06), (174, 855, 726, -21, .95),
    (178, 806, 717, -12, .97), (182, 790, 665, 8, 1.04), (187, 728, 719, -17, .96),
    (191, 754, 660, 4, 1.04), (195, 750, 690, 2, 1), (200, 741, 686, -6, 1),
    (204, 745, 686, -5, 1), (207, 757, 722, 18, .98), (211, 770, 749, 26, .96),
    (215, 767, 747, 25, .96), (219, 739, 660, -6, 1.05), (223, 744, 701, 3, .98),
    (228, 757, 685, 4, 1), (233, 753, 690, 2, 1), (240, 753, 691, 2, 1),
)
BASS = (
    (0, 1060, 663, -3, 1), (4, 1067, 652, 1, 1.02), (9, 1062, 682, -5, .92), (13, 1060, 660, -3, 1),
    (18, 1071, 643, 4, 1.04), (22, 1084, 673, 5, .94), (27, 1070, 673, -2, .95),
    (31, 1067, 645, -8, 1.04), (36, 1054, 675, -7, .95), (42, 1065, 665, 1, 1),
    (46, 1060, 682, 1, .92), (49, 1062, 681, 1, .92), (53, 1147, 613, 18, 1.06),
    (58, 1173, 661, 15, .98), (62, 1176, 674, 11, .95), (66, 1253, 623, 20, 1.05),
    (71, 1274, 665, 12, .97), (75, 1276, 676, 4, .94), (79, 1359, 625, 18, 1.05),
    (84, 1384, 661, 8, .98), (88, 1387, 681, 2, .93), (92, 1456, 630, 18, 1.04),
    (98, 1472, 660, 13, .98), (104, 1480, 678, 10, .93), (110, 1500, 649, 22, 1.03),
    (116, 1479, 680, -1, .94), (122, 1513, 646, 18, 1.05), (127, 1505, 664, 12, .98),
    (132, 1511, 663, 10, .99), (138, 1509, 664, 9, .99), (142, 1460, 673, -9, .97),
    (146, 1387, 645, -15, 1.04), (150, 1355, 600, 9, .99), (154, 1338, 599, 14, .99),
    (158, 1298, 646, 15, 1), (162, 1283, 710, 17, .84), (166, 1277, 627, -2, 1.06),
    (171, 1214, 669, -7, .98), (176, 1165, 683, -5, .93), (180, 1131, 635, 10, 1.04),
    (185, 1094, 676, -2, .94), (190, 1082, 658, -4, 1), (197, 1083, 665, -3, .99),
    (203, 1088, 661, 2, 1), (208, 1098, 667, 10, .98), (213, 1108, 702, 30, .92),
    (217, 1106, 690, 24, .94), (221, 1084, 643, -6, 1.04), (225, 1096, 650, 9, 1.02),
    (229, 1088, 678, 1, .95), (233, 1086, 663, -3, 1), (240, 1087, 663, -3, 1),
)
NOTES = (8, 20, 32, 42, 54, 67, 79, 92, 110, 122, 180, 190, 226)


def on_frames(scene, node, channel, *keys, curve="ease_in_out"):
    track(scene, node, channel, *((f/FPS, v) for f, v in keys), curve=curve)


def between(samples, frame):
    for (a, *left), (b, *right) in zip(samples, samples[1:]):
        if frame <= b:
            u = max(0, (frame - a)/(b - a))
            u = u*u*(3 - 2*u)
            return tuple(x + (y - x)*u for x, y in zip(left, right))
    return tuple(samples[-1][1:])


def pluck(frame):
    # Collect on the upbeat, strike quickly, then let the wrist ring out.
    note = min(NOTES, key=lambda f: abs(frame - f))
    return between(((-5, 0), (-2, -.63), (-1, -.82), (0, 1), (2, .23), (4, -.15), (6, 0)), frame - note)[0]


def point(pose, x, y):
    px, py, angle, *scale = pose
    c, s = cos(radians(angle)), sin(radians(angle))
    size = scale[0] if scale else 1
    return px + size*(c*x - s*y), py + size*(s*x + c*y)


def motion(scene, node, poses, channels=tuple(MOTION_DIGITS)):
    for channel, values in zip(channels, zip(*poses)):
        on_frames(scene, node, channel, *((f, round(v, MOTION_DIGITS[channel])) for f, v in enumerate(values)),
                  curve="linear")


def authored_pose(pose):
    return tuple(round(v, digits) for v, digits in zip(pose, MOTION_DIGITS.values()))


def rubber_limb(scene, tag, *, body, body_poses, poses, base, attachment, lengths, bend, arcs, width,
                order, paint, max_stretch=None):
    target = scene.arm(f"{tag}-target", parent=body, shoulder=base, lengths=lengths, bend=bend,
                       order=order, max_stretch=max_stretch)
    targets, gear_poses = [], []
    for body_pose, pose in zip(body_poses, poses):
        x, y, angle, size = authored_pose(body_pose)
        gear_pose = authored_pose(pose)
        tip_x, tip_y = point(gear_pose, *attachment)
        targets.append(point((0, 0, -angle, 1/size), tip_x - x, tip_y - y))
        # Cancel the figure's tilt and squash at the socket. The glove follows the strings and
        # the shoe rolls against the stage; neither changes size as the links stretch.
        gear_poses.append((gear_pose[2] - angle, gear_pose[3]/size))
    motion(scene, target, targets)

    # Keep both endpoints on their joint origins. Longitudinal handle offsets stretch with the
    # links, while the crosswise offsets hold an inked bow even when the solved joints are straight.
    def profile(upper, lower):
        return [{"op": "move_to", "to": (0, 0)},
                {"op": "cubic_to", "control1": upper, "control2": lower, "to": (0, 0)}]

    open_arc, tucked_arc = (profile(*handles) for handles in arcs)
    hose = scene.shape(f"{tag}-hose", path(open_arc, stroke=stroke(rgba(INK), width)), parent=target)
    scene.set_deform(hose, ("upper", "upper", "forearm", "wrist"),
                     bend_angles=(12, 105), bend_commands=tucked_arc)

    gear = paint(scene, tag, target, attachment)
    scene.set_socket(gear, "wrist")
    # Offset the artwork pivot to the socket. Roll and scale then leave the seam anchored.
    for channel, value in zip(("x", "y"), attachment):
        on_frames(scene, gear, channel, (0, -value))
    motion(scene, gear, gear_poses, ("rotation", "scale"))


# Frame, floor mark, lift, roll. Repeat the same mark to hold a plant; a few low skids break up the steps.
PLAYER_BACK = (
    (0, 648, 0, 0), (8, 648, 0, 17), (12, 648, 0, 0), (15, 648, 0, 12), (18, 636, 67, -32),
    (22, 636, 0, -8), (27, 636, 0, 0), (33, 636, 32, 21), (38, 649, 0, 0), (63, 649, 0, 0),
    (69, 621, 40, 24), (74, 568, 0, -8), (80, 568, 0, 0), (89, 568, 0, 11), (92, 534, 36, 19),
    (96, 500, 0, -11), (105, 500, 0, 0), (110, 508, 0, 12), (121, 508, 0, 0), (125, 477, 33, -10),
    (130, 468, 0, 0), (145, 468, 0, 19), (148, 584, 90, -34), (151, 745, 175, -30),
    (155, 858, 172, -19), (159, 852, 93, -26), (163, 862, 41, 10), (166, 854, 0, 0),
    (168, 854, 0, 14), (171, 824, 72, -29), (174, 790, 0, -8), (176, 790, 0, 0),
    (180, 744, 58, 14), (184, 714, 0, -8), (188, 714, 0, 0), (191, 676, 25, -12),
    (194, 676, 0, 0), (207, 676, 0, 9), (215, 676, 0, 9), (222, 676, 0, 0),
)
PLAYER_FRONT = (
    (0, 803, 0, 0), (5, 803, 0, 13), (7, 845, 60, -27), (9, 861, 52, -23), (12, 820, 0, -12),
    (16, 820, 0, 0), (19, 820, 0, 20), (24, 820, 0, 0), (29, 820, 0, 12), (32, 851, 51, -33),
    (36, 806, 0, -8), (43, 806, 0, 9), (50, 806, 0, 9), (54, 827, 46, -20), (58, 821, 0, 0),
    (73, 821, 0, 14), (78, 788, 47, -19), (83, 773, 0, -9), (89, 773, 0, 12),
    (94, 759, 24, -7), (98, 738, 0, 0), (105, 738, 0, 10), (110, 721, 23, -8), (115, 692, 0, 0),
    (132, 692, 0, 0), (139, 692, 0, 11), (143, 725, 54, -20), (146, 735, 27, -15),
    (149, 912, 148, -30), (152, 1058, 204, -22), (156, 1063, 162, -18), (160, 1050, 65, -23),
    (164, 1040, 0, -17), (166, 1040, 0, 0), (170, 997, 85, 18), (174, 964, 31, 17),
    (178, 930, 0, -9), (182, 930, 0, 14), (185, 867, 46, -24), (188, 824, 0, -11), (190, 824, 0, 0),
    (199, 824, 0, 0), (203, 848, 20, -16), (206, 860, 0, -8), (214, 860, 0, 13), (216, 860, 0, 11),
    (219, 844, 53, -26), (223, 822, 0, -10), (228, 822, 0, 0),
)
BASS_BACK = (
    (0, 992, 0, 0), (8, 992, 0, 14), (13, 992, 0, 0), (17, 977, 36, 20), (22, 1004, 0, -8),
    (28, 1004, 0, 0), (31, 988, 30, -25), (35, 997, 0, 0), (42, 997, 0, 13), (49, 997, 0, 13),
    (53, 1065, 64, 22), (57, 1082, 0, -8), (62, 1082, 0, 12), (66, 1159, 57, 18), (70, 1190, 0, 0),
    (75, 1190, 0, 12), (79, 1276, 60, 18), (83, 1300, 0, -8), (89, 1300, 0, 13), (93, 1373, 63, 21),
    (97, 1401, 0, 0), (107, 1401, 0, 13), (111, 1439, 47, 22), (115, 1438, 0, -8), (133, 1438, 0, 0),
    (139, 1438, 0, 10), (144, 1339, 51, -15), (150, 1185, 91, 21), (154, 1180, 107, 18),
    (157, 1218, 73, -11), (162, 1215, 0, -13), (165, 1215, 0, 0), (168, 1174, 65, -20),
    (173, 1133, 0, -8), (177, 1133, 0, 13), (182, 1026, 51, -20), (186, 1029, 0, 0),
    (209, 1029, 0, 13), (216, 1029, 0, 13), (222, 1029, 0, 0),
)
BASS_FRONT = (
    (0, 1125, 0, 0), (5, 1142, 30, -26), (10, 1125, 0, -9), (15, 1125, 0, 0), (19, 1125, 0, 17),
    (25, 1125, 0, 0), (29, 1125, 0, 12), (37, 1130, 0, 0), (47, 1130, 0, 19), (49, 1130, 0, 19),
    (52, 1180, 59, -25), (56, 1225, 0, -12), (61, 1225, 0, 14), (65, 1300, 74, -28),
    (69, 1324, 0, -12), (74, 1324, 0, 17), (78, 1386, 76, -27), (82, 1435, 0, -9), (88, 1435, 0, 14),
    (91, 1489, 77, -31), (96, 1512, 0, -9), (106, 1512, 0, 15), (109, 1540, 65, -28), (114, 1558, 0, -8),
    (118, 1558, 0, 12), (122, 1574, 66, -22), (127, 1561, 0, 0), (138, 1561, 0, 15),
    (142, 1521, 36, -15), (147, 1478, 68, -18), (151, 1490, 119, -31), (155, 1455, 100, -14),
    (159, 1402, 20, -12), (161, 1389, 0, -12), (164, 1389, 0, 0), (167, 1358, 62, 21),
    (172, 1301, 0, -11), (176, 1281, 0, 0), (180, 1232, 70, -28), (184, 1180, 0, -12), (191, 1156, 0, 0),
    (214, 1156, 0, 10), (219, 1156, 0, 0), (222, 1192, 26, 29), (226, 1301, 89, -41),
    (229, 1232, 39, -28), (232, 1157, 0, -10), (235, 1157, 0, 0),
)


def dance(scene, musician, instrument):
    actors = (musician, instrument)
    bodies = [[between(keys, f) for f in range(FRAMES)] for keys in (PLAYER, BASS)]
    for i, (node, poses) in enumerate(zip(actors, bodies)):
        motion(scene, node, poses)
        shadow = oval(scene, f"dance-shadow-{i}", 0, 882, 158 if i else 185, 25, "23232371", order=-6+i)
        on_frames(scene, shadow, "x", *((f, x) for f, (x, _, _, _) in enumerate(poses)), curve="linear")
        on_frames(scene, shadow, "opacity", *((f, max(.49, 1 - max(0, 676 - y)*.004))
                  for f, (_, y, _, _) in enumerate(poses)), curve="linear")
    for i, (tag, shoulder, string_y, lengths, arcs, cap) in enumerate((
        ("fretting", (57, -140), -261, (164, 136), (((112, -132), (48, -46)), ((86, 4), (38, -19))), 3.5),
        ("plucking", (85, -106), -43, (155, 129), (((102, 140), (43, 31)), ((79, -8), (36, 10))), 3.4),
    )):
        poses = []
        for f, (m, b) in enumerate(zip(*bodies)):
            snap = pluck(f)
            if i:
                y = string_y + 26*snap
            else:
                slide, = between(((0, 0), (50, 0), (90, -18), (132, -31), (144, 31),
                                   (157, 26), (183, 2), (210, 23), (232, 0)), f)
                # When close together, fret lower so the forearm leaves the shoulder below the muzzle.
                close = min(22, max(0, (480 - abs(b[0] - m[0]))*.16))
                y = string_y + 12*snap + slide + close
            x = -115 + 110*(y + 386)/440
            anchor = point(b, x + (15*snap if i else 0), y)
            angle = b[2] + (-14 + 32*snap if i else -20 - 8*snap)
            poses.append((*anchor, angle, 1))
        rubber_limb(scene, tag, body=musician, body_poses=bodies[0], poses=poses, base=shoulder,
                    attachment=(-32, 2), lengths=lengths, bend="clockwise" if i else "counterclockwise",
                    arcs=arcs, width=23 if i else 21, order=6 if i else -1, paint=glove, max_stretch=cap)

    # The trailing shoe stretches after the hands have recoiled; the leading leg and both bass legs
    # keep fixed lengths, so the landing, held floor marks and final heel click read separately.
    for i, (tag, hip, steps, lengths, cap) in enumerate((
        ("player-back", (-52, -12), PLAYER_BACK, (101, 89), 1.25),
        ("player-front", (44, -12), PLAYER_FRONT, (92, 82), None),
        ("bass-back", (-57, 100), BASS_BACK, (57, 51), None),
        ("bass-front", (69, 70), BASS_FRONT, (65, 58), None),
    )):
        size = 1 if i < 2 else .72
        poses = []
        for f in range(FRAMES):
            x, lift, angle = between(steps, f)
            # Roll around the support point, rather than pushing the toe or heel through the floor.
            contact = 69 if angle >= 0 else -41
            sole_x, sole_y = point((0, 0, angle, size), contact, 5)
            poses.append((x + contact*size - sole_x, 870 - lift - sole_y, angle, size))
        side = -1 if i % 2 else 1
        upper, lower = lengths
        arcs = (((upper*.66, side*18*size), (lower*.38, side*11*size)),
                ((upper*.58, 0), (lower*.34, side*4*size)))
        rubber_limb(scene, tag, body=actors[i//2], body_poses=bodies[i//2], poses=poses, base=hip,
                    attachment=(-16, -41), lengths=lengths, bend="clockwise" if side > 0 else "counterclockwise",
                    arcs=arcs, width=28 if i < 2 else 19, order=-3+i%2, paint=shoe, max_stretch=cap)


def accents(scene):
    for title, start, stop, marks in (
        ("slingshot", 148, 152, ((494, 662, 170, -44), (545, 724, 233, -59), (518, 777, 146, -39))),
        ("landing", 163, 168, ((801, 826, 63, 15), (790, 859, 53, 1), (1475, 833, -53, 10))),
        ("heel-click", 225, 229, ((1379, 739, -26, 13), (1386, 767, -26, -2), (1372, 796, -20, -16))),
    ):
        cel = scene.group(title, order=-1)
        for i, (x, y, dx, dy) in enumerate(marks):
            contour(scene, f"{title}-swish-{i}", "eeeeeea5", (x, y),
                    (x + dx*.68, y + dy*.2, x + dx, y + dy),
                    (x + dx*.57, y + dy*.7 + 7, x, y), parent=cel)
        track(scene, cel, "opacity", (0, 0), ((start - .5)/FPS, 1), ((stop - .5)/FPS, 0), curve="hold")


def print_wear(scene):
    rng = Random(1933)
    for i in range(5):
        cel = scene.group(f"grain-exposure-{i}", order=18)
        for j in range(39):
            x, y = rng.randrange(WIDTH), rng.randrange(HEIGHT)
            size = rng.uniform(.8, 3.4)
            oval(scene, f"speck-{i}-{j}", x, y, size, size*rng.uniform(.41, 1.3),
                 "f9f9f94d" if j % 3 else "1010105e", parent=cel)
        x, y = rng.randrange(180, 1740), rng.randrange(110, 730)
        pen(scene, f"hairline-{i}", (x, y), (x + 4, y + 74, x - 3, y + 163), color="ffffff34", width=1.4, parent=cel)
        track(scene, cel, "opacity", *((max(0, f - .5)/FPS, int(f//2 % 5 == i))
              for f in range(0, FRAMES, 2)), curve="hold")


def build() -> SceneGraph:
    scene = SceneGraph(WIDTH, HEIGHT, duration=SECONDS, fps=FPS)
    stage(scene)
    dance(scene, player(scene), bass(scene))
    accents(scene)
    print_wear(scene)
    return scene


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new project directory for graph.json")
    parser.add_argument("--validator", type=Path, required=True, help="prebuilt validate_graph executable")
    args = parser.parse_args()
    try:
        build().save(args.output, validator=args.validator)
    except GraphError as error:
        parser.exit(1, f"{error}\n")
    except (OSError, TypeError, ValueError) as error:
        parser.exit(1, f"error: {error}\n")
    print("Saved graph.json.")


if __name__ == "__main__":
    main()
