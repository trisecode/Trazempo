"""World-space choreography for the full cut; feet travel only on explicit steps."""

from dataclasses import dataclass
from math import atan2, degrees, hypot
from typing import NamedTuple

if __package__:
    from .duel import inbetweens
    from .duel_rig import IMPACT_ANGLE, IMPACT_Y, SOLE, add, rotate
    from .duel_study import sample_poses
else:
    from duel import inbetweens
    from duel_rig import IMPACT_ANGLE, IMPACT_Y, SOLE, add, rotate
    from duel_study import sample_poses

FRAMES = 192
COUNTER = 96
COUNTER_SPOT = (-41, 37)  # local to the bearer's profile coat
IMPACTS = ((32, 34), (143, 145))
TURNS = ((47, 0, 0), (56, -9, 8), (69, 4, -9), (85, 6, 2), (96, -5, -5),
         (103, 12, -4), (116, 5, 11), (125, 10, -7), (135, -14, 9),
         (143, -10, -5), (145, -10, -5), (156, 7, 1), (171, 2, 5), (191, 0, 0))

# Start and end are planted exposures. Middle is the lifted ankle (feet land
# independently of hip easing). Names are shared with the rig and probe.
STEPS = {
    "courier--left_ankle":  (581, ((62, 68, 74, 800, 807), (85, 90, 92, 1006, 809),
                                  (127, 131, 137, 782, 822), (156, 159, 163, 800, 824))),
    "courier--right_ankle": (352, ((48, 54, 61, 622, 817), (74, 79, 84, 766, 810),
                                  (92, 95, 100, 872, 804), (116, 120, 124, 706, 815),
                                  (147, 150, 155, 668, 822))),
    "hammer_bearer--right_ankle": (1148, ((63, 66, 70, 1086, 814), (77, 81, 84, 1168, 816),
                                        (104, 107, 111, 1245, 816), (122, 127, 132, 1118, 808),
                                        (149, 154, 158, 1259, 815))),
    "hammer_bearer--left_ankle": (1434, ((48, 54, 58, 1318, 814), (96, 100, 104, 1497, 811),
                                       (158, 161, 165, 1539, 821))),
}

# Frame, pelvis, collar, head tilt, hands (or primary grip and roll), scarf
# vector. The courier backs out of the low check, steps inside the lifted
# hammer, lands a short palm counter, then exits as the bearer overcommits.
COURIER = (
    (54, (508,706), (553,600), 20, (516,644), (617,638), (-219,55)),
    (60, (585,712), (647,599), 17, (608,638), (747,643), (-237,74)),
    (67, (675,693), (717,552), 10, (675,620), (818,611), (-239,45)),
    (74, (744,685), (807,546), 4, (790,591), (899,582), (-216,34)),
    (80, (772,705), (813,580), -8, (775,615), (898,587), (-198,16)),
    (86, (840,706), (913,589), -14, (853,666), (910,665), (-220,-8)),
    (91, (900,694), (985,571), 11, (913,643), (1035,596), (-239,38)),
    (96, (969,679), (1053,552), 18, (1004,608), None, (-245,64)),
    (99, (977,685), (1051,565), 8, (996,620), (1130,592), (-227,55)),
    (107, (947,686), (994,562), -3, (1030,614), (1113,598), (-190,16)),
    (116, (930,701), (980,571), 4, (979,624), (1055,611), (-206,4)),
    (125, (869,720), (936,617), 24, (904,682), (1006,660), (-214,25)),
    (133, (766,746), (836,686), 35, (769,738), (868,728), (-207,5)),
    (140, (708,754), (749,716), 46, (692,767), (771,769), (-220,-19)),
    (147, (717,742), (765,678), 28, (704,742), (818,728), (-217,10)),
    (154, (740,711), (792,596), 0, (761,665), (882,654), (-202,32)),
    (161, (733,690), (770,556), -14, (753,615), (874,621), (-222,51)),
    (171, (725,672), (747,534), -6, (745,622), (865,584), (-215,65)),
    (181, (720,655), (733,517), -9, (739,605), (830,566), (-193,72)),
    (191, (719,657), (737,520), -4, (722,596), (817,565), (-204,60)),
)
BEARER = (
    (54, (1245,661), (1176,501), -18, (1135,592), -178),
    (60, (1178,667), (1108,508), -26, (1064,570), -148),
    (67, (1166,642), (1119,460), -15, (1111,519), -124),
    (74, (1187,650), (1155,464), -7, (1134,492), -94),
    (82, (1223,668), (1186,492), 4, (1145,525), -68),
    (90, (1253,667), (1208,484), -8, (1172,547), -74),
    (96, (1264,681), (1212,520), -12, (1193,493), -71),
    (100, (1327,672), (1318,504), 19, (1274,531), -57),
    (108, (1396,650), (1401,466), 11, (1359,525), -45),
    (116, (1380,669), (1415,492), 13, (1459,565), -67),
    (124, (1355,650), (1400,468), 17, (1458,481), -88),
    (131, (1325,629), (1335,446), 6, (1372,475), -112),
    (136, (1281,642), (1226,459), -12, (1267,471), -148),
    (140, (1251,670), (1207,490), -26, (1270,548), -178),
    (143, (1266,685), (1237,541), -31, (1250,IMPACT_Y), IMPACT_ANGLE),
    (145, (1271,697), (1237,573), -34, (1254,IMPACT_Y), IMPACT_ANGLE),
    (149, (1299,699), (1250,564), -28, (1302,590), -208),
    (155, (1336,672), (1306,498), -21, (1305,591), -187),
    (163, (1386,657), (1374,476), -14, (1360,570), -160),
    (177, (1382,674), (1390,502), -10, (1408,607), -153),
    (184, (1368,695), (1364,534), -21, (1355,645), -189),
    (191, (1356,686), (1359,518), -15, (1380,648), -197),
)


class Courier(NamedTuple):
    hip: tuple
    collar: tuple
    tilt: float
    near_hand: tuple
    far_hand: tuple
    near_ankle: tuple
    far_ankle: tuple


class Bearer(NamedTuple):
    hip: tuple
    collar: tuple
    tilt: float
    grip: tuple
    hammer_angle: float
    near_ankle: tuple
    far_ankle: tuple


@dataclass(frozen=True)
class Exposure:
    frame: int
    courier: Courier
    bearer: Bearer
    scarf_tip: tuple


def counter_point(hip, collar):
    x, y = hip[0]-collar[0], hip[1]-collar[1]
    scale = hypot(x, y)/128
    return add(collar, rotate(tuple(v*scale for v in COUNTER_SPOT), degrees(atan2(-x, y))))


def ankles(initial, steps):
    keys = [(47, (initial, SOLE))]
    for start, crest, land, x, y in steps:
        previous = keys[-1][1]
        keys.extend(((start, previous), (crest, ((previous[0]+x)*.5, y)), (land, (x, SOLE))))
    keys.append((191, keys[-1][1]))
    return dict(inbetweens(keys))


def plant_windows():
    """Yield world X and inclusive exposure bounds for every support."""
    for name, start, stop, x in (
        ("courier--left_ankle",0,34,609), ("courier--left_ankle",40,47,581),
        ("courier--right_ankle",0,18,410), ("courier--right_ankle",27,47,352),
        ("hammer_bearer--right_ankle",0,0,1196), ("hammer_bearer--right_ankle",13,47,1148),
        ("hammer_bearer--left_ankle",0,34,1496), ("hammer_bearer--left_ankle",40,47,1434),
    ):
        yield name, start, stop, x
    for name, (x, steps) in STEPS.items():
        end = 47
        for start, _, land, next_x, _ in steps:
            yield name, end, start, x
            end, x = land, next_x
        yield name, end, 191, x


def full_action():
    study = tuple(sample_poses())
    yield from study
    last = study[-1]
    c, b = last.courier, last.bearer
    contact = next(counter_point(hip, collar) for f, hip, collar, *_ in BEARER if f == COUNTER)
    tail = (last.scarf_tip[0]-c.collar[0], last.scarf_tip[1]-c.collar[1])
    courier = [(47, c.hip, c.collar, c.tilt, c.near_hand, c.far_hand, tail)]
    courier.extend((f, h, n, r, a, contact if f == COUNTER else hand, scarf)
                   for f, h, n, r, a, hand, scarf in COURIER)
    bearer = [(47, b.hip, b.collar, b.tilt, b.grip, b.hammer_angle), *BEARER]
    cn, cf, bn, bf = [ankles(x, steps) for x, steps in STEPS.values()]
    for c, b in zip(inbetweens(courier), inbetweens(bearer)):
        f = c[0]
        if f > 47:
            yield Exposure(f, Courier(*c[1:-1], cn[f], cf[f]), Bearer(*b[1:], bn[f], bf[f]), add(c[2], c[-1]))
