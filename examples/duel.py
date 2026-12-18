"""Duelo en las salinas: an eight-second, hand-drawn vector action short."""

import argparse
from math import atan2, degrees, hypot, sin, sqrt
from pathlib import Path
from random import Random

from trazempo.graph import GraphError, SceneGraph, rect

if __package__:
    from .cartoon import contour, oval, rgba, track
else:
    from cartoon import contour, oval, rgba, track

WIDTH, HEIGHT, FPS = 1920, 1080, 24
DURATION = 8
LAST_FRAME = DURATION * FPS - 1
HAMMER_MISS, HAMMER_LAND = 39, 44
CAST, CONTACT = 85, 90
WATERLINE = 766
INK = "291e36"
# Art colors: shadow, local color, lit plane, reflected rim.
ORANGE = ("8b3a48", "e8653f", "ffa255", "ffe4a4")
TEAL = ("1c384e", "247b81", "69cbbb", "d8ffd8")


def keys(scene, node, channel, values, curve="ease_in_out"):
    track(scene, node, channel, *((frame / FPS, value) for frame, value in values), curve=curve)


def sampled_keys(scene, node, channel, motion, tolerance=.75, decimals=2):
    """Keep linear spans within a subpixel/degree budget instead of storing every sample."""
    points = [(f, round(v, decimals)) for f, v in motion]

    def simplify(lo, hi):
        if hi-lo > 1:
            start, a = points[lo]
            end, b = points[hi]
            at = lambda i: abs(points[i][1] - (a+(b-a)*(points[i][0]-start)/(end-start)))
            split = max(range(lo+1, hi), key=at)
            if at(split) > tolerance:
                yield from simplify(lo, split)
                yield points[split]
                yield from simplify(split, hi)

    first, last = points[0], points[-1]
    if all(v == first[1] for _, v in points):
        if first[1] != (1 if channel == "scale" else 0):
            keys(scene, node, channel, [first], "linear")
    else:
        keys(scene, node, channel, [first, *simplify(0, len(points)-1), last], "linear")


def gate(scene, node, start, end):
    before = [(0, 0)] if start else []
    keys(scene, node, "opacity", [*before, (start, 1), (end, 0)], "hold")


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


# Frame, anchor x, lift, pelvis, neck, near elbow guide/wrist, far elbow guide/wrist,
# near knee/ankle, far knee/ankle, head tilt, scarf billow, hammer angle (bearer).
COURIER = (
    # Guard, check step, then go under the hammer rather than away from it.
    (0, 546, 0, (0,-184), (30,-310), (39,-233), (109,-227), (63,-243), (134,-272), (72,-103), (99,-9), (-64,-102), (-96,-9), -7, 7),
    (12, 579, -4, (8,-178), (43,-299), (67,-231), (124,-209), (76,-233), (119,-261), (86,-96), (108,-33), (-58,-91), (-129,-5), -12, 12),
    (24, 617, 0, (0,-181), (47,-305), (44,-229), (126,-245), (81,-242), (151,-260), (81,-101), (117,-9), (-72,-99), (-139,-9), -9, -5),
    (33, 596, 0, (-8,-136), (32,-235), (-21,-183), (-78,-166), (73,-181), (155,-158), (73,-73), (138,-9), (-72,-79), (-118,-9), 10, 13),
    (38, 632, 0, (-29,-91), (64,-124), (12,-80), (-71,-67), (130,-101), (200,-79), (-2,-31), (83,-9), (-106,-65), (-154,-9), 22, -5),
    (40, 784, -6, (-49,-75), (65,-104), (3,-62), (-88,-55), (143,-82), (215,-73), (32,-36), (115,-31), (-134,-49), (-220,-26), 19, 8),
    (42, 950, -5, (-48,-85), (60,-113), (-7,-59), (-95,-53), (137,-70), (215,-69), (27,-49), (112,-27), (-142,-64), (-231,-39), 18, 22),
    (47, 1068, 0, (-37,-104), (54,-149), (-15,-94), (-100,-67), (125,-89), (190,-93), (52,-52), (139,-9), (-104,-71), (-199,-22), 8, 4),
    (53, 1062, 0, (-13,-118), (55,-191), (-25,-147), (-100,-124), (117,-139), (185,-150), (77,-57), (145,-3), (-82,-68), (-162,-9), -5, -13),
    # Rise into a feint; pull the tossing arm back before the salt counter.
    (60, 1010, 0, (-24,-157), (7,-276), (-52,-209), (-126,-218), (59,-207), (141,-182), (57,-82), (99,-9), (-87,-78), (-122,-9), -9, 14),
    (67, 1050, -8, (0,-174), (48,-290), (79,-221), (163,-223), (10,-215), (-37,-178), (67,-95), (129,-19), (-57,-104), (-113,-9), 5, -9),
    (74, 982, 0, (-35,-156), (-7,-266), (-91,-212), (-157,-242), (58,-195), (121,-164), (48,-81), (122,-9), (-103,-79), (-145,-9), -17, -15),
    (80, 1008, 0, (-31,-146), (7,-252), (-77,-196), (-116,-153), (63,-182), (131,-162), (51,-80), (120,-9), (-106,-79), (-171,-9), -9, 2),
    (83, 1046, -13, (-10,-157), (53,-266), (22,-188), (98,-157), (37,-189), (-28,-146), (90,-93), (141,-24), (-60,-101), (-158,-9), 3, 13),
    (CAST, 1071, -23, (3,-169), (77,-288), (118,-252), (191,-294), (17,-215), (-31,-175), (104,-99), (157,-19), (-63,-107), (-151,-9), 13, 20),
    (CONTACT, 1094, -8, (7,-165), (82,-286), (124,-296), (204,-337), (31,-216), (-32,-179), (108,-98), (142,-9), (-65,-95), (-168,-9), 14, 14),
    (96, 1081, 0, (-7,-150), (59,-254), (118,-213), (181,-176), (14,-189), (-64,-164), (89,-62), (155,-9), (-63,-83), (-159,-9), 18, -15),
    # Brake, step back into guard, then let weight and cloth settle separately.
    (105, 1004, 0, (0,-159), (45,-268), (87,-205), (164,-191), (-18,-207), (-70,-162), (65,-71), (116,-9), (-54,-82), (-114,-9), -3, -6),
    (115, 921, -9, (-8,-177), (22,-297), (69,-222), (137,-199), (6,-219), (-59,-163), (53,-96), (96,-51), (-83,-91), (-159,-9), -12, 19),
    (127, 848, 0, (0,-170), (29,-286), (64,-213), (112,-167), (15,-214), (-35,-168), (62,-95), (103,-9), (-56,-83), (-95,-9), -4, 14),
    (141, 839, 0, (0,-186), (23,-317), (64,-242), (110,-202), (17,-242), (-45,-196), (62,-97), (112,-9), (-56,-95), (-86,-9), -13, -8),
    (157, 850, 0, (3,-179), (32,-304), (72,-226), (105,-173), (19,-226), (-33,-187), (63,-95), (101,-9), (-58,-91), (-101,-9), -8, 11),
    (174, 846, 0, (0,-186), (26,-313), (65,-240), (101,-189), (19,-229), (-29,-183), (62,-97), (105,-9), (-55,-96), (-97,-9), -12, 5),
    (LAST_FRAME, 846, 0, (0,-185), (24,-311), (64,-237), (98,-179), (16,-225), (-31,-190), (62,-97), (105,-9), (-56,-95), (-97,-9), -10, 1),
)
BEARER = (
    # The hammer lags the draw, leads the drop, then pulls the body into the brine.
    (0, 1364, 0, (-8,-207), (6,-369), (41,-274), (101,-235), (-45,-284), (-73,-238), (64,-107), (126,-9), (-70,-109), (-121,-9), 4, 8, -146),
    (15, 1331, -5, (-7,-212), (-1,-375), (31,-280), (103,-245), (-45,-290), (-75,-241), (62,-122), (124,-35), (-79,-112), (-98,-4), -1, 13, -151),
    (26, 1327, 0, (-8,-207), (-19,-371), (27,-287), (85,-232), (-60,-277), (-105,-220), (66,-112), (121,-9), (-69,-109), (-96,-9), 4, -5, -151),
    (30, 1347, 0, (-18,-204), (-37,-358), (-81,-253), (-115,-298), (-9,-284), (39,-230), (68,-102), (137,-9), (-80,-104), (-120,-9), 12, -9, -148),
    (33, 1362, 0, (-22,-205), (-48,-355), (-140,-316), (-131,-383), (1,-287), (64,-245), (64,-99), (144,-9), (-86,-101), (-130,-9), 18, -14, -133),
    (36, 1358, -5, (-22,-216), (8,-363), (19,-421), (106,-419), (-6,-291), (-61,-238), (67,-109), (142,-9), (-87,-107), (-151,-9), -6, 11, -66),
    (38, 1351, 0, (-10,-208), (48,-349), (76,-409), (152,-387), (66,-265), (109,-224), (100,-105), (166,-9), (-79,-107), (-154,-9), 5, 19, -34),
    (40, 1342, 0, (-7,-199), (65,-326), (108,-328), (194,-292), (101,-258), (153,-229), (116,-104), (176,-9), (-81,-93), (-147,-9), 17, 15, 2),
    (44, 1338, 0, (-11,-164), (85,-267), (114,-219), (210,-217), (120,-196), (167,-177), (111,-85), (180,-9), (-88,-84), (-159,-9), 22, -11, 33),
    (51, 1344, 0, (-6,-162), (89,-267), (121,-203), (202,-215), (110,-196), (157,-163), (114,-86), (179,-9), (-84,-84), (-153,-9), 25, -19, 32),
    (58, 1373, 0, (-6,-171), (76,-297), (111,-236), (181,-209), (125,-225), (153,-178), (113,-93), (155,-9), (-78,-86), (-125,-18), 17, 4, 28),
    (69, 1399, -5, (1,-199), (58,-332), (108,-274), (189,-260), (73,-257), (121,-207), (102,-104), (162,-21), (-69,-105), (-105,-9), 7, -12, -1),
    (76, 1388, 0, (0,-194), (86,-330), (134,-260), (193,-217), (103,-260), (168,-213), (110,-100), (170,-9), (-59,-103), (-117,-9), 13, -4, 13),
    (83, 1379, 0, (0,-207), (69,-356), (117,-289), (176,-240), (103,-271), (157,-226), (106,-105), (178,-9), (-60,-109), (-126,-9), 6, 12, 15),
    (87, 1385, 0, (-11,-213), (39,-365), (90,-299), (150,-251), (87,-284), (137,-231), (101,-108), (173,-9), (-70,-104), (-135,-9), -1, 5, 2),
    (91, 1430, 0, (-28,-216), (-59,-372), (-43,-281), (31,-258), (5,-286), (61,-237), (79,-104), (128,-9), (-96,-111), (-151,-9), -24, -16, -15),
    (97, 1506, -13, (-38,-199), (-109,-350), (-87,-265), (-32,-207), (-62,-274), (-4,-230), (56,-96), (142,-55), (-121,-91), (-173,-9), -31, -32, -40),
    (103, 1540, -5, (-26,-182), (-82,-324), (-83,-238), (-41,-198), (-41,-250), (14,-214), (48,-82), (130,-22), (-98,-89), (-177,-9), -16, -16, -49),
    (112, 1533, 0, (-18,-157), (5,-279), (-2,-205), (45,-169), (65,-210), (118,-171), (69,-73), (124,-9), (-67,-73), (-158,-9), 11, 20, -3),
    (123, 1512, 0, (-5,-164), (48,-289), (65,-205), (99,-179), (103,-205), (139,-158), (72,-84), (129,-9), (-67,-75), (-137,-9), 22, 18, 27),
    (139, 1488, 0, (0,-178), (51,-304), (69,-223), (126,-217), (83,-221), (130,-183), (72,-88), (131,-9), (-65,-85), (-126,-9), 14, -12, 31),
    (154, 1477, 0, (2,-192), (42,-332), (68,-245), (116,-223), (71,-246), (125,-205), (78,-98), (142,-9), (-65,-98), (-115,-9), 4, 12, 26),
    (175, 1484, 0, (0,-181), (53,-313), (72,-230), (128,-216), (82,-236), (134,-196), (75,-90), (135,-9), (-65,-89), (-122,-9), 10, -6, 31),
    (LAST_FRAME, 1482, 0, (0,-184), (49,-321), (66,-235), (117,-225), (78,-240), (129,-191), (75,-91), (135,-9), (-65,-88), (-122,-9), 9, 7, 29),
)


def inbetweens(poses):
    """Sample monotone cubic breakdowns: carry speed through keys, brake at reversals."""
    def blend(a, b, c, d, dt, left, right, t):
        if isinstance(b, tuple):
            return tuple(blend(*p, dt, left, right, t) for p in zip(a, b, c, d))
        speed = (c-b) / dt

        def tangent(other):
            return 2*speed*other/(speed+other) if speed*other > 0 else 0

        m0, m1 = tangent((b-a)/left), tangent((d-c)/right)
        return b + (c-b)*t*t*(3-2*t) + dt*t*(1-t)*(m0*(1-t)-m1*t)

    for i, (b, c) in enumerate(zip(poses, poses[1:])):
        a, d = poses[max(i-1, 0)], poses[min(i+2, len(poses)-1)]
        dt = c[0]-b[0]
        left, right = max(1, b[0]-a[0]), max(1, d[0]-c[0])
        for f in range(b[0], c[0]):
            yield (f, *blend(a[1:], b[1:], c[1:], d[1:], dt, left, right, (f-b[0])/dt))
    yield poses[-1]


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

    def rig(self, name, origins, angles, lengths=None, *, flutter=0, parent=None, exposures=None):
        node = self.scene.group(f"{self.actor}-{name}", parent=parent or self.actor, order=self.next_layer())
        if origins is not None:
            for axis, component, sign in (("x", 0, self.sx), ("y", 1, self.sy)):
                if exposures is None:
                    sampled_keys(self.scene, node, axis, ((p[0], xy[component]*sign) for p, xy in zip(self.poses, origins)))
                else:
                    keys(self.scene, node, axis, ((f, round(xy[component]*sign))
                                                   for f, xy in zip(exposures, origins)), "hold")
        if exposures is not None and len(angles) == len(exposures):
            keys(self.scene, node, "rotation", ((f, round(a*self.sx*self.sy))
                                                 for f, a in zip(exposures, angles)), "hold")
        else:
            rotation = ((p[0], a*self.sx*self.sy + flutter*(.7*sin(p[0]*.21+1.1) + .3*sin(p[0]*.43)))
                        for p, a in zip(self.poses, angles))
            sampled_keys(self.scene, node, "rotation", rotation)
        if lengths is not None:
            sampled_keys(self.scene, node, "scale", ((p[0], d) for p, d in zip(self.poses, lengths)), .006, 3)
        return node

    def bone(self, name, starts, ends, length=100):
        lengths = [hypot(x-u, y-v)/length for (x,y), (u,v) in zip(starts, ends)]
        return self.rig(name, starts, aiming((u-x, v-y) for (x,y), (u,v) in zip(starts, ends)), lengths)


def aiming(vectors):
    angles = []
    for x, y in vectors:
        angle = degrees(atan2(-x, y))
        if angles:
            angle = angles[-1] + (angle - angles[-1] + 180) % 360 - 180
        angles.append(angle)
    return angles


def leg(cel, prefix, points, palette, rear=False):
    start, joint, end = points
    shadow, tint, lit, rim = palette
    upper = cel.bone(prefix+"-thigh", start, joint)
    w = 39
    cel.draw(upper, prefix+"-fold", shadow if rear else tint, (-w,-13),
             (4,-25,w,-7), (w+8,38,w-9,67), (w-8,102), (-w+9,109), (-w-12,38,-w,-13), edge=(INK, 6))
    cel.draw(upper, prefix+"-seam", tint if rear else lit, (-w+5,3), (4,-5,w-4,2),
             (w-5,36,w-14,66), (-w+11,84), (-w+22,35), (-w+9,53))
    lower = cel.bone(prefix+"-shin", joint, end)
    leather = "34334b" if rear else "463449"
    cel.draw(lower, prefix+"-gaiter", leather, (-31,-14), (30,-11), (29,39,19,89),
             (21,100), (-20,102), (-22,80), (-32,37), edge=(INK, 6))
    cel.draw(lower, prefix+"-boot-flare", lit if not rear else tint, (-25,-5), (24,-4), (21,31), (-28,39))
    toes = cel.rig(prefix+"-foot", end, [max(0, min(1, (-9-y)/24))*(24 if rear else -22) for _, y in end])
    cel.draw(toes, prefix+"-shoe", leather, (-19,-24), (20,-23), (24,-7,33,-6),
             (54,-2,51,12), (3,13), (-7,10), (-20,11), (-24,2), edge=(INK, 6))
    cel.draw(toes, prefix+"-sole", None, (-20,5), (3,7,51,7), edge=(rim, 4))


def arm_layout(shoulder, guide, wrist, upper, lower):
    """Bound the reach; use the elbow guide to choose bend and screen foreshortening."""
    sx, sy = shoulder
    x, y = wrist[0]-sx, wrist[1]-sy
    distance = hypot(x, y)
    dx, dy = (x/distance, y/distance) if distance else (0, 1)
    bend = dx*(guide[1]-sy) - dy*(guide[0]-sx)
    bend = max(-1, min(1, bend/24))
    reach = max((upper+lower)*(.77-.15*abs(bend)), min((upper+lower)*.989, distance))
    along = (reach*reach + upper*upper - lower*lower)/(2*reach)
    rise = sqrt(upper*upper - along*along)*bend
    return (dx*along-dy*rise, dy*along+dx*rise), (dx*reach, dy*reach)


def ink_arm(cel, root, prefix, f, end, elbow, wrist, palette, shoulder_width, rear):
    """One closed shoulder-to-wrist drawing, with tangents carried around the elbow."""
    ex, ey = elbow
    wx, wy = wrist
    a, b = hypot(ex, ey), hypot(wx-ex, wy-ey)
    u, v = (ex/a, ey/a), ((wx-ex)/b, (wy-ey)/b)
    tx, ty = u[0]+v[0], u[1]+v[1]
    length = hypot(tx, ty)
    tangent = tx/length, ty/length
    turn = u[0]*v[1]-u[1]*v[0]
    shadow, mid, *_ = palette

    def at(point, axis, advance, across):
        x, y = point
        dx, dy = axis
        return round(x+dx*advance-dy*across), round(y+dy*advance+dx*across)

    s, e, w = (0, 0), elbow, wrist
    sides = []
    for side in (1, -1):
        # The inside gathers at the bend; the outside rolls over the point of the elbow.
        joint_width = 20 + 7*max(0, side*turn) - 2*max(0, -side*turn)
        sides.append((at(s, u, 0, side*shoulder_width), at(s, u, a*.44, side*(shoulder_width+3)),
                      at(e, tangent, 0, side*joint_width), at(e, tangent, a*.27, side*joint_width),
                      at(e, tangent, -a*.30, side*joint_width), at(w, v, -b*.45, side*17),
                      at(w, v, 2, side*12)))
    p, q = sides
    outline = cel.draw(root, f"{prefix}-outline-{f}", shadow if rear else mid, p[0],
                       (*p[1], *p[4], *p[2]), (*p[3], *p[5], *p[6]), q[6],
                       (*q[5], *q[3], *q[2]), (*q[4], *q[1], *q[0]),
                       (*at(s, u, -29, 0), *p[0]), edge=(INK, 6))
    gate(cel.scene, outline, f, end)
    return v


def arm(cel, prefix, neck, pelvis, guides, wrists, palette, *, rear=False, bearer=False):
    # Evaluate the attachment in the jacket's frame; its scale and lean also move the shoulder.
    shoulder_x = (1 if rear else -1)*(38 if bearer else 30)
    shoulders = [(x + ((v-y)*shoulder_x + (u-x)*16)/132, y + (-(u-x)*shoulder_x + (v-y)*16)/132)
                 for (x,y), (u,v) in zip(neck, pelvis)]
    root = cel.rig(prefix+"-shoulder", shoulders, [0]*len(shoulders))
    # V3 holds static paths, so save the densest drawings for the swing and counter.
    frames = [*range(0, 30, 3), *range(30, 36, 2), *range(36, 46), *range(46, 82, 2),
              *range(82, 96), *range(96, 138, 2), *range(138, LAST_FRAME+1, 4)]
    hands, directions, upper = [], [], []
    for f, end in zip(frames, frames[1:]+[LAST_FRAME+1]):
        elbow, wrist = arm_layout(shoulders[f], guides[f], wrists[f], 92 if bearer else 84, 78 if bearer else 73)
        vx, vy = ink_arm(cel, root, prefix, f, end, elbow, wrist, palette, 29 if bearer else 24, rear)
        hands.append((wrist[0]+11*vx, wrist[1]+11*vy))
        directions.append((vx, vy))
        upper.append(elbow)
    plane = cel.rig(prefix+"-shoulder-plane", None, aiming(upper), parent=root, exposures=frames)
    cel.draw(plane, prefix+"-cloth-light", palette[1 if rear else 2], (-13,0),
             (-24,21,-14,40), (-6,49), (2,21,6,3), (-7,-7,-13,0))
    return root, frames, hands, aiming(directions)


def hand(cel, prefix, arm_pose, *, rear=False, throws=False, grip=None):
    shoulder, frames, positions, angles = arm_pose
    if grip is not None:
        rig = cel.scene.group(f"{cel.actor}-{prefix}-grip", parent=grip, order=cel.next_layer())
        # The shaft runs along local X underneath these closed fingers. Share its exact pivot and roll.
        cel.draw(rig, prefix+"-grip-fingers", "dc936e", (-16,-13), (-8,-22,8,-21,13,-13),
                 (21,-9,19,6), (17,16,7,16), (-2,20,-13,13), (-20,9,-19,-5,-16,-13), edge=(INK, 5))
        cel.draw(rig, prefix+"-thumb", "f4bc92", (-14,-8), (-11,-18,3,-16,7,-10),
                 (11,-6,7,-2), (-1,-8,-10,0), edge=("965e5b", 3))
        cel.draw(rig, prefix+"-grip-fold", None, (12,-3), (4,1,12,10), edge=("965e5b", 3))
        return
    rig = cel.rig(prefix+"-hand", positions, angles, parent=shoulder, exposures=frames)
    fist = cel.draw(rig, prefix+"-fist", "b76a60" if rear else "e39372", (-12,-14),
                    (6,-20,15,-8), (21,11,6,16), (-4,22,-17,13), (-22,2,-12,-14), edge=(INK, 5))
    gleam = cel.draw(rig, prefix+"-knuckles", None, (-13,1), (-6,-7,10,-3), edge=("ffd1a2", 3))
    if throws:
        start, stop = CAST-2, CONTACT+13
        for node in (fist, gleam):
            keys(cel.scene, node, "opacity", [(0,1),(start,0),(stop,1)], "hold")
        palm = cel.draw(rig, "salt-throwing-palm", "ffd0a4", (-11,-16), (-22,-7), (-26,8),
                        (-20,12), (-11,4), (-16,22), (-9,25), (-2,10), (0,27), (7,27),
                        (8,10), (17,20), (24,15), (14,-4), (12,-16), edge=(INK, 4))
        gate(cel.scene, palm, start, stop)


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
    start, end = (CONTACT, CONTACT+19) if bearer else (CAST-2, CONTACT+11)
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
    sampled_keys(scene, root, "x", ((p[0], p[1]) for p in poses))
    sampled_keys(scene, root, "y", ((p[0], WATERLINE + sy*p[2]) for p in poses))
    keys(scene, root, "scale", [(0, size)])
    if reflected:
        keys(scene, root, "opacity", [(0,.31),(HAMMER_MISS,.28),(HAMMER_LAND+5,.21),
                                     (67,.32),(CONTACT+5,.23),(136,.31)])
    pelvis, neck, ne, nf, fe, ff, nk, na, fk, fa = [list(p[i] for p in poses) for i in range(3, 13)]
    offset = lambda points, dx, dy: [(x+dx, y+dy) for x, y in points]
    scarf = cel.rig("wind-scarf", neck, [p[14] for p in poses], flutter=9*sx*sy)
    for i, (dy, length) in enumerate(((-7, 228), (24, 176))):
        cel.draw(scarf, f"scarf-tail-{i}", mid if i == 0 else shadow, (14,dy),
                 (-35,dy-30,-102,dy+15,-length,dy-42), (-length+29,dy-3,-length-10,dy+9),
                 (-96,dy+13,-68,dy+49,0,dy+21), edge=(INK, 5))
        cel.draw(scarf, f"scarf-rim-{i}", None, (-19,dy), (-92,dy+9,-145,dy-12,-length+19,dy-25), edge=(lit, 4))
    leg(cel, "trailing-leg", (offset(pelvis,-20,2), fk, fa), palette, rear=True)
    far_arm = arm(cel, "trailing-arm", neck, pelvis, fe, ff, palette, rear=True, bearer=bearer)
    hand(cel, "trailing-arm", far_arm, rear=True)
    leg(cel, "leading-leg", (offset(pelvis,17,5), nk, na), palette)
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
    head_anchor = cel.rig("head-anchor", offset(neck,3,-12), [0]*len(poses))
    pony = cel.rig("hair-in-wind", None, [p[13]+p[14]*.57 for p in poses], flutter=-5*sx*sy, parent=head_anchor)
    head = cel.rig("face", None, [p[13] for p in poses], parent=head_anchor)
    face(cel, head, pony, bearer, palette)
    cel.draw(head, "collar", shadow, (-47,9), (-21,17,26,4), (35,18), (5,41), (-40,36), (-52,27), edge=(INK, 5))
    cel.draw(head, "collar-rim", None, (-45,18), (-3,27,25,14), edge=(lit, 5))
    near_arm = arm(cel, "leading", neck, pelvis, ne, nf, palette, bearer=bearer)
    hammer = None
    if bearer:
        shoulder, frames, positions, _ = near_arm
        hammer = cel.rig("wind-hammer", positions, [p[15] for p in poses], parent=shoulder, exposures=frames)
        cel.draw(hammer, "haft", "385865", (-52,-11), (330,-10), (332,12), (-51,13), edge=(INK, 7))
        cel.draw(hammer, "haft-inlay", None, (-43,-5), (300,-5), edge=("adf4d2", 5))
        cel.draw(hammer, "hammer-shell", "2d6271", (250,-70), (319,-89), (380,-58), (390,48),
                 (342,83), (252,59), (220,0), (250,-70), edge=(INK, 8))
        cel.draw(hammer, "hammer-facet", "7cddc1", (252,-68), (318,-81), (367,-57), (280,-36), (225,-3))
        cel.draw(hammer, "hammer-endcap", "b9f5d4", (348,-56), (377,-56), (386,44), (341,77), (336,2), edge=("314e61", 5))
        cel.draw(hammer, "hammer-coil", None, (265,37), (239,-1,291,-52,327,-22),
                 (354,12,298,54,282,23), (268,1,302,-15,310,6), edge=("b9f5d4", 7))
    hand(cel, "leading", near_arm, throws=not bearer, grip=hammer)


def effects(scene, camera):
    rng = Random(113)
    air = scene.group("air-drawn-in-salt", parent=camera, order=4)
    # Expose the trail in sections behind the head, never ahead of the impact.
    high = contour(scene, "hammer-afterimage", "a5ffeb8c", (1417,-2), (1153,-29,959,67,818,322),
                   (936,190,1102,19,1417,-2), parent=air)
    gate(scene, high, HAMMER_MISS-1, HAMMER_MISS+1)
    middle = contour(scene, "hammer-afterimage-middle", "a5ffebac", (1021,71), (853,165,764,387,798,557),
                     (815,400,897,216,1021,71), parent=air)
    gate(scene, middle, HAMMER_MISS+1, HAMMER_MISS+3)
    low = contour(scene, "hammer-afterimage-low", "a5ffeba2", (864,221), (771,368,751,588,825,746),
                  (797,602,784,447,864,221), parent=air)
    gate(scene, low, HAMMER_MISS+3, HAMMER_LAND+1)
    shock = scene.group("hammer-impact-in-brine", parent=air, pivot=(836,753), order=2)
    for i, (rx, ry) in enumerate(((102,16),(158,23),(204,29))):
        contour(scene, f"brine-ring-{i}", None, (836-rx,753), (836-rx,753-ry,836+rx,753-ry,836+rx,753),
                (836+rx,753+ry,836-rx,753+ry,836-rx,753), edge=("f1fce2b5", 5-i), parent=shock)
    for i, (dx, dy) in enumerate(((-190,-89),(-138,-119),(-74,-95),(58,-133),(145,-106),(196,-57))):
        contour(scene, f"brine-fan-{i}", "e5fff0c8", (836+dx*.17,751), (836+dx*.56,742+dy*.34,836+dx,751+dy),
                (836+dx*.79,766+dy*.37,836+dx*.53,757), (836+dx*.30,763), parent=shock, order=1)
    keys(scene, shock, "scale", [(HAMMER_LAND,.44),(HAMMER_LAND+4,.94),(HAMMER_LAND+18,1.47)], "ease_out")
    keys(scene, shock, "opacity", [(HAMMER_LAND-1,0),(HAMMER_LAND,1),(HAMMER_LAND+4,.83),(HAMMER_LAND+18,0)], "linear")
    for i in range(15):
        # Thin asymmetrical streaks, biased toward the moving cel, not the screen edge.
        x, y = rng.randrange(350, 800), rng.randrange(432, 747)
        w = rng.randrange(105, 520)
        streak = contour(scene, f"crossing-streak-{i}", "fff1cbbd", (x,y), (x+w,y-11),
                         (x+w*.66,y+3), parent=air, order=1)
        gate(scene, streak, HAMMER_MISS+i%3, HAMMER_LAND+i%4)
    for i, (start, x, y, run) in enumerate(((HAMMER_MISS,496,753,188),(42,768,745,267),
                                            (47,936,759,208),(115,880,754,126))):
        tail = contour(scene, f"skid-wake-{i}", "ffebce9c", (x+run,y), (x+run*.5,y-1,x,y-28),
                       (x+run*.21,y-12,x-38,y-13), (x+run*.34,y+6,x+run,y), parent=air, order=1)
        keys(scene, tail, "x", [(start,0),(start+12,-84)], "ease_out")
        keys(scene, tail, "opacity", [(start-1,0),(start,.93),(start+13,0)], "linear")
    for name, start, x, y, color in (("hammer-spray", HAMMER_LAND, 877, 754, "d6fff0"),
                                     ("counter-spray", CAST+1, 1258, 437, "fff1bc")):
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
    keys(scene, wave, "scale", [(CAST-2,.28),(CAST,.76),(CONTACT,1.17),(CONTACT+7,1.37),(CONTACT+14,1.55)], "ease_out")
    keys(scene, wave, "opacity", [(CAST-2,0),(CAST,.78),(CONTACT,.94),(CONTACT+2,.82),(CONTACT+12,0)], "linear")
    burst = contour(scene, "contact-star", "fffde1", (1329,439), (1195,324), (1354,400), (1375,267),
                    (1393,405), (1630,302), (1442,439), (1524,500), (1402,468), (1350,606),
                    (1364,474), (1207,526), parent=air, order=7, pivot=(1380,438))
    keys(scene, burst, "scale", [(CONTACT,1.02),(CONTACT+1,.74),(CONTACT+4,.34)], "ease_out")
    gate(scene, burst, CONTACT, CONTACT+4)
    flash = scene.shape("contact-flash", rect((-650,-550), (3220,2180), fill=rgba("fff1c6a6")), parent=camera, order=20)
    keys(scene, flash, "opacity", [(0,0),(CONTACT,1),(CONTACT+1,.22),(CONTACT+2,0)], "hold")
    for i in range(19):
        x, y = rng.randrange(-200, 2000), rng.randrange(550, 1030)
        dust = oval(scene, f"drifting-salt-{i}", x, y, rng.randrange(6,24), 2, "fff3cd61", parent=air, order=-1)
        keys(scene, dust, "x", [(0,0),(LAST_FRAME,-235-i*8)], "linear")
        keys(scene, dust, "y", [(0,0),(98,18*sin(i)),(LAST_FRAME,-8)], "linear")


def build() -> SceneGraph:
    """Build editable vector paths, nested groups and frame-aligned motion tracks."""
    scene = SceneGraph(WIDTH, HEIGHT, duration=DURATION, fps=FPS)
    camera = scene.group("camera", pivot=(960, 550))
    camera_poses = ((0,0,8,1.03),(24,-9,18,1.09),(34,-8,58,.94),(36,-8,67,.94),(40,-1,4,1.02),
                    (HAMMER_LAND,9,-12,1.08),(46,-16,14,1.09),(51,4,0,1.08),(69,-51,35,1.20),
                    (83,-76,47,1.24),(CONTACT,-116,62,1.32),(92,-83,40,1.27),(98,-124,55,1.26),
                    (108,-94,53,1.24),(131,-76,24,1.10),(LAST_FRAME,-54,10,1.02))
    camera_samples = tuple(inbetweens(camera_poses))
    for column, channel in enumerate(("x", "y", "scale"), start=1):
        sampled_keys(scene, camera, channel, ((p[0],p[column]) for p in camera_samples),
                     .002 if channel == "scale" else .6, 3 if channel == "scale" else 2)
    backdrop(scene, camera)
    for name, poses, palette, bearer in (("courier", COURIER, ORANGE, False), ("hammer-bearer", BEARER, TEAL, True)):
        samples = tuple(inbetweens(poses))
        fighter(scene, camera, name+"-reflection", samples, palette, bearer=bearer, reflected=True)
        fighter(scene, camera, name, samples, palette, bearer=bearer)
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
