"""Duelo en las salinas: the first attack, restaged as a two-second silhouette study.

Use zero-based frames and canvas-space pixels. The white floor is implicit at
FLOOR: flat soles and the striking face describe it without a line or effects.
KEY_POSES is the acting reference; the body rigs solve the limb joints from
its sampled wrist and ankle targets. Use --smear for the alternate two-frame
hammer-head deformation; both cuts share the same timing and contact poses.
"""

import argparse
from dataclasses import dataclass
from pathlib import Path
from typing import NamedTuple

from trazempo.graph import GraphError, SceneGraph, rect

if __package__:
    from .cartoon import rgba
    from .duel import inbetweens
    from .duel_rig import FLOOR, IMPACT_ANGLE, IMPACT_Y, SOLE, pose_fighter
else:
    from cartoon import rgba
    from duel import inbetweens
    from duel_rig import FLOOR, IMPACT_ANGLE, IMPACT_Y, SOLE, pose_fighter

WIDTH, HEIGHT, FPS, FRAMES = 1920, 1080, 24, 48
Point = tuple[float, float]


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
    # Hang at the crown a little longer, then spend the swing on the last few
    # exposures. Contact still takes three frames; the rebound opens sooner.
    Pose(22, "commit",
         Body((552, 711), (642, 615), 20,
              (644, 763), (609, SOLE), (467, 765), (406, 828),
              (584, 696), (655, 677), (711, 683), (720, 622)),
         HammerBearer((1327, 621), (1355, 437), 8,
                      (1202, 710), (1148, SOLE), (1454, 722), (1496, SOLE),
                      (1412, 357), (1345, 458), (1419, 534), -99), (430, 616)),
    Pose(25, "falling-arc",
         Body((525, 741), (618, 660), 51,
              (631, 769), (609, SOLE), (438, 772), (380, 823),
              (552, 732), (512, 683), (683, 735), (709, 669)),
         HammerBearer((1298, 627), (1265, 450), -8,
                      (1185, 717), (1148, SOLE), (1447, 719), (1496, SOLE),
                      (1276, 350), (1250, 434), (1380, 485), -121), (407, 639)),
    Pose(27, "duck-under",
         Body((480, 749), (584, 697), 37,
              (602, 777), (609, SOLE), (379, 774), (352, SOLE),
              (512, 765), (459, 726), (653, 770), (683, 714)),
         HammerBearer((1283, 642), (1202, 480), -20,
                      (1178, 724), (1148, SOLE), (1431, 726), (1496, SOLE),
                      (1169, 405), (1174, 481), (1270, 552), -151), (376, 658)),
    # Tuck the outer glove as the head crosses the dodge lane.
    Pose(30, "catch-the-step",
         Body((431, 756), (534, 726), 21,
              (567, 779), (609, SOLE), (359, 788), (352, SOLE),
              (452, 778), (392, 744), (603, 784), (623, 751)),
         HammerBearer((1266, 658), (1191, 517), -29,
                      (1164, 733), (1148, SOLE), (1424, 737), (1496, SOLE),
                      (1117, 483), (1070, 545), (1223, 581), -196), (343, 687)),
    Pose(32, "ground-impact",
         Body((418, 764), (521, 737), 14,
              (557, 781), (609, SOLE), (353, 797), (352, SOLE),
              (431, 789), (373, 755), (584, 791), (613, 747)),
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
                      (1097, 534), (1126, 578), (1250, 621), -204), (360, 711)),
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


def build(*, smear: bool = False) -> SceneGraph:
    """Build the clean study or its opt-in two-exposure hammer smear."""
    scene = SceneGraph(WIDTH, HEIGHT, duration=FRAMES/FPS, fps=FPS)
    scene.shape("white-stage", rect((0, 0), (WIDTH, HEIGHT), fill=rgba("ffffff")), order=-10)
    poses = tuple(sample_poses())
    pose_fighter(scene, poses, bearer=True, smear=smear)
    pose_fighter(scene, poses, bearer=False)
    return scene


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n", 1)[0])
    parser.add_argument("output", type=Path, help="new project directory for graph.json")
    parser.add_argument("--validator", type=Path, required=True, help="prebuilt validate_graph executable")
    parser.add_argument("--smear", action="store_true", help="replace the hammer-head art on frames 28 and 29")
    args = parser.parse_args()
    try:
        build(smear=args.smear).save(args.output, validator=args.validator)
    except (GraphError, OSError, TypeError, ValueError) as error:
        parser.exit(1, f"error: {error}\n")
    print("Saved graph.json.")


if __name__ == "__main__":
    main()
