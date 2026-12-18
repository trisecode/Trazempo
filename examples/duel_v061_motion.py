"""Exposure-space blocking for the salt duel. Both fighters face local +X.

World mapping and graph baking are separate from the pose score. A planted
boot is solved in stage space, while the fist's free arc is posed by angles.
"""

from dataclasses import dataclass
from math import acos, atan2, degrees, hypot

from trazempo.pose_blend import FixedArm

if __package__:
    from . import anatomy_contacts as art, anatomy_lower as lower, anatomy_upper as upper
else:
    import anatomy_contacts as art
    import anatomy_lower as lower
    import anatomy_upper as upper

FPS, FRAMES = 24, 192
WIDTH, HEIGHT = 1920, 1080
FLOOR, SCALE = art.FLOOR, 1.43
SIDES = ('near', 'far')
PADS = {'near': (12, 0), 'far': (-14, 3)}
SLAM, PUNCH, SWEEP = 48, 84, 139
CHEST = (43, -98)

# Little anticipations are staggered against the other actor. No cut or camera
# move masks a heel strike. Columns: exposure, pelvis, shirt pitch, reach shift.
COURIER = (
    (0, 269, 380, 4, 0, 0), (5, 274, 390, 13, -4, 2),
    (11, 321, 380, 15, -2, 0), (17, 370, 389, 16, 4, 0),
    (23, 427, 377, 15, 0, 0), (29, 480, 394, 10, -3, 1),
    (34, 471, 400, 0, -6, 0), (39, 431, 412, -8, -5, 0),
    (45, 395, 421, -14, -2, 0), (48, 396, 418, -11, 0, 0),
    (55, 423, 409, 4, 2, 0), (62, 456, 394, 7, 0, 0),
    (69, 484, 388, 9, 0, 0), (75, 470, 398, -6, -9, 2),
    (79, 469, 397, -2, -6, 1), (82, 478, 396, 8, 6, 0),
    (84, 484, 395, 13, 13, -2), (85, 484, 399, 12, 12, -1),
    (89, 476, 404, 8, 4, 0), (97, 472, 387, 1, 0, 0),
    (104, 484, 381, -6, -4, 1), (113, 473, 390, 4, 0, 0),
    (122, 459, 399, 7, 3, -1), (129, 450, 410, 11, 0, 0),
    (134, 428, 492, 34, -6, 0), (136, 416, 523, 38, -4, 0),
    (138, 414, 528, 38, -2, 0),
    (142, 417, 529, 37, -3, 0), (147, 441, 493, 31, 1, 0),
    (153, 458, 430, 15, 4, 0), (161, 444, 390, -2, 0, 0),
    (169, 419, 385, 8, -4, 0), (177, 383, 389, 3, 0, 0),
    (185, 358, 382, 8, 4, -1), (191, 362, 387, 6, 2, 0),
)
BEARER = (
    (0, 351, 393, -3), (10, 362, 398, 2), (17, 401, 386, 6),
    (23, 453, 388, 7), (30, 495, 390, -1), (37, 505, 383, -6),
    (42, 511, 403, 0), (45, 531, 435, 15), (46, 537, 447, 22),
    (47, 543, 463, 28), (48, 547, 478, 33), (50, 549, 479, 30),
    (54, 551, 451, 19), (62, 537, 415, 6),
    (70, 533, 402, 0), (77, 536, 391, -2), (82, 535, 392, 0),
    (84, 535, 394, -1), (86, 524, 394, -13), (91, 493, 408, -23),
    (97, 478, 411, -12), (103, 479, 399, -8), (113, 482, 391, -5),
    (123, 492, 392, -1), (130, 510, 395, -4), (134, 530, 397, 3),
    (139, 549, 407, 13), (143, 554, 419, 17), (150, 546, 423, 12),
    (159, 529, 403, 4), (168, 508, 391, -2), (179, 490, 385, 2),
    (185, 494, 389, -1), (191, 490, 392, -4),
)


@dataclass(frozen=True)
class Plant:
    """Heel strike, flat sole, roll on the toe, then release into the air."""

    strike: int
    flat: int
    roll: int
    off: int
    heel: float
    effort: float = .25
    landing_pitch: float = 0.

    @property
    def strike_pitch(self):
        return self.landing_pitch or lower.Step.strike_pitch.fget(self)

    off_pitch = lower.Step.off_pitch


# A long plant near the end is intentional: the upper bodies are still
# resolving their separate momentum. The travelling phases have no held hips.
FEET = {
    'courier': {
        'near': (Plant(-8, -4, 10, 16, 281, .6), Plant(28, 31, 34, 38, 488, .7),
                 Plant(45, 47, 50, 53, 415, landing_pitch=-10),
                 Plant(62, 65, 88, 94, 493), Plant(105, 109, 121, 126, 488),
                 Plant(132, 134, 157, 163, 449), Plant(174, 178, 193, 199, 366)),
        'far': (Plant(-15, -11, 2, 8, 219, .7), Plant(17, 20, 25, 30, 391, .8),
                Plant(37, 40, 54, 61, 377), Plant(73, 76, 95, 100, 426, .35),
                Plant(110, 113, 150, 155, 410), Plant(166, 170, 193, 199, 334)),
    },
    'bearer': {
        'near': (Plant(-8, -5, 13, 19, 382), Plant(30, 33, 50, 55, 552),
                 Plant(63, 66, 91, 96, 516), Plant(108, 112, 126, 130, 476),
                 Plant(137, 140, 158, 162, 527), Plant(173, 177, 193, 199, 511)),
        'far': (Plant(-14, -11, 6, 10, 304), Plant(19, 22, 34, 39, 429),
                Plant(45, 47, 84, 89, 514, landing_pitch=-7), Plant(96, 99, 146, 151, 432),
                Plant(162, 167, 193, 199, 454)),
    },
}

# Fist FK guide: shoulder heading, interior elbow, wrist offset from forearm.
# The snap borrows the approved punch study's rollout and arrests at the
# bearing surface for one instant before the bearer's delayed recoil.
NEAR = (
    (0, 75, 61, -2), (5, 103, 72, 4), (12, 56, 65, 3), (22, 129, 106, 7),
    (30, 63, 49, -3), (38, 48, 57, 1), (46, 66, 69, 4), (54, 94, 76, -2),
    (62, 66, 60, 2), (71, 78, 52, -4), (78, 126, 55, -8), (80, 105, 63, -6),
    (82, 62, 109, -3), (84, 2, 160, 0), (85, 4, 157, 0),
    (87, 37, 119, -2), (91, 82, 53, -5), (98, 59, 54, -2), (110, 101, 66, 5),
    (121, 71, 48, -5), (129, 59, 57, -4), (136, 76, 60, -1), (140, 79, 58, 3),
    (146, 63, 66, -3), (158, 87, 54, 1), (171, 96, 70, 5),
    (182, 61, 45, -1), (191, 70, 51, -3),
)
FAR = (
    (0, 54, 46, 0), (6, 88, 90, 2), (13, 138, 117, 8), (22, 55, 83, 3),
    (29, 106, 106, 0), (36, 48, 59, -3), (45, 55, 70, -2), (52, 67, 74, 3),
    (61, 102, 108, 5), (70, 51, 61, -3), (76, 57, 55, 2), (84, 72, 42, -5),
    (95, 49, 46, -4), (104, 64, 69, 2), (114, 53, 57, 3), (126, 70, 58, 0),
    (135, 47, 72, -1), (143, 56, 68, 1), (154, 69, 72, -5),
    (162, 49, 53, -2), (174, 77, 78, 4), (183, 53, 56, -5), (191, 52, 49, -3),
)

# Relative to pelvis: haft center X/Y and shaft pitch. The strike pose can
# seat the head on salt without a flash; the second arc cuts across higher.
TOOL = (
    (0, 109, -48, -67), (9, 102, -39, -65), (19, 119, -62, -73),
    (27, 136, -107, -88), (33, 132, -192, -118), (39, 124, -272, -148),
    (41, 116, -273, -152), (43, 148, -171, -112), (45, 169, -57, -57),
    (46, 153, 2, -26), (47, 126, 57, 4), (48, 106, 84.27, 28),
    (50, 110, 64, 16), (54, 97, 2, -31), (62, 119, -30, -44),
    (72, 111, -47, -55), (82, 98, -42, -68), (85, 109, -40, -59),
    (91, 120, -39, -49), (102, 94, -56, -69), (115, 118, -77, -78),
    (125, 127, -180, -109), (130, 115, -265, -147), (132, 118, -266, -149),
    (134, 147, -208, -127), (137, 174, -151, -97), (139, 181, -55, -80),
    (142, 175, -79, -75), (147, 147, -90, -72), (155, 132, -68, -59),
    (168, 101, -62, -69), (179, 114, -47, -70), (191, 104, -51, -67),
)


def mirror(point, sign):
    return point[0]*sign, point[1]


def to_stage(point, sign):
    x, y = mirror(point, sign)
    return (0 if sign > 0 else WIDTH) + SCALE*x, SCALE*y


def in_body(point, hip, lean):
    return art._offset((0, 0), (point[0]-hip[0], point[1]-hip[1]), -lean)


def _forearm(shoulder, target, lengths):
    """Forward-heading of the second link of the approved clockwise arm."""
    dx, dy = target[0]-shoulder[0], target[1]-shoulder[1]
    a, b = lengths
    distance = hypot(dx, dy)
    cosine = (distance*distance + b*b - a*a)/(2*distance*b)
    return degrees(atan2(dy, dx) - acos(max(-1., min(1., cosine))))


def _match_punch():
    bx, by, lean = upper._guide(BEARER)(PUNCH)
    chest = art._offset((bx, by), CHEST, lean)
    hx, hy, lean, sx, sy = upper._guide(COURIER)(PUNCH)
    pivot = art._offset((hx, hy), (sx, sy), lean)
    target = in_body((WIDTH/SCALE-chest[0], chest[1]), pivot, lean)
    shoulder = art.SHOULDERS['near']
    a, b = art.ARM_LENGTHS
    palm = _forearm(shoulder, target, (a, b+upper.KNUCKLES[0]))
    end = art._offset(target, upper.KNUCKLES, palm, -1)
    d = hypot(end[0]-shoulder[0], end[1]-shoulder[1])
    interior = degrees(acos((a*a+b*b-d*d)/(2*a*b)))
    return palm + 180 - interior, interior, 0


def punch_arm(side):
    keys = NEAR if side == 'near' else FAR
    if side == 'near':
        match = _match_punch()
        keys = tuple((f, *match) if f == PUNCH else (f, *pose) for f, *pose in keys)
    sample = upper._guide(keys)
    arm = FixedArm(art.ARM_LENGTHS, 'clockwise', upper.ARMS, art.SHOULDERS[side])

    def pose(frame):
        heading, interior, flex = sample(frame)
        return arm.fk_wrist(heading, interior), heading+interior-180+flex
    return pose


def hammer_grip(side, tool, body):
    x, y, pitch = tool
    hx, hy, lean = body
    grip = in_body(art._offset((x, y), art.SHAFT_GRIPS[side], pitch), (hx, hy), lean)
    a, b = art.ARM_LENGTHS
    natural = _forearm(art.SHOULDERS[side], grip, (a, b+art.PALM_GRIP[0]))
    relative = (natural + lean - pitch + 180) % 360 - 180
    # Roll the hand along the haft as the tool falls instead of keeping a
    # mechanically perpendicular palm. Radius is still fixed at the T3 saddle.
    palm = pitch - lean + min(114, max(43, relative))
    return art._offset(grip, art.PALM_GRIP, palm, -1), palm


def shaft(frame, body):
    x, y, pitch = TOOL_GUIDE(frame)
    hx, hy, _ = body
    # Stroke-inclusive bottom of the angular head. No motion below the salt.
    return hx+x, hy+y, pitch


TOOL_GUIDE = upper._guide(TOOL)


def boot(frame, steps):
    return lower._walk_boot(frame, steps)


def contacts():
    """Semantic plant windows, independent of the graph's sampled targets."""
    for actor, feet in FEET.items():
        sign = 1 if actor == 'courier' else -1
        for side, steps in feet.items():
            for step in steps:
                for label, a, b in (('heel', step.strike, step.roll), ('toe', step.flat, step.off)):
                    # Only the pivot point sticks during a roll; the other
                    # endpoint sticks during the shared flat interval.
                    if label == 'toe':
                        x = step.heel + art.SOLE['toe'][0] - art.SOLE['heel'][0]
                    else:
                        x = step.heel
                    yield actor, side, label, max(0, a), min(FRAMES-1, b), *to_stage((x, FLOOR), sign)
