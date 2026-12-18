"""Duelo en las salinas: the first attack, restaged as a two-second silhouette study.

Use zero-based frames and canvas-space pixels. The white floor is implicit at
FLOOR: flat soles and the striking face describe it without a line or effects.
KEY_POSES is the acting reference; sample_poses() supplies the inbetweens.
"""

import argparse
from dataclasses import dataclass
from math import atan2, cos, degrees, hypot, radians, sin
from pathlib import Path
from typing import NamedTuple

from trazempo.graph import GraphError, SceneGraph, rect

if __package__:
    from .cartoon import contour, rgba
    from .duel import aiming, inbetweens, sampled_keys
else:
    from cartoon import contour, rgba
    from duel import aiming, inbetweens, sampled_keys

WIDTH, HEIGHT, FPS, FRAMES = 1920, 1080, 24, 48
FLOOR = 868
SOLE = FLOOR - 22
BLACK, COAL, SLATE = "141414", "2b2b2b", "505050"
Point = tuple[float, float]

# Hammer-local solid silhouette. The (373,-68)–(399,-48) chamfer is flat
# against the invisible stage at impact; its world-space height sets the grip.
HAMMER_HEAD = ((246, -46), (270, -68), (373, -68), (399, -48),
               (399, 49), (375, 66), (270, 66), (246, 46))
IMPACT_ANGLE = -180 - degrees(atan2(20, 26))
IMPACT_Y = FLOOR - max(x*sin(radians(IMPACT_ANGLE)) + y*cos(radians(IMPACT_ANGLE))
                       for x, y in HAMMER_HEAD)


class Body(NamedTuple):
    hip: Point
    collar: Point
    tilt: float
    near_knee: Point
    near_ankle: Point
    far_knee: Point
    far_ankle: Point
    near_elbow: Point
    near_hand: Point
    far_elbow: Point
    far_hand: Point


class HammerBearer(NamedTuple):
    hip: Point
    collar: Point
    tilt: float
    near_knee: Point
    near_ankle: Point
    far_knee: Point
    far_ankle: Point
    near_elbow: Point
    grip: Point
    far_elbow: Point
    hammer_angle: float


@dataclass(frozen=True)
class Pose:
    frame: int
    name: str
    courier: Body
    bearer: HammerBearer
    scarf_tip: Point


# Near leg leads. In each pose the first line is the spine and head, the
# second is the leg silhouette, and the third is the arm silhouette. Feet
# intentionally repeat world-space coordinates through their support beats.
# The courier shows forward intent, then drops back onto the far sole instead
# of crossing the strike lane. That leaves a white slit in the impact drawing.
KEY_POSES = (
    Pose(0, "read",
         Body((514, 648), (546, 514), -7,
              (598, 738), (609, SOLE), (454, 738), (410, SOLE),
              (535, 611), (629, 545), (632, 615), (686, 577)),
         HammerBearer((1368, 640), (1340, 467), 3,
                      (1228, 732), (1196, SOLE), (1444, 732), (1496, SOLE),
                      (1440, 535), (1460, 587), (1332, 589), -30), (338, 552)),
    Pose(7, "measure",
         Body((495, 646), (509, 508), -12,
              (575, 733), (609, SOLE), (439, 738), (410, SOLE),
              (493, 599), (582, 533), (593, 614), (654, 580)),
         HammerBearer((1395, 635), (1429, 461), 8,
                      (1280, 721), (1168, 821), (1480, 726), (1496, SOLE),
                      (1494, 504), (1493, 554), (1384, 544), -48), (317, 532)),
    Pose(13, "loaded",
         Body((520, 672), (552, 541), 3,
              (613, 740), (609, SOLE), (448, 752), (410, SOLE),
              (503, 620), (574, 539), (623, 641), (700, 590)),
         HammerBearer((1387, 662), (1450, 502), 19,
                      (1249, 728), (1148, SOLE), (1493, 746), (1496, SOLE),
                      (1556, 470), (1490, 490), (1418, 578), -63), (330, 565)),
    Pose(18, "crown",
         Body((556, 688), (617, 570), 13,
              (637, 749), (609, SOLE), (471, 748), (410, SOLE),
              (568, 657), (646, 613), (694, 645), (724, 580)),
         HammerBearer((1376, 633), (1435, 453), 22,
                      (1242, 713), (1148, SOLE), (1489, 737), (1496, SOLE),
                      (1534, 398), (1458, 466), (1516, 552), -82), (374, 601)),
    Pose(22, "commit",
         Body((552, 711), (642, 615), 20,
              (644, 763), (609, SOLE), (467, 765), (406, 828),
              (584, 696), (655, 677), (711, 683), (720, 622)),
         HammerBearer((1327, 621), (1355, 437), 8,
                      (1202, 710), (1148, SOLE), (1454, 722), (1496, SOLE),
                      (1412, 357), (1345, 458), (1419, 534), -108), (430, 616)),
    Pose(25, "falling-arc",
         Body((525, 741), (618, 660), 51,
              (631, 769), (609, SOLE), (438, 772), (380, 823),
              (552, 732), (512, 683), (683, 735), (709, 669)),
         HammerBearer((1298, 627), (1265, 450), -8,
                      (1185, 717), (1148, SOLE), (1447, 719), (1496, SOLE),
                      (1276, 350), (1250, 434), (1380, 485), -137), (407, 639)),
    Pose(27, "duck-under",
         Body((480, 749), (584, 697), 37,
              (602, 777), (609, SOLE), (379, 774), (352, SOLE),
              (512, 765), (459, 726), (653, 770), (683, 714)),
         HammerBearer((1283, 642), (1202, 480), -20,
                      (1178, 724), (1148, SOLE), (1431, 726), (1496, SOLE),
                      (1169, 405), (1174, 481), (1270, 552), -164), (376, 658)),
    Pose(30, "catch-the-step",
         Body((431, 756), (534, 726), 21,
              (567, 779), (609, SOLE), (359, 788), (352, SOLE),
              (452, 778), (392, 744), (603, 784), (652, 751)),
         HammerBearer((1266, 658), (1191, 517), -29,
                      (1164, 733), (1148, SOLE), (1424, 737), (1496, SOLE),
                      (1117, 483), (1070, 545), (1223, 581), -198), (343, 687)),
    Pose(32, "ground-impact",
         Body((418, 764), (521, 737), 14,
              (557, 781), (609, SOLE), (353, 797), (352, SOLE),
              (431, 789), (373, 755), (584, 791), (632, 747)),
         HammerBearer((1244, 676), (1171, 545), -29,
                      (1142, 744), (1148, SOLE), (1418, 749), (1496, SOLE),
                      (1087, 521), (1073, IMPACT_Y), (1211, 609), IMPACT_ANGLE), (329, 708)),
    Pose(34, "absorb",
         Body((431, 754), (525, 714), 1,
              (559, 777), (609, SOLE), (360, 786), (352, SOLE),
              (439, 769), (387, 727), (596, 766), (635, 711)),
         HammerBearer((1250, 697), (1187, 581), -36,
                      (1146, 758), (1148, SOLE), (1413, 756), (1496, SOLE),
                      (1094, 563), (1085, IMPACT_Y), (1217, 645), IMPACT_ANGLE), (339, 716)),
    Pose(37, "rebound",
         Body((458, 727), (541, 662), -6,
              (579, 768), (593, 829), (371, 771), (352, SOLE),
              (470, 719), (446, 664), (624, 718), (656, 650)),
         HammerBearer((1272, 701), (1195, 562), -31,
                      (1159, 755), (1148, SOLE), (1405, 746), (1472, 835),
                      (1097, 534), (1126, 584), (1250, 621), -207), (360, 711)),
    Pose(40, "check-back",
         Body((485, 707), (544, 603), -11,
              (564, 764), (581, SOLE), (393, 775), (352, SOLE),
              (503, 692), (512, 619), (622, 669), (650, 601)),
         HammerBearer((1292, 677), (1242, 520), -20,
                      (1167, 744), (1148, SOLE), (1397, 750), (1434, SOLE),
                      (1147, 529), (1177, 566), (1310, 588), -193), (368, 679)),
    Pose(44, "recovery",
         Body((499, 680), (528, 548), -9,
              (561, 748), (581, SOLE), (403, 750), (352, SOLE),
              (524, 645), (580, 579), (608, 619), (667, 570)),
         HammerBearer((1293, 651), (1282, 482), -10,
                      (1177, 733), (1148, SOLE), (1398, 739), (1434, SOLE),
                      (1187, 551), (1223, 548), (1360, 534), -173), (354, 617)),
    Pose(47, "reset",
         Body((501, 674), (528, 540), -5,
              (564, 743), (581, SOLE), (407, 748), (352, SOLE),
              (526, 632), (587, 569), (604, 612), (658, 566)),
         HammerBearer((1288, 644), (1291, 474), -7,
                      (1174, 734), (1148, SOLE), (1391, 734), (1434, SOLE),
                      (1205, 562), (1231, 541), (1360, 523), -163), (343, 578)),
)


def sample_poses():
    """Yield frame-aligned breakdowns, retaining the labels on authored poses."""
    names = {pose.frame: pose.name for pose in KEY_POSES}
    table = [(p.frame, p.courier, p.bearer, p.scarf_tip) for p in KEY_POSES]
    for frame, courier, bearer, scarf in inbetweens(table):
        yield Pose(frame, names.get(frame, ""), Body(*courier), HammerBearer(*bearer), scarf)


def _offset(point, dx, dy):
    return point[0] + dx, point[1] + dy


def _rotate(point, angle):
    x, y = point
    a = radians(angle)
    return x*cos(a) - y*sin(a), x*sin(a) + y*cos(a)


class _Ink:
    """Draw cut-paper shapes onto keyed rigid or foreshortened pieces."""

    def __init__(self, scene, name, *, order=0):
        self.scene = scene
        self.root = scene.group(name, order=order)
        self.order = 0

    def rig(self, name, origins, *, angles=None, scales=None):
        self.order += 1
        node = self.scene.group(f"{self.root}-{name}", parent=self.root, order=self.order)
        for channel, axis in (("x", 0), ("y", 1)):
            sampled_keys(self.scene, node, channel, enumerate(p[axis] for p in origins), .035, 3)
        if angles is not None:
            sampled_keys(self.scene, node, "rotation", enumerate(angles), .025, 4)
        if scales is not None:
            sampled_keys(self.scene, node, "scale", enumerate(scales), .0004, 5)
        return node

    def piece(self, name, starts, ends, length=100):
        vectors = [(x-a, y-b) for (a, b), (x, y) in zip(starts, ends)]
        return self.rig(name, starts, angles=aiming(vectors),
                        scales=[hypot(*v)/length for v in vectors])

    def draw(self, parent, name, color, start, *segments, face=1):
        self.order += 1

        def mirror(coords):
            return tuple(v if i % 2 else face*v for i, v in enumerate(coords))

        return contour(self.scene, f"{parent}-{name}", color, mirror(start), *map(mirror, segments),
                       parent=parent, order=self.order)


def _leg(ink, name, hips, knees, ankles, facing, tone, bulk):
    thigh = ink.piece(name+"-thigh", hips, knees)
    w = 30*bulk
    ink.draw(thigh, "trouser", tone, (-w, 0), (-w*.3, -17, w, -7),
             (w*1.12, 42, w*.74, 78), (w*.64, 108), (-w*.59, 110),
             (-w*.86, 69, -w, 0))
    shin = ink.piece(name+"-shin", knees, ankles)
    ink.draw(shin, "gaiter", tone, (-w*.65, -13), (w*.72, -10),
             (w*.70, 39, w*.45, 71), (w*.51, 105), (-w*.53, 107),
             (-w*.64, 76, -w*.73, 32, -w*.65, -13))
    boot = ink.rig(name+"-boot", ankles)
    ink.draw(boot, "flat-sole", tone, (-20*bulk, -24), (19*bulk, -22),
             (20*bulk, -4, 41*bulk, 2), (50*bulk, 9, 48*bulk, 20),
             (42*bulk, 22), (-23*bulk, 22), (-25*bulk, 15, -20*bulk, -24), face=facing)


def _arm(ink, name, shoulders, elbows, hands, tone, bulk, *, fist=True):
    upper = ink.piece(name+"-upper", shoulders, elbows)
    w = 22*bulk
    ink.draw(upper, "sleeve", tone, (-w, -10), (-w*.3, -22, w, -11),
             (w*1.12, 30, w*.71, 107), (-w*.65, 110), (-w*.97, 46, -w, -10))
    lower = ink.piece(name+"-lower", elbows, hands)
    ink.draw(lower, "bracer", tone, (-w*.75, -9), (w*.72, -10),
             (w*.69, 52, w*.48, 98), (-w*.48, 103), (-w*.61, 60, -w*.75, -9))
    if fist:
        glove = ink.rig(name+"-hand", hands)
        ink.draw(glove, "mitt", tone, (-12, -11), (-2, -21, 13, -14),
                 (21, -7, 16, 6), (12, 18, -4, 16), (-15, 14, -12, -11))


def _scarf(ink, collars, tips):
    # One tapered contour tracks the line behind the courier; no duplicate
    # silhouettes or trails. Its axis may reverse on the check back.
    scarf = ink.piece("scarf", collars, tips, 160)
    ink.draw(scarf, "split-tail", COAL, (-14, -13), (-21, 21, 3, 49, -8, 81),
             (-22, 113, -5, 138, -13, 163), (2, 150), (15, 158),
             (9, 132, 26, 98, 19, 76), (9, 45, 26, 18, 15, -8), (0, -23, -14, -13))


def _head(ink, collars, tilts, tone, *, bearer):
    head = ink.rig("head", [_offset(p, 0, -9) for p in collars], angles=tilts)

    if bearer:
        ink.draw(head, "profile", tone, (-26, 21), (-32, -15), (-50, -30),
                 (-54, -66), (-47, -61), (-63, -95), (-38, -87),
                 (-39, -107), (-10, -94), (19, -105, 42, -78), (44, -57),
                 (57, -39), (44, -34), (44, -16), (19, -9), (20, 16),
                 (-3, 26, -26, 21), face=-1)
    else:
        ink.draw(head, "profile", tone, (-24, 12), (-22, -12),
                 (-49, -37, -35, -58), (-57, -56), (-38, -70, -26, -76),
                 (-5, -91, 24, -77), (36, -67, 33, -48), (46, -36),
                 (34, -31), (36, -20, 24, -15), (9, -12), (12, 14),
                 (-7, 22, -24, 12))


def _fighter(scene, poses, *, bearer):
    name, face, main, far, bulk = ("hammer-bearer", -1, COAL, BLACK, 1.24) if bearer else (
        "courier", 1, BLACK, SLATE, 1)
    ink = _Ink(scene, name)
    hips, collars, tilts, nk, na, fk, fa, ne, hand, fe, last = zip(*poses)
    offset = lambda points, dx, dy: [_offset(p, dx, dy) for p in points]
    if bearer:
        fh = [_offset(p, *_rotate((-65, 0), angle)) for p, angle in zip(hand, last)]
    else:
        fh = last
    _leg(ink, "far", offset(hips, -15*face, 0), fk, fa, face, far, bulk)
    _arm(ink, "far", offset(collars, 12*face, 14), fe, fh, far, bulk)
    _leg(ink, "near", offset(hips, 17*face, 3), nk, na, face, main, bulk)
    coat = ink.piece("coat", collars, hips, 128)
    w = 56 if bearer else 39
    ink.draw(coat, "body", main, (-w*.74, -9), (-w*.14, -19, w*.57, -15, w, -2),
             (w*1.04, 37, w*.58, 86), (w*.78, 130), (w*.23, 148),
             (-w*.04, 133), (-w*.65, 149), (-w*.94, 124),
             (-w*.67, 97), (-w*1.13, 47, -w*.74, -9), face=face)
    ink.draw(coat, "waist-wrap", far, (-w*.66, 91), (w*.56, 87), (w*.62, 103),
             (-w*.67, 109), face=face)
    if not bearer:
        ink.draw(coat, "dispatch-pouch", COAL, (-27, 102), (-44, 100), (-48, 134),
                 (-35, 146, -17, 138), (-14, 112), (-27, 102))
    _head(ink, collars, tilts, main, bearer=bearer)
    _arm(ink, "near", offset(collars, -14*face, 13), ne, hand, main, bulk, fist=not bearer)
    if bearer:
        hammer = ink.rig("hammer", hand, angles=last)
        ink.draw(hammer, "haft", BLACK, (-112, -9), (273, -11), (272, 10),
                 (-112, 10), (-123, 3, -112, -9))
        ink.draw(hammer, "head", BLACK, *HAMMER_HEAD)
        ink.draw(hammer, "bevel", SLATE, (251, -44), (270, -63), (371, -63),
                 (392, -46), (356, -40), (284, -41))
        ink.draw(hammer, "cheek", COAL, (368, -40), (394, -44), (394, 46),
                 (375, 62), (354, 55))
        for x, tag, tone in ((-65, "far", COAL), (0, "near", SLATE)):
            ink.draw(hammer, tag+"-grip", tone, (x-14, -12), (x-4, -21, x+10, -16),
                     (x+19, -11, x+14, 11), (x+5, 17, x-12, 13), (x-17, 7, x-14, -12))


def build() -> SceneGraph:
    """Build the study as a v3 graph of keyed vector silhouettes."""
    scene = SceneGraph(WIDTH, HEIGHT, duration=FRAMES/FPS, fps=FPS)
    scene.shape("white-stage", rect((0, 0), (WIDTH, HEIGHT), fill=rgba("ffffff")), order=-10)
    poses = tuple(sample_poses())
    scarf = _Ink(scene, "courier-scarf", order=-1)
    _scarf(scarf, [_offset(p.courier.collar, -10, 6) for p in poses], [p.scarf_tip for p in poses])
    _fighter(scene, [p.bearer for p in poses], bearer=True)
    _fighter(scene, [p.courier for p in poses], bearer=False)
    return scene


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n", 1)[0])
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
