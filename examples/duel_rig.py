"""Art and editable native controls shared by cuts of the salt-flat duel."""

from math import atan2, cos, degrees, hypot, radians, sin

from trazempo.body import body_template

if __package__:
    from .cartoon import contour
    from .duel import inbetweens
else:
    from cartoon import contour
    from duel import inbetweens

FLOOR = 868
SOLE = FLOOR - 22
BLACK, COAL, SLATE = "141414", "2b2b2b", "505050"
SUPPORT_GRIP = (-65, 0)
HAMMER_HEAD = ((246, -46), (270, -68), (373, -68), (399, -48),
               (399, 49), (375, 66), (270, 66), (246, 46))
IMPACT_ANGLE = -180 - degrees(atan2(20, 26))
QUARTER_VIEW = (13, 25)  # half-open exposure windows
SPEED_CEL = (28, 30)


def rotate(point, angle):
    x, y = point
    a = radians(angle)
    return x*cos(a) - y*sin(a), x*sin(a) + y*cos(a)


# The (373,-68)–(399,-48) chamfer lies flat against the stage at impact.
IMPACT_Y = FLOOR - max(rotate(p, IMPACT_ANGLE)[1] for p in HAMMER_HEAD)


def add(a, b):
    return a[0] + b[0], a[1] + b[1]


def relative(point, origin, angle):
    return rotate((point[0] - origin[0], point[1] - origin[1]), -angle)


def draw(rig, name, parent, tone, *segments, face=1, length=None, order=0):
    def pair(x, y):
        # The original cel art runs down +Y; native link sockets run along +X.
        return (y*length/100, -x) if length is not None else (x*face, y)

    mapped = [sum((pair(x, y) for x, y in zip(s[::2], s[1::2])), ()) for s in segments]
    return contour(rig, name, tone, *mapped, parent=parent, order=order)


def clothing(rig, side, tone, face, bulk, arms, legs):
    leg, arm = f"{side}_leg", f"{side}_arm"
    w = 30*bulk
    for ctrl, socket, length, points in (
        (leg, "upper", legs[0], ((-w, 0), (-w*.3, -17, w, -7), (w*1.12, 42, w*.74, 78),
                                 (w*.64, 108), (-w*.59, 110), (-w*.86, 69, -w, 0))),
        (leg, "forearm", legs[1], ((-w*.65, -13), (w*.72, -10), (w*.70, 39, w*.45, 71),
                                   (w*.51, 105), (-w*.53, 107), (-w*.64, 76, -w*.73, 32, -w*.65, -13))),
        (arm, "upper", arms[0], ((-18*bulk, -10), (-6*bulk, -22, 18*bulk, -11),
                                 (21*bulk, 30, 15*bulk, 107), (-14*bulk, 110), (-19*bulk, 46, -18*bulk, -10))),
        (arm, "forearm", arms[1], ((-16*bulk, -9), (16*bulk, -10), (15*bulk, 52, 11*bulk, 98),
                                   (-11*bulk, 103), (-14*bulk, 60, -16*bulk, -9))),
    ):
        piece = draw(rig, f"{ctrl}_{'upper' if socket == 'upper' else 'lower'}", ctrl, tone,
                     *points, length=length, order=-2 if socket == "upper" else -1)
        rig.set_socket(piece, socket)
    draw(rig, f"{side}_boot", f"{side}_ankle", tone, (-20*bulk, -24), (19*bulk, -22),
         (20*bulk, -4, 41*bulk, 2), (50*bulk, 9, 48*bulk, 20), (42*bulk, 22),
         (-23*bulk, 22), (-25*bulk, 15, -20*bulk, -24), face=face)
    draw(rig, f"{side}_hand", f"{side}_wrist", SLATE if bulk > 1 and side == "right" else tone,
         (-12, -11), (-2, -21, 13, -14), (21, -7, 16, 6), (12, 18, -4, 16),
         (-15, 14, -12, -11), order=1)


def upper_body(rig, tone, shadow, face, bearer):
    coat = rig.group("coat", parent="torso", order=-2)
    w = 56 if bearer else 39
    draw(rig, "coat_body", coat, tone, (-w*.74, -9), (-w*.14, -19, w*.57, -15, w, -2),
         (w*1.04, 37, w*.58, 86), (w*.78, 130), (w*.23, 148), (-w*.04, 133),
         (-w*.65, 149), (-w*.94, 124), (-w*.67, 97), (-w*1.13, 47, -w*.74, -9), face=face)
    draw(rig, "waist_wrap", coat, shadow, (-w*.66, 91), (w*.56, 87), (w*.62, 103),
         (-w*.67, 109), face=face, order=1)
    head = rig.group("head", parent="torso", order=-1)
    if bearer:
        # At the crown, the cloth crosses in front of the far arm (left),
        # but remains under the near arm (right). The IK sockets never swap.
        front = rig.group("front_coat", parent="left_shoulder", order=1)
        rig.set_keyframes(front, "opacity", [(0, 0, "hold")])
        draw(rig, "quarter_chest", front, tone, (-47, -5), (-37, -23, 29, -26, 50, -9),
             (61, 9, 57, 35, 37, 58), (29, 101), (39, 136), (8, 151), (-4, 132),
             (-48, 149), (-54, 121), (-40, 80), (-58, 27, -47, -5), face=face)
        draw(rig, "quarter_lapels", front, SLATE, (-31, -10), (16, -14), (47, 1),
             (31, 29), (9, 40), (19, 7), (-3, 26), (-38, 12), face=face, order=1)
        draw(rig, "quarter_belt", front, shadow, (-43, 92), (32, 84), (32, 105),
             (-46, 112), face=face, order=1)
        quarter = rig.group("quarter_face", parent=head)
        rig.set_keyframes(quarter, "opacity", [(0, 0, "hold")])
        draw(rig, "quarter_profile", quarter, tone, (-30, 22), (-40, -12), (-50, -31),
             (-56, -68), (-44, -65), (-52, -97), (-27, -88), (-25, -106), (2, -96),
             (31, -96, 44, -69), (44, -56), (55, -38), (46, -32), (42, -17),
             (26, -10), (16, 14), (-4, 24, -30, 22), face=face)
        draw(rig, "quarter_cheek", quarter, SLATE, (4, -76), (33, -66), (35, -51),
             (50, -39), (32, -33), (35, -24), (17, -16), (9, -24), (11, -48),
             (-8, -58), face=face, order=1)
        draw(rig, "quarter_brow", quarter, shadow, (-31, -58), (-9, -62), (-4, -56),
             (-29, -48), (-31, -58), face=face, order=2)
        draw(rig, "quarter_eye", quarter, shadow, (14, -55), (36, -54), (35, -48),
             (18, -47), face=face, order=2)
        draw(rig, "profile", head, tone, (-26, 21), (-32, -15), (-50, -30),
             (-54, -66), (-47, -61), (-63, -95), (-38, -87), (-39, -107), (-10, -94),
             (19, -105, 42, -78), (44, -57), (57, -39), (44, -34), (44, -16), (19, -9),
             (20, 16), (-3, 26, -26, 21), face=face)
    else:
        draw(rig, "profile", head, tone, (-24, 12), (-22, -12), (-49, -37, -35, -58),
             (-57, -56), (-38, -70, -26, -76), (-5, -91, 24, -77), (36, -67, 33, -48),
             (46, -36), (34, -31), (36, -20, 24, -15), (9, -12), (12, 14), (-7, 22, -24, 12))
        draw(rig, "dispatch_pouch", coat, COAL, (-27, 102), (-44, 100), (-48, 134),
             (-35, 146, -17, 138), (-14, 112), (-27, 102), order=2)
        scarf = rig.group("scarf", parent="torso", order=-3)
        draw(rig, "split_tail", scarf, COAL, (-14, -13), (-21, 21, 3, 49, -8, 81),
             (-22, 113, -5, 138, -13, 163), (2, 150), (15, 158), (9, 132, 26, 98, 19, 76),
             (9, 45, 26, 18, 15, -8), (0, -23, -14, -13))


def hammer_art(rig, *, smear):
    hammer = rig.group("hammer", parent="right_wrist")
    rig.group("primary_grip", parent=hammer)
    support = rig.group("support_grip", parent=hammer)
    rig.set_keyframes(support, "x", [(0, SUPPORT_GRIP[0], "hold")])
    draw(rig, "hammer_haft", hammer, BLACK, (-112, -9), (273, -11), (272, 10),
         (-112, 10), (-123, 3, -112, -9))
    speed = rig.group("speed_cel", parent=hammer) if smear else None
    if speed is not None:
        rig.set_keyframes(speed, "opacity", [(0, 0, "hold")])
    for part, tone, order, points in (
        ("head", BLACK, 0, HAMMER_HEAD),
        ("bevel", SLATE, 1, ((251, -44), (270, -63), (371, -63), (392, -46), (356, -40), (284, -41))),
        ("cheek", COAL, 1, ((368, -40), (394, -44), (394, 46), (375, 62), (354, 55))),
    ):
        draw(rig, f"hammer_{part}", hammer, tone, *points, order=order)
        if speed is not None:
            # Sculpt a single alternate head: shorten the radial profile and
            # pull its trailing edge back up the arc in hammer-local +Y.
            warped = [(320 + (x-320)*.92 + y*.28, y*(1.9 if y > 0 else .84)) for x, y in points]
            draw(rig, f"speed_{part}", speed, tone, *warped, order=order)


def fighter_template(*, bearer, smear=False):
    """Build unanimated art with stable hip, shoulder, limb, and contact IDs."""
    arms, legs = ((87, 77), (157, 146)) if bearer else ((76, 76), (115, 111))
    shoulders = ((-32, 52), (20, 44)) if bearer else ((-26, 0), (14, 13))
    rig = body_template(left_shoulder_offset=shoulders[0], right_shoulder_offset=shoulders[1],
                        arm_lengths=arms, leg_lengths=legs,
                        left_leg_offset=(15 if bearer else 17, 0),
                        right_leg_offset=(-17 if bearer else -15, 0))
    face, bulk = (-1, 1.24) if bearer else (1, 1)
    main, far = (COAL, BLACK) if bearer else (BLACK, SLATE)
    for side, tone in zip(("left", "right"), (far, main) if bearer else (main, far)):
        clothing(rig, side, tone, face, bulk, arms, legs)
    upper_body(rig, main, far, face, bearer)
    if bearer:
        hammer_art(rig, smear=smear)
    return rig, shoulders


def exposure(scene, ids, ordinary, alternate, window):
    """Switch ink on whole exposures with no blend or duplicate silhouette."""
    start, stop = window
    for nodes, visible in ((ordinary, 1), (alternate, 0)):
        for name in nodes:
            scene.set_keyframes(ids[name], "opacity", [(0, visible, "hold"),
                                (start/scene.fps, 1-visible, "hold"), (stop/scene.fps, visible, "hold")])


def pose_fighter(scene, poses, *, bearer, smear=False, later_turns=(), impacts=((32, 34),), compact=False):
    """Author world-space choreography as local FK and IK tracks on one rig."""
    template, shoulders = fighter_template(bearer=bearer, smear=smear)
    actor = "hammer_bearer" if bearer else "courier"
    ids = scene.instantiate(template, actor)
    if bearer:
        exposure(scene, ids, ("profile", "coat"), ("quarter_face", "front_coat"), QUARTER_VIEW)
        if smear:
            exposure(scene, ids, ("hammer_head", "hammer_bevel", "hammer_cheek"), ("speed_cel",), SPEED_CEL)
    keys = {}

    def key(node, frame, *, xy=None, rotation=None, scale=None):
        channels = {"rotation": rotation, "scale": scale}
        if xy is not None:
            channels.update(zip(("x", "y"), xy))
        for channel, value in channels.items():
            if value is not None:
                keys.setdefault((ids[node], channel), []).append(
                    (frame/scene.fps, round(value, 9) if compact else value, "linear"))

    # The pelvis commits first; the torso follows the spine gesture and the
    # shoulder rolls after the weight transfer. Hold their orientations during
    # compression so world-space wrist interpolation keeps the contact flat.
    turns = [(0, 0, 0), (13, 7, 0), (18, -5, 3), (24, -13, 11),
             (32, -9, -5), (34, -9, -5), (40, -4, 4), (47, 0, 0)]
    timing = {f: (hip, shoulder) for f, hip, shoulder in inbetweens(turns)}
    if later_turns:
        timing.update((f, (hip, shoulder)) for f, hip, shoulder in inbetweens(later_turns))
    contact_start = {f: start for start, stop in impacts for f in range(start, stop+1)}
    feet = {"left": [], "right": []}
    grip_keys = []
    impact_lean = None
    for pose in poses:
        f = pose.frame
        b = pose.bearer if bearer else pose.courier
        hip, roll = timing[f]
        if not bearer:
            hip, roll = -hip*.7, -roll*.6
        spine = relative(b.hip, b.collar, 0)
        lean = degrees(atan2(-spine[0], spine[1]))
        if bearer and f in contact_start:
            if f == contact_start[f]:
                impact_lean = lean
            chest = impact_lean
        else:
            chest = lean
        key("hip", f, xy=b.hip, rotation=hip)
        key("torso", f, xy=relative(b.collar, b.hip, hip), rotation=chest-hip)
        coat_scale = hypot(*spine)/128
        key("coat", f, rotation=lean-chest, scale=coat_scale)
        key("head", f, xy=rotate((0, -9), -chest), rotation=b.tilt-chest)
        if bearer:
            # Cancel the authored far shoulder roll to align the chest to the coat.
            sx, sy = shoulders[0]
            key("front_coat", f, xy=rotate((-sx, -sy), roll), rotation=lean-chest+roll, scale=coat_scale)
            right = add(b.collar, rotate(shoulders[1], chest))
            target = relative(b.grip, right, chest+roll)
            twist = b.hammer_angle - chest - roll
            grip_keys.append((f, target, roll, twist))
            hands, ankles = (None, b.grip), (b.far_ankle, b.near_ankle)
            key("hammer", f, rotation=twist)
            key("right_hand", f, rotation=twist)
            key("left_hand", f, rotation=twist+2*roll)
        else:
            hands, ankles = (b.near_hand, b.far_hand), (b.near_ankle, b.far_ankle)
            tail = relative(pose.scarf_tip, add(b.collar, rotate((-10, 6), chest)), chest)
            key("scarf", f, xy=(-10, 6), rotation=degrees(atan2(-tail[0], tail[1])), scale=hypot(*tail)/160)
        for side, offset, hand, ankle in zip(feet, shoulders, hands, ankles):
            angle = roll if side == "right" else -roll
            shoulder = add(b.collar, rotate(offset, chest))
            key(side+"_shoulder", f, rotation=angle)
            if hand is not None:
                key(side+"_arm", f, xy=relative(hand, shoulder, chest+angle))
            feet[side].append((f/scene.fps, tuple(round(v, 9) for v in ankle) if compact else ankle))

    def support(target, roll, twist):
        # Express the second grip in the opposing shoulder's frame. It shares
        # the torso, but does not use a second animated copy of the weapon.
        from_right = add(target, rotate(SUPPORT_GRIP, twist))
        grip = add(shoulders[1], rotate(from_right, roll))
        return relative(grip, shoulders[0], -roll)

    if bearer:
        for a, b in zip(grip_keys, grip_keys[1:]):
            start = support(*a[1:])
            key("left_arm", a[0], xy=start)
            # A midpoint stays on the rotational arc between exposure keys.
            # In longer cuts only spend a key when the chord misses visibly.
            f, (x, y), roll, twist = a
            g, (u, v), turn, end = b
            mid = support(((x+u)/2, (y+v)/2), (roll+turn)/2, (twist+end)/2)
            stop = support(*b[1:])
            miss = hypot(*(m-(s+e)/2 for m, s, e in zip(mid, start, stop)))
            if not compact or miss > .35:
                key("left_arm", (f+g)/2, xy=mid)
        key("left_arm", grip_keys[-1][0], xy=support(*grip_keys[-1][1:]))

    for (node, channel), track in keys.items():
        if all(value == track[0][1] for _, value, _ in track):
            track = [(*track[0][:2], "hold")]
        scene.set_keyframes(node, channel, track)
    for side, track in feet.items():
        # Keep support windows as real holds, with no redundant interior keys.
        scene.set_leg_targets(ids[side+"_leg"], [
            (t, p, "hold" if i == len(track)-1 or p == track[i+1][1] else "linear")
            for i, (t, p) in enumerate(track)
            if i in (0, len(track)-1) or not track[i-1][1] == p == track[i+1][1]
        ])
    return ids
