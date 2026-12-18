"""Author El último compás, a silent 120 BPM rubber-hose short, as an editable v3 graph."""

import argparse
from math import cos, radians, sin, tau
from pathlib import Path
from random import Random

from trazempo.graph import GraphError, SceneGraph, rect

if __package__:
    from .cartoon import contour, oval, rgba, track
else:
    from cartoon import contour, oval, rgba, track

WIDTH, HEIGHT, FPS, SECONDS = 1920, 1080, 24, 10
FRAMES, BEAT = FPS * SECONDS, 12
INK, PAPER, ASH = "171717", "eeeeee", "333333"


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


def shoe(scene, tag, order):
    root = scene.group(tag, order=order)
    cut(scene, f"{tag}-leather", INK, (-32, -43), (-25, -58, 6, -56, 14, -37),
        (31, -45, 65, -44, 78, -24), (90, -8, 77, 4, 60, 5), (-42, 5), (-53, -8, -34, -28, -32, -43),
        parent=root)
    contour(scene, f"{tag}-spat", PAPER, (-30, -47), (-17, -53, 6, -53, 10, -43),
            (13, -25, 30, -17), (-15, -14, -35, -20), parent=root, order=1)
    pen(scene, f"{tag}-sole", (-38, -5), (-12, 0, 42, 0, 73, -5), color="a3a3a3", width=5, parent=root, order=2)
    pen(scene, f"{tag}-shine", (37, -34), (59, -40, 70, -24), color="bfbfbf", width=5, parent=root, order=2)
    oval(scene, f"{tag}-button", -12, -36, 4, 4, INK, parent=root, order=2)
    return root


def glove(scene, tag, order):
    root = scene.group(tag, order=order)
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
    track(scene, ear, "rotation", (0, 0), (1.80, 5), (2.5, 15), (3.42, -8), (5.5, -12), (6.5, 45),
          (6.75, 22), (7.21, -25), (7.5, 14), (8.02, 0), (8.8, 15), (9.42, -6), (10, 3))
    cut(scene, "terrier-mask", PAPER, (-102, -308), (-92, -387, 26, -401, 77, -338),
        (100, -314, 83, -280, 107, -272), (122, -267, 152, -286, 168, -265),
        (190, -231, 146, -217, 121, -220), (104, -176, 8, -171, -36, -186),
        (-68, -194, -84, -216, -88, -246), (-105, -254, -116, -282, -102, -308), parent=head, order=2)
    cut(scene, "pageboy-cap", "acacac", (-109, -321), (-128, -387, -67, -421, 4, -412),
        (61, -414, 90, -390, 96, -352), (124, -355, 144, -341, 118, -328),
        (57, -323, 20, -346, -38, -337), (-76, -333, -95, -315, -109, -321), parent=head, order=6)
    pen(scene, "cap-stitching", (-91, -350), (-36, -387, 23, -395, 73, -374),
        color=PAPER, width=5, parent=head, order=7)
    pen(scene, "cap-band", (-111, -335), (-51, -362, 30, -364, 96, -349), width=6, parent=head, order=7)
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
    states = ((0, smile), (2.50, shock), (3.17, smile), (4.13, clench), (5.96, shock), (7.38, smile))
    for mouth in (smile, shock, clench):
        track(scene, mouth, "opacity", *((t, int(state == mouth)) for t, state in states), curve="hold")
    for i, (x, y, s) in enumerate(((-24, -296, 1.05), (43, -298, .99))):
        _, pupil = pie_eye(scene, f"terrier-eye-{i}", x, y, s, head)
        track(scene, pupil, "x", (0, 4), (2, 4), (2.42, 8), (4, 7), (5.5, 9), (7.26, 5), (8.92, -8), (9.45, 4))
        pen(scene, f"terrier-brow-{i}", (x - 22, y - 48), (x - 3, y - 63, x + 21, y - 49), parent=head, order=5)
    track(scene, head, "rotation", (0, -5), (2.08, -7), (2.58, 13), (3.42, -10), (5.56, -15),
          (6.16, 12), (6.75, 27), (7.21, -12), (7.75, 0), (8.5, 28), (9, -7), (10, 0))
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
        track(scene, gaze, "x", (0, -3), (1.46, -4), (2.2, 3), (3.3, 4), (5.46, -4), (7.58, -3), (9.25, 0))
        wink = pen(scene, f"bass-lid-{i}", (x - 16, y + 1), (x, y - 14, x + 16, y + 1), parent=root, order=5)
        eyes = ((0, 1), (8.58, 0), (9.06, 1), (9.42, int(not i)), (9.75, 1))
        track(scene, eye, "opacity", *eyes, curve="hold")
        track(scene, wink, "opacity", *((t, 1-v) for t, v in eyes), curve="hold")
        pen(scene, f"bass-brow-{i}", (x - 13, y - 29), (x, y - 43, x + 16, y - 28), parent=root, order=5)
    cut(scene, "bass-smirk", INK, (17, -77), (44, -59, 75, -64, 85, -86),
        (82, -30, 38, -36, 17, -77), width=3, parent=root, order=5)
    contour(scene, "bass-toothy-grin", PAPER, (22, -73), (46, -61, 71, -68, 80, -78),
            (70, -57, 47, -53, 22, -73), parent=root, order=6)
    quiver = pen(scene, "plucked-string-quiver", (-40, -84), (-53, -64, -41, -48), (-6, -28, -21, 1),
                 color="ffffffb9", width=4, parent=root, order=4)
    track(scene, quiver, "opacity", (0, 0), *((f/FPS, v) for n in range(0, FRAMES, BEAT)
          for f, v in ((n + 8, 1), (n + 11, 0))), curve="hold")
    return root


# Frame, then player (hip x, y, tilt) and bass (pin-body x, y, tilt).
# One-bar introduction, tiptoe, resistance, slingshot and a joint bow.
PHRASE = (
    (0, 735, 687, 5, 1060, 668, -3), (23, 733, 682, 6, 1065, 665, -3),
    (43, 730, 686, 2, 1066, 664, -6), (48, 726, 696, -2, 1067, 666, -7),
    (57, 735, 685, 5, 1125, 649, 12), (70, 724, 689, 9, 1190, 662, 12),
    (82, 706, 707, -10, 1290, 635, 18), (96, 667, 714, -18, 1387, 663, 13),
    (108, 630, 722, -27, 1455, 648, 16), (120, 613, 718, -32, 1490, 633, 12),
    (133, 617, 724, -35, 1510, 651, 11), (143, 642, 700, -19, 1475, 653, -9),
    (151, 815, 609, 32, 1356, 586, -15), (159, 975, 572, 28, 1301, 568, -1),
    (171, 902, 712, 14, 1261, 663, 12), (180, 821, 710, -17, 1170, 655, -11),
    (191, 759, 679, 7, 1088, 661, -4), (202, 757, 691, 1, 1087, 665, -2),
    (212, 776, 729, 24, 1089, 686, 22), (224, 751, 684, 4, 1081, 664, -4),
    (240, 749, 690, 2, 1086, 664, -3),
)


def between(samples, frame):
    for (a, *left), (b, *right) in zip(samples, samples[1:]):
        if frame <= b:
            u = max(0, (frame - a)/(b - a))
            u = u*u*(3 - 2*u)
            return tuple(x + (y - x)*u for x, y in zip(left, right))
    return tuple(samples[-1][1:])


def pose_at(frame):
    px, py, pa, bx, by, ba = between(PHRASE, frame)
    phase = frame % BEAT
    bounce, offbeat = between(((0, 8, 0), (3, -17, 0), (8, 1, 1), (11, -5, .15), (12, 8, 0)), phase)
    quiet = .37 if 107 <= frame < 144 or frame >= 204 else 1
    return (px, py + quiet*bounce, pa + quiet*(offbeat*5 - 2)), (bx, by - quiet*offbeat*9, ba + quiet*bounce*.17), offbeat


def point(pose, x, y):
    px, py, angle = pose
    c, s = cos(radians(angle)), sin(radians(angle))
    return px + c*x - s*y, py + s*x + c*y


def motion(scene, node, poses):
    for index, channel in enumerate(("x", "y", "rotation")):
        track(scene, node, channel, *((f/FPS, round(value[index], 2)) for f, value in enumerate(poses)), curve="linear")


def hose(scene, tag, frame, a, b, arch, width, order, shoulder_lift=1):
    """Expose a new hand-shaped curve on each frame; v3 has no path morph track."""
    x, y = a
    bx, by = b
    dx, dy = bx - x, by - y
    control = (x + dx*.17 + arch*.23, y + dy*.18 + arch*shoulder_lift,
               x + dx*.83 - arch*.27, by - dy*.28 - arch*.62, bx, by)
    limb = pen(scene, f"{tag}-{frame:03d}", tuple(round(v, 2) for v in a),
               tuple(round(v, 2) for v in control), width=round(width, 2), order=order)
    keys = [(0, int(frame == 0))]
    if frame:
        keys.append(((frame - .5)/FPS, 1))
    if frame < FRAMES - 1:
        keys.append(((frame + .5)/FPS, 0))
    track(scene, limb, "opacity", *keys, curve="hold")


def step_at(steps, frame):
    for (a, x), (b, dest) in zip(steps, steps[1:]):
        if frame <= b:
            # Hold the planted shoe while the other foot swings.
            a = max(a, b - 11)
            if frame <= a or abs(x - dest) <= 12:
                return x if frame < b else dest, 0
            return between(((a, x), (b, dest)), frame)[0], sin(tau/2 * (frame-a)/(b-a))
    return steps[-1][1], 0


def dance(scene, musician, instrument):
    phrases = [pose_at(f) for f in range(FRAMES)]
    for i, node in enumerate((musician, instrument)):
        motion(scene, node, [pose[i] for pose in phrases])
        shadow = oval(scene, f"dance-shadow-{i}", 0, 882, 158 if i else 185, 25, "23232371", order=-6+i)
        track(scene, shadow, "x", *((f/FPS, row[i*3]) for f, *row in PHRASE))
    for i, (tag, shoulder, string_y) in enumerate((("fretting", (58, -142), -265), ("plucking", (88, -100), -44))):
        palm = glove(scene, tag, 5+i)
        poses = []
        for f, (m, b, offbeat) in enumerate(phrases):
            y = string_y + (20 if i else -13)*offbeat
            anchor = point(b, -115 + 110*(y + 386)/440, y)
            angle = b[2] + (-13 + 33*offbeat if i else -16 - 10*offbeat)
            start = point(m, *shoulder)
            extended = min(1, abs(anchor[0] - start[0])/800)
            arch = (104 + 63*offbeat + 85*extended) if i else (-105 - 67*offbeat - 119*extended)
            hose(scene, tag, f, start, point((*anchor, angle), -36, 3), arch, 26 - 10*extended, 4 if i else 0,
                 shoulder_lift=1 if i else .17 + extended*.55)
            poses.append((*anchor, angle))
        motion(scene, palm, poses)
    for i, (tag, hip, steps) in enumerate((
        ("player-back", (-50, -9), ((0, 648), (77, 621), (100, 542), (124, 484), (144, 456), (157, 838),
                                    (170, 812), (181, 734), (191, 678), (240, 678))),
        ("player-front", (44, -10), ((0, 803), (39, 819), (84, 795), (106, 717), (132, 695), (145, 724),
                                     (158, 1055), (175, 1000), (184, 892), (193, 806), (240, 806))),
        ("bass-back", (-57, 114), ((0, 992), (63, 1135), (86, 1220), (109, 1378), (132, 1442),
                                  (157, 1213), (175, 1180), (184, 1084), (194, 1015), (240, 1015))),
        ("bass-front", (69, 108), ((0, 1125), (75, 1254), (97, 1384), (120, 1519), (138, 1557),
                                  (146, 1533), (161, 1420), (174, 1315), (183, 1241), (197, 1151), (240, 1151))),
    )):
        foot = shoe(scene, tag, -3+i//2)
        if i >= 2:
            track(scene, foot, "scale", (0, .72))
        poses = []
        for f, value in enumerate(phrases):
            x, stride = step_at(steps, f)
            air = max(0, 117*(1 - ((f-156)/14)**2))
            tap = value[2]*(13 if i % 2 else 4)
            flourish = 0 if i != 3 else max(0, 64*(1 - ((f-226)/8)**2))
            y = 865 - stride*(47 if i >= 2 else 26) - air - tap - flourish
            angle = (12 if i % 2 else -16)*stride - air*.22 + tap*.76 - flourish*.56
            shoe_pose = (x + flourish*.65, y, angle)
            a = point(value[i//2], *hip)
            ankle = point(shoe_pose, -16 if i < 2 else -12, -41 if i < 2 else -29)
            hose(scene, tag, f, a, ankle, (47 if i % 2 else -59) - air*.34 + stride*38,
                 29 if i < 2 else 19, -5+i//2)
            poses.append(shoe_pose)
        motion(scene, foot, poses)


def accents(scene):
    for title, start, stop, marks in (
        ("slingshot", 148, 157, ((468, 670, 170, -44), (520, 731, 233, -55), (500, 781, 146, -39))),
        ("landing", 169, 175, ((737, 830, 63, 15), (752, 856, 53, 1), (1492, 833, -53, 10))),
        ("heel-click", 225, 231, ((1245, 795, -24, 10), (1249, 825, -23, -2), (1237, 848, -15, -13))),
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
