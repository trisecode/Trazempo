"""Duelo en las salinas: an eight-second, hand-drawn vector action short."""

import argparse
from math import atan2, degrees, hypot, sin
from pathlib import Path
from random import Random

from trazempo.graph import GraphError, SceneGraph, rect

if __package__:
    from .cartoon import contour, oval, rgba, track
else:
    from cartoon import contour, oval, rgba, track

WIDTH, HEIGHT, FPS = 1920, 1080, 24
WATERLINE = 766
INK = "291e36"
# Art colors: shadow, local color, lit plane, reflected rim.
ORANGE = ("8b3a48", "e8653f", "ffa255", "ffe4a4")
TEAL = ("1c384e", "247b81", "69cbbb", "d8ffd8")


def keys(scene, node, channel, values, curve="ease_in_out"):
    track(scene, node, channel, *((frame / FPS, value) for frame, value in values), curve=curve)


def gate(scene, node, start, end):
    keys(scene, node, "opacity", [(0, 0), (start, 1), (end, 0)], "hold")


def backdrop(scene, camera):
    rng = Random(42)
    sky = scene.group("salt-basin", parent=camera, order=-30)
    # Opaque, slightly overlapping bands approximate two color washes.
    for name, y, height, stops in (
        ("sky", -240, 827, ("37375c", "996484", "ffd09a")),
        ("water", 587, 725, ("efb3a4", "a08ba6", "525f89")),
    ):
        for i in range(48):
            a, b = [rgba(s) for s in stops[i // 24:i // 24 + 2]]
            color = tuple(round(l + (r - l) * (i % 24) / 23) for l, r in zip(a, b))
            scene.shape(f"{name}-wash-{i}", rect((-450, y + i * height / 48), (2820, height / 48 + 1),
                        fill=color), parent=sky, order=i)
    for i, (x, y, rx, ry, color) in enumerate(((968, 350, 329, 237, "ffd99d14"),
            (968, 350, 216, 184, "ffd99d25"), (968, 350, 117, 117, "ffe7b5"))):
        oval(scene, f"sun-{i}", x, y, rx, ry, color, parent=sky, order=50 + i)
    for i, (x, y, w) in enumerate(((-90, 150, 760), (1080, 184, 744), (50, 323, 730), (1260, 392, 610),
                                  (360, 421, 945), (1170, 283, 380), (-230, 247, 550))):
        contour(scene, f"wind-cloud-{i}", "ffccae50", (x, y), (x+w*.18, y-29, x+w*.39, y-18),
                (x+w*.52, y-24, x+w*.57, y-5), (x+w, y+4), (x+w*.28, y+11), parent=sky, order=54)
    ridge = [(-450, 523), (-50, 439), (139, 418), (231, 429), (365, 478), (411, 477), (522, 513),
             (651, 535), (803, 562), (996, 567), (1140, 551), (1250, 522), (1315, 527), (1482, 453),
             (1570, 438), (1663, 449), (1786, 406), (1900, 417), (2210, 489), (2360, 486)]
    contour(scene, "basin-ridge-reflected", "ac7f98", ridge[0],
            *((x, 587+(587-y)*.41) for x, y in ridge[1:]), (2360, 587), (-450, 587), parent=sky, order=55)
    contour(scene, "basin-ridge", "6f617e", ridge[0], *ridge[1:], (2360, 587), (-450, 587), parent=sky, order=56)
    contour(scene, "lit-escarpment", "b08696", (139, 418), (231, 429), (365, 478), (411, 477),
            (522, 513), (335, 490), (285, 457), (225, 454), parent=sky, order=57)
    contour(scene, "horizon-salt", "ffdcb7", (-450, 574), (582, 580), (968, 570), (2360, 582),
            (2360, 590), (-450, 592), parent=sky, order=58)
    for i in range(58):
        y = rng.randrange(592, 1120)
        depth = (y - 585) / 535
        x = rng.randrange(-240, 2140)
        w = (43 + depth * 255) * rng.uniform(.35, 2.1)
        color = "ffdfb59a" if abs(x - 970) < 142 + depth * 300 else ("eae3eb7f" if i % 3 else "575e9150")
        contour(scene, f"basin-ripple-{i}", color, (x, y), (x+w*.63, y-3-depth*5),
                (x+w, y), (x+w*.27, y+3+depth*3), parent=sky, order=59)
    glaze = scene.group("surface-glaze", parent=camera, order=-10)
    for i, (x, y, w) in enumerate(((160, 937, 524), (359, 839, 360), (840, 933, 300), (1178, 894, 551),
                                  (1048, 1020, 680), (130, 1022, 404), (1424, 810, 260), (643, 988, 381))):
        contour(scene, f"reflection-cut-{i}", "ebd4e765", (x, y), (x+w*.67, y-4, x+w, y),
                (x+w*.61, y+6), (x+w*.20, y+4), parent=glaze)
    for i, (x, y, k) in enumerate(((55, 864, .58), (233, 985, 1.15), (1734, 900, .8), (1648, 1031, 1.34))):
        contour(scene, f"salt-crust-{i}", "f2ced49e", (x-184*k, y+17*k), (x-60*k, y-12*k),
                (x, y), (x+75*k, y-11*k), (x+170*k, y+3*k), (x+83*k, y+16*k),
                (x+45*k, y+37*k), (x-46*k, y+18*k), parent=glaze)


# frame, anchor x, lift, pelvis, shoulders, near elbow/fist, far elbow/fist,
# near knee/ankle, far knee/ankle, head tilt, scarf billow, hammer angle (bearer).
COURIER = (
    (0, 546, 0, (0,-184), (30,-310), (39,-233), (99,-217), (59,-254), (116,-273), (72,-103), (99,-9), (-64,-102), (-96,-9), -7, 7),
    (33, 566, 0, (0,-181), (47,-305), (44,-245), (122,-237), (79,-253), (135,-273), (81,-101), (114,-9), (-71,-98), (-115,-9), -13, -2),
    (55, 552, 0, (-8,-136), (32,-235), (-11,-183), (-56,-145), (73,-181), (155,-158), (73,-73), (113,-9), (-72,-79), (-119,-9), 10, 17),
    (61, 586, 0, (-29,-91), (64,-124), (16,-83), (-60,-67), (130,-103), (198,-76), (-2,-31), (83,-9), (-106,-65), (-161,-9), 22, -5),
    (65, 950, -5, (-48,-85), (60,-113), (-7,-65), (-91,-54), (137,-87), (211,-71), (27,-49), (112,-27), (-142,-64), (-231,-39), 18, 18),
    (71, 1068, 0, (-37,-104), (54,-149), (-15,-104), (-92,-66), (117,-115), (194,-91), (52,-52), (149,-9), (-104,-71), (-199,-22), 8, 3),
    (86, 977, 0, (-24,-157), (7,-276), (-61,-208), (-152,-223), (64,-212), (131,-163), (48,-82), (101,-9), (-87,-78), (-153,-9), -9, 13),
    (102, 960, 0, (-35,-164), (-7,-284), (-87,-239), (-189,-209), (54,-212), (121,-189), (48,-81), (116,-9), (-102,-79), (-149,-9), -15, -11),
    (108, 1055, -28, (3,-169), (77,-288), (119,-308), (225,-345), (25,-208), (-37,-182), (104,-99), (159,-8), (-63,-107), (-151,-9), 13, 20),
    (112, 1075, -10, (7,-165), (76,-286), (132,-315), (231,-333), (38,-216), (-29,-183), (104,-98), (146,-9), (-65,-95), (-158,-9), 14, 15),
    (128, 999, 0, (0,-159), (45,-268), (94,-211), (174,-202), (-24,-215), (-83,-171), (65,-71), (125,-9), (-54,-82), (-114,-9), -3, -6),
    (138, 916, -9, (-8,-177), (22,-297), (80,-231), (135,-185), (6,-224), (-58,-165), (53,-96), (96,-51), (-83,-91), (-166,-9), -12, 19),
    (153, 846, 0, (0,-180), (29,-304), (73,-232), (93,-176), (19,-220), (-32,-186), (62,-95), (98,-9), (-56,-90), (-95,-9), -11, 12),
    (191, 846, 0, (0,-185), (24,-311), (64,-237), (82,-173), (16,-225), (-31,-190), (62,-97), (98,-9), (-56,-95), (-95,-9), -10, 1),
)
BEARER = (
    (0, 1364, 0, (-8,-207), (6,-369), (41,-274), (110,-235), (-45,-284), (-71,-226), (64,-107), (126,-9), (-70,-109), (-121,-9), 4, 8, -146),
    (33, 1356, 0, (-8,-217), (3,-383), (44,-284), (115,-239), (-54,-289), (-71,-229), (63,-117), (122,-9), (-68,-118), (-125,-9), 3, 1, -137),
    (54, 1372, 0, (-22,-205), (-50,-357), (-112,-333), (-84,-401), (5,-304), (-38,-362), (64,-99), (138,-9), (-86,-101), (-141,-9), 19, -14, -143),
    (59, 1368, -8, (-22,-216), (8,-374), (38,-410), (100,-467), (-5,-415), (39,-466), (67,-109), (135,-9), (-87,-115), (-159,-9), -7, 17, -77),
    (63, 1342, 0, (-7,-199), (65,-326), (107,-296), (174,-277), (116,-276), (157,-261), (116,-104), (176,-9), (-81,-93), (-147,-9), 17, 15, 2),
    (68, 1338, 0, (-11,-164), (85,-267), (108,-208), (198,-230), (132,-224), (170,-225), (111,-85), (180,-9), (-88,-84), (-159,-9), 22, -11, 32),
    (84, 1362, 0, (-6,-171), (76,-297), (111,-236), (181,-209), (128,-260), (164,-222), (113,-93), (154,-9), (-78,-86), (-143,-9), 17, 7, 36),
    (104, 1392, 0, (0,-204), (67,-355), (121,-285), (155,-232), (103,-301), (129,-251), (106,-103), (145,-9), (-55,-109), (-118,-9), 9, -13, 22),
    (110, 1445, 0, (-41,-218), (-81,-367), (-60,-285), (22,-271), (-31,-308), (41,-242), (58,-109), (114,-9), (-109,-111), (-159,-9), -28, -21, -17),
    (117, 1510, -11, (-31,-189), (-101,-337), (-104,-254), (-62,-205), (-49,-302), (-6,-270), (58,-89), (165,-48), (-116,-91), (-171,-9), -23, -32, -49),
    (132, 1515, 0, (-5,-164), (48,-289), (67,-211), (50,-239), (62,-237), (72,-205), (72,-84), (128,-9), (-67,-75), (-133,-9), 22, 18, 34),
    (155, 1488, 0, (0,-178), (51,-304), (63,-222), (119,-232), (71,-246), (104,-218), (72,-88), (131,-9), (-65,-85), (-126,-9), 14, -12, 31),
    (191, 1482, 0, (0,-184), (49,-321), (66,-235), (117,-225), (70,-255), (105,-223), (75,-91), (125,-9), (-65,-88), (-127,-9), 9, 7, 29),
)


class Cel:
    """Draw one articulated cel in actor space; signs also bake a water mirror."""

    def __init__(self, scene, actor, sx, sy, poses):
        self.scene, self.actor, self.sx, self.sy, self.poses = scene, actor, sx, sy, poses
        self.layer = 0

    def point(self, x, y):
        return x * self.sx, y * self.sy

    def next_layer(self):
        self.layer += 1
        return self.layer

    def draw(self, parent, name, color, start, *segments, edge=None):
        def mirror(coords):
            return tuple(value * (self.sy if i % 2 else self.sx) for i, value in enumerate(coords))
        return contour(self.scene, f"{self.actor}-{name}", color, mirror(start), *map(mirror, segments),
                       edge=edge, parent=parent, order=self.next_layer())

    def dot(self, parent, name, x, y, rx, ry, color):
        return oval(self.scene, f"{self.actor}-{name}", *self.point(x, y), rx, ry, color,
                    parent=parent, order=self.next_layer())

    def rig(self, name, origins, angles, lengths=None, *, flutter=0):
        node = self.scene.group(f"{self.actor}-{name}", parent=self.actor, order=self.next_layer())
        keys(self.scene, node, "x", ((p[0], xy[0]*self.sx) for p, xy in zip(self.poses, origins)))
        keys(self.scene, node, "y", ((p[0], xy[1]*self.sy) for p, xy in zip(self.poses, origins)))
        rotation = [(p[0], a*self.sx*self.sy) for p, a in zip(self.poses, angles)]
        gusts = [(f+(g-f)//2, (a+b)/2 + flutter*sin(f*.21+1.1))
                 for (f,a), (g,b) in zip(rotation, rotation[1:]) if flutter and g-f > 10]
        keys(self.scene, node, "rotation", sorted(rotation + gusts))
        if lengths is not None:
            keys(self.scene, node, "scale", ((p[0], d) for p, d in zip(self.poses, lengths)))
        return node

    def bone(self, name, starts, ends, length=100):
        angles, lengths = [], []
        for (x, y), (u, v) in zip(starts, ends):
            angle = degrees(atan2(x-u, v-y))
            if angles:
                angle = angles[-1] + (angle - angles[-1] + 180) % 360 - 180
            angles.append(angle)
            lengths.append(hypot(u-x, v-y) / length)
        return self.rig(name, starts, angles, lengths)


def limb(cel, prefix, points, palette, leg=False, rear=False):
    start, joint, end = points
    shadow, tint, lit, rim = palette
    upper = cel.bone(prefix + ("-thigh" if leg else "-sleeve"), start, joint)
    w = 39 if leg else 29
    cel.draw(upper, prefix+"-fold", shadow if rear else tint, (-w,-13),
             (4,-25,w,-7), (w+8,38,w-9,67), (w-8,102), (-w+9,109), (-w-12,38,-w,-13), edge=(INK, 6))
    cel.draw(upper, prefix+"-seam", tint if rear else lit, (-w+5,3), (4,-5,w-4,2),
             (w-5,36,w-14,66), (-w+11,84), (-w+22,35), (-w+9,53))
    lower = cel.bone(prefix + ("-shin" if leg else "-forearm"), joint, end)
    if leg:
        leather = "34334b" if rear else "463449"
        cel.draw(lower, prefix+"-gaiter", leather, (-31,-14), (30,-11), (29,39,19,89),
                 (21,100), (-20,102), (-22,80), (-32,37), edge=(INK, 6))
        cel.draw(lower, prefix+"-boot-flare", lit if not rear else tint, (-25,-5), (24,-4), (21,31), (-28,39))
        toes = cel.rig(prefix+"-foot", end, [0 if y >= -10 else (24 if rear else -22) for _, y in end])
        cel.draw(toes, prefix+"-shoe", leather, (-19,-24), (20,-23), (24,-7,33,-6),
                 (54,-2,51,12), (3,13), (-7,10), (-20,11), (-24,2), edge=(INK, 6))
        cel.draw(toes, prefix+"-sole", None, (-20,5), (3,7,51,7), edge=(rim, 4))
    else:
        cel.draw(lower, prefix+"-gauntlet", shadow if rear else tint, (-25,-10), (24,-9), (19,63),
                 (16,84,9,98), (-14,96), (-24,52), edge=(INK, 6))
        cel.draw(lower, prefix+"-cuff", lit, (-23,49), (20,43), (17,62), (-20,68), edge=(INK, 3))
        hand = cel.scene.group(f"{cel.actor}-{prefix}-closed-hand", parent=lower, order=400)
        cel.draw(hand, prefix+"-fist", "b76a60" if rear else "e39372", (-14,78),
                 (6,73,17,88), (20,111,-5,116), (-23,112,-25,95), (-14,78), edge=(INK, 5))
        cel.draw(hand, prefix+"-knuckles", None, (-16,94), (-6,87,11,93), edge=("ffd1a2", 3))
        if prefix == "leading" and palette == ORANGE:
            keys(cel.scene, hand, "opacity", [(0,1),(105,0),(124,1)], "hold")
            palm = cel.draw(lower, "salt-throwing-palm", "ffd0a4", (-14,82), (-26,91), (-31,107),
                            (-26,111), (-15,102), (-20,123), (-12,126), (-4,110), (0,128), (8,128),
                            (8,109), (19,119), (25,116), (15,94), (14,80), edge=(INK, 4))
            gate(cel.scene, palm, 105, 124)


def face(cel, head, pony, bearer, palette):
    shade, mid, light, rim = palette
    hair = "294252" if bearer else "482540"
    gleam = "588b8b" if bearer else "9d4656"
    if bearer:
        cel.draw(pony, "head-wrap-tail", shade, (-23,-101), (-70,-101,-117,-72,-161,-102),
                 (-135,-60,-76,-70), (-129,-47), (-52,-44,-45,-71,-19,-78), edge=(INK, 6))
        cel.draw(pony, "wrap-tail-hem", None, (-127,-80), (-96,-70,-61,-87), edge=(mid, 4))
    else:
        cel.draw(pony, "wind-locks", hair, (-32,-96), (-83,-155,-117,-90,-158,-95),
                 (-201,-92,-218,-123), (-210,-69,-166,-56), (-214,-44), (-167,-34,-109,-63),
                 (-124,-34), (-81,-42,-66,-64,-31,-63), edge=(INK, 6))
        cel.draw(pony, "lock-gleam", gleam, (-53,-91), (-101,-113,-154,-62,-200,-94), (-151,-63,-94,-80,-60,-72))
    cel.draw(head, "skin", "efaa85" if bearer else "f7b18a", (-48,-27), (-67,-57,-52,-108,-19,-134),
             (16,-156,54,-134,60,-94), (62,-74,60,-66), (79,-51), (63,-42), (59,-27),
             (70,-9,32,-5), (9,-9,3,16), (-28,15), (-26,-15), edge=(INK, 6))
    cel.draw(head, "jaw-shadow", "c9786d", (-43,-78), (-19,-63,-18,-39), (13,-32,35,-9),
             (13,-8,4,11), (-23,11), (-24,-19), (-45,-36,-43,-78))
    cel.draw(head, "eye-white", "fff4d6", (17,-66), (44,-80,59,-68), (50,-55,27,-51), (17,-66), edge=(INK, 3))
    cel.dot(head, "iris", 49, -66, 9, 10, "185451" if bearer else "663447")
    cel.dot(head, "eye-spark", 52, -69, 3, 4, "fff7d2")
    cel.draw(head, "brow", INK, (17,-84), (52,-82), (58,-75), (34,-77))
    cel.draw(head, "cheek-light", "ffe0ae", (31,-45), (49,-52), (58,-48), (47,-41))
    lips = cel.draw(head, "lips", None, (51,-29), (60,-34,66,-28), edge=(INK, 3))
    breath = cel.draw(head, "sharp-breath", INK, (46,-28), (58,-41,65,-31), (63,-21), (54,-25), (46,-28))
    start, end = (108,129) if bearer else (104,119)
    keys(cel.scene, lips, "opacity", [(0,1),(start,0),(end,1)], "hold")
    gate(cel.scene, breath, start, end)
    if bearer:
        cel.draw(head, "swept-crest", hair, (56,-80), (42,-104), (31,-86), (21,-113), (-3,-66),
                 (-20,-85), (-30,-47), (-48,-30), (-68,-73,-65,-109), (-87,-139), (-54,-135),
                 (-72,-169), (-28,-152), (-7,-178), (10,-155), (41,-171), (64,-133,56,-80), edge=(INK, 6))
    else:
        cel.draw(head, "razored-fringe", hair, (59,-90), (35,-101), (23,-77), (16,-99), (2,-66),
                 (-10,-93), (-26,-56), (-35,-32), (-53,-51,-56,-75), (-73,-118,-30,-146),
                 (-2,-164,52,-147,61,-123), (66,-104,59,-90), edge=(INK, 6))
    cel.draw(head, "hair-light", gleam, (-42,-110), (-24,-137,32,-145,57,-124), (27,-129,0,-117,-17,-114),
             (-14,-124), (-38,-111,-49,-90))
    cel.draw(head, "ear", "ed9a7f", (-28,-64), (-50,-76,-50,-42,-24,-40), (-24,-51), edge=(INK, 3))
    cel.draw(head, "temple-clasp", light, (-50,-99), (-23,-109), (-24,-101), (-49,-90), edge=(shade, 3))
    cel.dot(head, "ear-metal", -35, -43, 5, 5, rim)


def fighter(scene, camera, name, poses, palette, *, bearer=False, reflected=False):
    sx, sy = (-1 if bearer else 1), (-1 if reflected else 1)
    root = scene.group(name, parent=camera, order=-15 if reflected else int(not bearer))
    cel = Cel(scene, root, sx, sy, poses)
    shadow, mid, lit, rim = palette
    size = 1.08 if bearer else 1
    keys(scene, root, "x", ((p[0], p[1]) for p in poses))
    keys(scene, root, "y", ((p[0], WATERLINE + sy*p[2]) for p in poses))
    keys(scene, root, "scale", [(0, size)])
    if reflected:
        keys(scene, root, "opacity", [(0,.31),(60,.27),(70,.21),(90,.32),(116,.23),(151,.31)])
    pelvis, neck, ne, nf, fe, ff, nk, na, fk, fa = [list(p[i] for p in poses) for i in range(3, 13)]
    offset = lambda points, dx, dy: [(x+dx, y+dy) for x, y in points]
    scarf = cel.rig("wind-scarf", neck, [p[14] for p in poses], flutter=9*sx*sy)
    for i, (dy, length) in enumerate(((-7, 228), (24, 176))):
        cel.draw(scarf, f"scarf-tail-{i}", mid if i == 0 else shadow, (14,dy),
                 (-35,dy-30,-102,dy+15,-length,dy-42), (-length+29,dy-3,-length-10,dy+9),
                 (-96,dy+13,-68,dy+49,0,dy+21), edge=(INK, 5))
        cel.draw(scarf, f"scarf-rim-{i}", None, (-19,dy), (-92,dy+9,-145,dy-12,-length+19,dy-25), edge=(lit, 4))
    limb(cel, "trailing-leg", (offset(pelvis,-20,2), fk, fa), palette, leg=True, rear=True)
    limb(cel, "trailing-arm", (offset(neck,31,13), fe, ff), palette, rear=True)
    limb(cel, "leading-leg", (offset(pelvis,17,5), nk, na), palette, leg=True)
    torso = cel.bone("torso", neck, pelvis, 132)
    w = 70 if bearer else 52
    cel.draw(torso, "jacket", mid, (-w,14), (-49,-14,35,-19,w,8), (w-12,54,32,96), (54,140),
             (18,157), (-16,140), (-59,160), (-73,134), (-45,91), (-w-13,42,-w,14), edge=(INK, 7))
    cel.draw(torso, "jacket-shadow", shadow, (-w,27), (-31,55,-17,60), (2,101), (22,138),
             (-12,131), (-55,151), (-65,132), (-39,80))
    cel.draw(torso, "chest-plane", lit, (-37,6), (11,-4,52,10), (35,37), (16,62), (9,48), (-19,53))
    cel.draw(torso, "waist-wrap", "392838", (-48,90), (35,85), (45,105), (-52,112), edge=(INK, 4))
    cel.draw(torso, "waist-binding", None, (-48,97), (0,99,35,93), edge=(rim, 4))
    for i in range(3):
        cel.draw(torso, f"bodice-stud-{i}", rim, (34-4*i,29+16*i), (40-4*i,33+16*i),
                 (32-4*i,39+16*i), (28-4*i,35+16*i))
    if not bearer:
        cel.draw(torso, "dispatch-pouch", "793842", (-56,71), (-21,76), (-23,116), (-60,123), (-65,108), edge=(INK, 5))
        cel.draw(torso, "dispatch-flap", "ed995a", (-58,75), (-22,77), (-27,93), (-61,97))
    pony = cel.rig("hair-in-wind", offset(neck,3,-12), [p[13]+p[14]*.57 for p in poses], flutter=-5*sx*sy)
    head = cel.rig("face", offset(neck,3,-12), [p[13] for p in poses])
    face(cel, head, pony, bearer, palette)
    cel.draw(head, "collar", shadow, (-47,9), (-21,17,26,4), (35,18), (5,41), (-40,36), (-52,27), edge=(INK, 5))
    cel.draw(head, "collar-rim", None, (-45,18), (-3,27,25,14), edge=(lit, 5))
    if bearer:
        hammer = cel.rig("wind-hammer", nf, [p[15] for p in poses])
        cel.draw(hammer, "haft", "385865", (-52,-11), (330,-10), (332,12), (-51,13), edge=(INK, 7))
        cel.draw(hammer, "haft-inlay", None, (-43,-5), (300,-5), edge=("adf4d2", 5))
        cel.draw(hammer, "hammer-shell", "2d6271", (250,-70), (319,-89), (380,-58), (390,48),
                 (342,83), (252,59), (220,0), (250,-70), edge=(INK, 8))
        cel.draw(hammer, "hammer-facet", "7cddc1", (252,-68), (318,-81), (367,-57), (280,-36), (225,-3))
        cel.draw(hammer, "hammer-endcap", "b9f5d4", (348,-56), (377,-56), (386,44), (341,77), (336,2), edge=("314e61", 5))
        cel.draw(hammer, "hammer-coil", None, (265,37), (239,-1,291,-52,327,-22),
                 (354,12,298,54,282,23), (268,1,302,-15,310,6), edge=("b9f5d4", 7))
    limb(cel, "leading", (offset(neck,-30,17), ne, nf), palette)


def effects(scene, camera):
    rng = Random(113)
    air = scene.group("air-drawn-in-salt", parent=camera, order=4)
    miss = contour(scene, "hammer-afterimage", "a5ffebc9", (1478,213), (1169,231,866,488,833,745),
                   (882,644,1002,480,1102,401), (1193,306,1336,241,1478,213), parent=air)
    gate(scene, miss, 61, 66)
    shock = scene.group("hammer-impact-in-brine", parent=air, pivot=(836,753), order=2)
    for i, (rx, ry) in enumerate(((102,16),(158,23),(204,29))):
        contour(scene, f"brine-ring-{i}", None, (836-rx,753), (836-rx,753-ry,836+rx,753-ry,836+rx,753),
                (836+rx,753+ry,836-rx,753+ry,836-rx,753), edge=("f1fce2b5", 5-i), parent=shock)
    for i, (dx, dy) in enumerate(((-190,-89),(-138,-119),(-74,-95),(58,-133),(145,-106),(196,-57))):
        contour(scene, f"brine-fan-{i}", "e5fff0c8", (836+dx*.17,751), (836+dx*.56,742+dy*.34,836+dx,751+dy),
                (836+dx*.79,766+dy*.37,836+dx*.53,757), (836+dx*.30,763), parent=shock, order=1)
    keys(scene, shock, "scale", [(67,.44),(72,.94),(87,1.47)], "ease_out")
    keys(scene, shock, "opacity", [(67,0),(68,1),(72,.83),(87,0)], "linear")
    for i in range(15):
        # Thin asymmetrical streaks, biased toward the moving cel, not the screen edge.
        x, y = rng.randrange(350, 800), rng.randrange(432, 747)
        w = rng.randrange(105, 520)
        streak = contour(scene, f"crossing-streak-{i}", "fff1cbbd", (x,y), (x+w,y-11),
                         (x+w*.66,y+3), parent=air, order=1)
        gate(scene, streak, 62+i%3, 66+i%4)
    for i, (start, x, y, run) in enumerate(((61,496,753,188),(65,768,745,267),(70,936,759,208),(138,874,754,126))):
        tail = contour(scene, f"skid-wake-{i}", "ffebce9c", (x+run,y), (x+run*.5,y-1,x,y-28),
                       (x+run*.21,y-12,x-38,y-13), (x+run*.34,y+6,x+run,y), parent=air, order=1)
        keys(scene, tail, "x", [(start,0),(start+12,-84)], "ease_out")
        keys(scene, tail, "opacity", [(start-1,0),(start,.93),(start+13,0)], "linear")
    for name, start, x, y, color in (("hammer-spray", 68, 877, 754, "d6fff0"),
                                     ("counter-spray", 108, 1188, 434, "fff1bc")):
        group = scene.group(name, parent=air, order=3)
        keys(scene, group, "opacity", [(0,0),(start-1,0),(start,1),(start+8,.79),(start+27,0)], "linear")
        for j in range(23):
            dx, dy = rng.randint(-300, 335), rng.randint(-205, 46)
            r = rng.randint(2, 13)
            node = contour(scene, f"{name}-chip-{j}", color if j%3 else "d69291", (x-r,y), (x+r,y-r),
                           (x+2*r,y-r//2), (x+r//2,y+r), parent=group, pivot=(x,y), order=j)
            keys(scene, node, "x", [(0,0),(start,dx*.23),(start+23,dx)], "ease_out")
            keys(scene, node, "y", [(0,0),(start,dy*.23),(start+12,dy),(start+27,dy+96)], "ease_out")
            keys(scene, node, "rotation", [(0,0),(start,9*j),(start+28,220-12*j)])
    wave = scene.group("salt-counter-wave", parent=air, pivot=(981,724), order=5)
    contour(scene, "salt-wave-mass", "ffc87fba", (749,748), (988,735,1057,432,1310,363),
            (1235,445,1216,500,1184,568), (1098,738,949,791,749,748), parent=wave)
    contour(scene, "salt-wave-heart", "fff5d3", (780,750), (1015,751,1075,456,1303,382),
            (1202,467,1213,480,1165,550), (1073,691,999,798,780,750), parent=wave, order=1)
    contour(scene, "salt-wave-rim", None, (864,666), (1043,625,1036,453,1215,393),
            edge=("fff9df", 8), parent=wave, order=2)
    keys(scene, wave, "scale", [(104,.24),(108,.80),(110,1.17),(118,1.37),(127,1.55)], "ease_out")
    keys(scene, wave, "opacity", [(103,0),(104,.45),(108,.91),(111,1),(124,0)], "linear")
    burst = contour(scene, "contact-star", "fffde1", (1329,439), (1195,324), (1354,400), (1375,267),
                    (1393,405), (1630,302), (1442,439), (1524,500), (1402,468), (1350,606),
                    (1364,474), (1207,526), parent=air, order=7, pivot=(1380,438))
    keys(scene, burst, "scale", [(110,1.22),(112,.84),(114,.39)], "ease_out")
    gate(scene, burst, 110, 114)
    flash = scene.shape("contact-flash", rect((-650,-550), (3220,2180), fill=rgba("fff1c6d9")), parent=camera, order=20)
    keys(scene, flash, "opacity", [(0,0),(110,1),(111,.27),(112,.08),(113,0)], "hold")
    for i in range(19):
        x, y = rng.randrange(-200, 2000), rng.randrange(550, 1030)
        dust = oval(scene, f"drifting-salt-{i}", x, y, rng.randrange(6,24), 2, "fff3cd61", parent=air, order=-1)
        keys(scene, dust, "x", [(0,0),(191,-235-i*8)], "linear")
        keys(scene, dust, "y", [(0,0),(98,18*sin(i)),(191,-8)], "linear")


def build() -> SceneGraph:
    """Build editable vector paths, nested groups and frame-aligned motion tracks."""
    scene = SceneGraph(WIDTH, HEIGHT, duration=8, fps=FPS)
    camera = scene.group("camera", pivot=(960, 550))
    camera_poses = ((0,0,8,1.03),(32,-18,18,1.12),(54,-35,42,1.12),(60,-7,9,1.02),
                    (68,9,-12,1.08),(70,-16,14,1.09),(75,4,0,1.07),(101,-62,40,1.25),
                    (108,-99,53,1.31),(110,-124,68,1.37),(112,-85,41,1.29),(116,-111,57,1.28),
                    (125,-91,54,1.24),(150,-82,25,1.08),(191,-54,10,1.02))
    for column, channel in enumerate(("x", "y", "scale"), start=1):
        keys(scene, camera, channel, ((p[0],p[column]) for p in camera_poses))
    backdrop(scene, camera)
    for name, poses, palette, bearer in (("courier", COURIER, ORANGE, False), ("hammer-bearer", BEARER, TEAL, True)):
        fighter(scene, camera, name+"-reflection", poses, palette, bearer=bearer, reflected=True)
        fighter(scene, camera, name, poses, palette, bearer=bearer)
    effects(scene, camera)
    return scene


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new project directory for graph.json")
    parser.add_argument("--validator", type=Path, required=True, help="prebuilt validate_graph executable")
    args = parser.parse_args()
    try:
        build().save(args.output, validator=args.validator)
    except (GraphError, OSError, TypeError, ValueError) as error:
        parser.exit(1, f"error: {error}\n")
    print("Saved graph.json.")


if __name__ == "__main__":
    main()
