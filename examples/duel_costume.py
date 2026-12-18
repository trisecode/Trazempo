"""Paint the native rig cut with v0.5's basin, palettes and portrait cels."""

from copy import deepcopy
from math import hypot, sin

if __package__:
    from . import duel as v05
    from .cartoon import contour, oval, rgba
    from .duel_action import COUNTER, FRAMES, IMPACTS, counter_point, plant_windows
    from .duel_rig import FLOOR, HAMMER_HEAD, add, draw, exposure, rotate
else:
    import duel as v05
    from cartoon import contour, oval, rgba
    from duel_action import COUNTER, FRAMES, IMPACTS, counter_point, plant_windows
    from duel_rig import FLOOR, HAMMER_HEAD, add, draw, exposure, rotate


def dress(scene, ids, poses, *, bearer):
    shade, mid, light, rim = palette = v05.TEAL if bearer else v05.ORANGE
    def fills(color, *parts):
        for part in parts:
            scene.set_fill(ids[part], rgba(color))

    fills(mid, "coat_body")
    fills("382d45", "waist_wrap")
    face = -1 if bearer else 1
    coat = ids["coat"]
    draw(scene, coat+"-lapel", coat, light, (-37, 0), (34,-6), (46,7), (30,24),
         (11,51), (5,35), (-21,43), face=face, order=1)
    draw(scene, coat+"-fold", coat, shade, (-37,30), (-17,49), (-10,91),
         (-24,123), (-40,132), (-34,106), face=face, order=1)
    contour(scene, coat+"-stitch", None, (-35*face, 95), (3*face, 96, 33*face, 91),
            edge=(rim, 3), parent=coat, order=2)
    for side in ("left", "right"):
        rear = (side == "left") if bearer else (side == "right")
        fills(shade if rear else mid, side+"_leg_upper", side+"_arm_upper")
        fills("39314a", side+"_boot", side+"_leg_lower")
        fills(shade, side+"_arm_lower")
        fills("db926d" if rear else "efae82", side+"_hand")
        for part, stripe in (("_leg_upper", mid if rear else light), ("_arm_upper", light),
                             ("_arm_lower", rim), ("_leg_lower", mid)):
            link = ids[side+part]
            contour(scene, link+"-seam", stripe, (6,-5), (29,-14), (50,-9), (38,-4), (17,1),
                    parent=link, order=1)
        boot = ids[side+"_boot"]
        contour(scene, boot+"-heel-seam", None, (-17*face,13), (13*face,12,39*face,14),
                edge=(rim, 3), parent=boot, order=1)
        hand = ids[side+"_hand"]
        contour(scene, hand+"-knuckles", None, (-8,-7), (0,-12,11,-8),
                edge=("ffd1a2", 3), parent=hand, order=1)

    # The original profile portrait fits the same editable head anchor. Its
    # secondary lock/wrap lags the torso turn instead of sliding on the stage.
    head = ids["head"]
    portrait = scene.group(head+"-portrait", parent=head)
    hair = scene.group(head+"-wind-tail", parent=portrait, order=-1)
    scene.set_keyframes(portrait, "scale", [(0, .64 if bearer else .62, "hold")])
    v05.sampled_keys(scene, hair, "rotation", ((p.frame,
                     7*sin(p.frame*.18) + .45*((p.bearer if bearer else p.courier).tilt -
                     (poses[max(0, p.frame-3)].bearer if bearer else poses[max(0, p.frame-3)].courier).tilt))
                     for p in poses), .35, 2)
    v05.face(v05.Cel(scene, head+"-ink", face, 1, ()), portrait, hair, bearer, palette)
    fills("00000000", "profile")
    if bearer:
        exposure(scene, {"portrait": portrait, "quarter": ids["quarter_face"]},
                 ("portrait",), ("quarter",), (13, 25))
        fills(mid, "quarter_chest")
        fills(light, "quarter_lapels")
        fills(shade, "quarter_belt")
        fills("344d5a", "quarter_profile")
        fills("e9aa86", "quarter_cheek")
        fills(v05.INK, "quarter_eye", "quarter_brow")
        fills("315a68", "hammer_haft", "hammer_head")
        fills("8cdac3", "hammer_bevel")
        fills("b6e9cd", "hammer_cheek")
        hammer = ids["hammer"]
        contour(scene, hammer+"-inlay", None, (-110,0), (22,-2,255,-2), edge=(rim, 3), parent=hammer, order=1)
        contour(scene, hammer+"-coil", None, (270,34), (232,-3,290,-48,316,-20),
                (351,11,297,42,282,20), (265,0,300,-12,305,3), edge=(rim, 5), parent=hammer, order=2)
    else:
        fills("8b3a48", "dispatch_pouch")
        fills(mid, "split_tail")
        draw(scene, coat+"-pouch-flap", coat, light, (-40,104), (-21,106), (-24,118),
             (-37,121), order=4)
        scarf = ids["scarf"]
        contour(scene, scarf+"-selvedge", None, (11,6), (19,45,5,58,12,76),
                (22,101,0,121,8,149), edge=(rim, 3), parent=scarf, order=1)


def mirror_shape(shape):
    shape = deepcopy(shape)
    g = shape["geometry"]
    if g["kind"] == "path":
        for command in g["commands"]:
            for key in ("to", "control", "control1", "control2"):
                if key in command:
                    x, y = command[key]
                    command[key] = x, -y
    else:
        x, y = g["origin"]
        g["origin"] = x, -y-g["size"][1]
    return shape


def reflect(scene):
    """Mirror the published v3 art/IK tracks at the sole plane, not a freehand echo."""
    actors = ("courier", "hammer_bearer")
    nodes = [n for n in scene.snapshot()["nodes"] if n["id"] in actors or n["id"].startswith(
        tuple(actor+"--" for actor in actors))]
    water = scene.group("water-mirror", order=-15)
    v05.keys(scene, water, "y", [(0, 2*FLOOR)], "hold")
    v05.keys(scene, water, "opacity", [(0,.38), (31,.38), (35,.19), (55,.36), (94,.34),
                                       (99,.27), (125,.38), (143,.19), (157,.36), (191,.35)])
    ids = {n["id"]: "wet-"+n["id"] for n in nodes}
    for n in nodes:
        dst = ids[n["id"]]
        parent = ids.get(n["parent"], water)
        order = n["order"]
        if "arm" in n:
            a = n["arm"]
            x, y = a["shoulder"]
            bend = "clockwise" if a["bend"] == "counterclockwise" else "counterclockwise"
            if n.get("parent_space_target"):
                scene.leg(dst, parent=parent, hip_offset=(x,-y), lengths=a["lengths"], bend=bend, order=order)
            else:
                scene.arm(dst, parent=parent, shoulder=(x,-y), lengths=a["lengths"], bend=bend, order=order)
        else:
            pivot = None if "pivot" not in n else (n["pivot"][0], -n["pivot"][1])
            if "shape" in n:
                scene.shape(dst, mirror_shape(n["shape"]), parent=parent, order=order, pivot=pivot)
            else:
                scene.group(dst, parent=parent, order=order, pivot=pivot)
        if "socket" in n:
            scene.set_socket(dst, n["socket"])
        for channel, track in n.get("motion", {}).items():
            sign = -1 if channel in ("y", "rotation") else 1
            scene.set_keyframes(dst, channel, [(t*scene.duration, sign*v, c) for t, v, c in track])


def pulse(scene, name, x, y, frame, *, size, tint, spray):
    root = scene.group(name, order=3, pivot=(x,y))
    for i, radius in enumerate((size*.55, size)):
        h = radius*.125
        contour(scene, name+f"-ring-{i}", None, (x-radius,y),
                (x-radius,y-h,x+radius,y-h,x+radius,y), (x+radius,y+h,x-radius,y+h,x-radius,y),
                edge=(tint, 4-i), parent=root)
    for i, (dx, dy) in enumerate(((-1,-.24),(-.75,-.68),(-.38,-.46),(.31,-.63),(.76,-.47),(1.09,-.17))[:spray]):
        u, v = dx*size, dy*size
        contour(scene, name+f"-fan-{i}", tint, (x+u*.19,y), (x+u*.55,y+v*.50,x+u,y+v),
                (x+u*.74,y+v*.39,x+u*.56,y+3), (x+u*.28,y+4), parent=root, order=1)
    v05.keys(scene, root, "scale", [(frame,.55), (frame+4,1.), (frame+14,1.47)], "ease_out")
    v05.keys(scene, root, "opacity", [(frame-1,0), (frame,1), (frame+4,.78), (frame+14,0)], "linear")


def place(scene, node, point):
    for axis, value in zip(("x", "y"), point):
        v05.keys(scene, node, axis, [(0, value)], "hold")


def hammer_point(pose, point):
    return add(pose.bearer.grip, rotate(point, pose.bearer.hammer_angle))


def motion_ink(scene, poses):
    centers = [hammer_point(pose, (322, 0)) for pose in poses]
    for (hit, _), dodge in zip(IMPACTS, (25, 137)):
        for f in range(hit-6, hit):
            x, y = centers[f]
            ux, uy = centers[f-1][0]-x, centers[f-1][1]-y
            tail = centers[f-2][0]-x, centers[f-2][1]-y
            w = 12/max(1, hypot(ux, uy))
            # A one-exposure ribbon trails the current head; no ghost in front
            # of it or over the fighters. The path follows the real swing arc.
            node = contour(scene, f"hammer-afterimage-{f}", "a5ffeb68", tail,
                           (ux-uy*w, uy+ux*w, 0, 0), (ux+uy*w, uy-ux*w, *tail), order=-2)
            place(scene, node, (x, y))
            v05.gate(scene, node, f, f+1)
        for f in range(dodge, dodge+5):
            courier = poses[f].courier
            x, y = courier.hip
            px, py = poses[f-2].courier.hip
            # Follow the dive, but leave its wake above the duck rather than
            # painting it inside the coat. Faster exposures carry longer ink.
            reach = 104 + min(104, 1.6*hypot(px-x, py-y))
            tilt = max(-18, min(18, (py-y)*.4))
            u = 30 + max(43, (courier.collar[0]-x)*.65)
            v = courier.collar[1]-y-84
            node = contour(scene, f"crossing-streak-{f}", "fff2c5b0", (u,v+7),
                           (u+reach*.49,v-5+tilt*.5, u+reach,v-7+tilt),
                           (u+reach*.77,v+4+tilt*.75), (u+reach*.22,v+9), order=-1)
            place(scene, node, courier.hip)
            v05.gate(scene, node, f, f+1)


def hammer_spray(scene, hit, point):
    root = scene.group(f"hammer-spray-{hit}", order=-1)
    place(scene, root, point)
    v05.keys(scene, root, "opacity", [(hit-1,0), (hit,.88), (hit+4,.7), (hit+12,0)], "linear")
    for i, (dx, dy) in enumerate(((-100,-37),(-74,-59),(-53,-44),(-33,-70),
                                  (29,-57),(51,-67),(73,-42),(92,-25),(113,-17))):
        r = 2+i%3
        chip = contour(scene, f"{root}-chip-{i}", "dbfff1", (-r,0), (0,-r), (r*1.5,-1), (1,r), parent=root)
        v05.keys(scene, chip, "x", [(hit,dx*.10), (hit+8,dx*.85), (hit+12,dx)], "ease_out")
        v05.keys(scene, chip, "y", [(hit,dy*.10), (hit+5,dy), (hit+12,dy*.44)], "ease_out")


def counter_accents(scene, poses):
    wave = scene.group("salt-counter-wave", order=-1)
    contour(scene, "salt-counter-wave-ribbon", "ffd28b77", (-132,78), (-86,51,-47,-5,0,0),
            (-42,21,-73,62,-132,78), parent=wave)
    contour(scene, "salt-counter-wave-rim", None, (-111,63), (-67,34,-46,2,-13,1),
            edge=("fff3ccae", 3), parent=wave, order=1)
    flash = scene.group("contact-flash", order=-1)
    oval(scene, "contact-flash-halo", 0, 0, 58, 40, "fff4c549", parent=flash)
    oval(scene, "contact-flash-core", 0, 0, 33, 26, "fff4c550", parent=flash)
    for i, axis in enumerate(("x", "y")):
        v05.keys(scene, wave, axis, [(f, poses[f].courier.far_hand[i])
                                   for f in range(COUNTER-2, COUNTER+1)], "linear")
        v05.keys(scene, flash, axis, [(f, counter_point(poses[f].bearer.hip, poses[f].bearer.collar)[i])
                                    for f in (COUNTER, COUNTER+1)], "linear")
    v05.keys(scene, wave, "scale", [(COUNTER-2,.62),(COUNTER,1),(COUNTER+6,1.21)], "ease_out")
    v05.keys(scene, wave, "opacity", [(COUNTER-3,0),(COUNTER-2,.74),(COUNTER,.68),(COUNTER+6,0)], "linear")
    v05.keys(scene, flash, "opacity", [(0,0),(COUNTER,.82),(COUNTER+1,.32),(COUNTER+2,0)], "hold")


def wind_salt(scene):
    for i, (x, y) in enumerate(((334,922),(547,936),(810,989),(1091,1026),(1380,914),(1687,997),(1863,938))):
        dust = oval(scene, f"drifting-salt-{i}", 0, 0, 5+i%3*2, 1.4, "fff4cd6b", order=-3)
        v05.keys(scene, dust, "x", [(0,x), (FRAMES-1,x-181-i*5)], "linear")
        v05.keys(scene, dust, "y", [(0,y), (94,y+7*sin(i+1)), (FRAMES-1,y-6)], "linear")


def effects(scene, poses):
    motion_ink(scene, poses)
    wind_salt(scene)
    # Midpoint of the striking chamfer, shared by both impact treatments.
    chamfer = tuple((a+b)/2 for a, b in zip(*HAMMER_HEAD[2:4]))
    for hit, _ in IMPACTS:
        point = hammer_point(poses[hit], chamfer)
        pulse(scene, f"hammer-brine-{hit}", *point, hit, size=151, tint="d6fff0bf", spray=6)
        hammer_spray(scene, hit, point)
    landings = ((27,"courier--right_ankle"), (40,"courier--left_ankle"),
                (61,"courier--right_ankle"), (74,"courier--left_ankle"), (92,"courier--left_ankle"),
                (104,"hammer_bearer--left_ankle"), (132,"hammer_bearer--right_ankle"),
                (137,"courier--left_ankle"), (155,"courier--right_ankle"), (158,"hammer_bearer--right_ankle"))
    starts = {(start, ankle): x for ankle, start, _, x in plant_windows()}
    for i, (frame, ankle) in enumerate(landings):
        # The wake stays in the water after launch, even if the boot lifts again.
        pulse(scene, f"boot-skid-{i}", starts[frame, ankle], FLOOR, frame, size=54, tint="fce4c49d", spray=2)
    counter_accents(scene, poses)
    b = poses[COUNTER].bearer
    x, y = counter_point(b.hip, b.collar)
    hit = scene.group("salt-counter-burst", order=4, pivot=(x,y))
    contour(scene, "counter-spark", "fff1c9e5", (x-61,y+15), (x-14,y-7), (x-34,y-52),
            (x+4,y-17), (x+37,y-60), (x+19,y-11), (x+73,y-17), (x+26,y+7),
            (x+49,y+39), (x+11,y+21), (x-15,y+47), (x-10,y+14), parent=hit)
    v05.keys(scene, hit, "opacity", [(0,0),(COUNTER,1),(COUNTER+4,0)], "hold")
    v05.keys(scene, hit, "scale", [(COUNTER, .6), (COUNTER+2, 1.03), (COUNTER+4,1.35)], "ease_out")
    for i, (dx, dy) in enumerate(((34,-67),(58,-34),(93,-21),(101,6),(79,25),(62,55),(27,61))):
        chip = contour(scene, f"counter-salt-{i}", "ffe1aca8", (x-4,y), (x+4,y-4),
                       (x+9,y+1), (x+1,y+5), order=4)
        for axis, delta in (("x",dx), ("y",dy)):
            v05.keys(scene, chip, axis, [(COUNTER,delta*.18),(COUNTER+10,delta)], "ease_out")
        v05.keys(scene, chip, "opacity", [(COUNTER-1,0),(COUNTER,1),(COUNTER+10,0)], "linear")


def paint(scene, rigs, poses):
    stage = scene.group("basin-stage", order=-30)
    v05.backdrop(scene, stage)
    for bearer, ids in rigs.items():
        dress(scene, ids, poses, bearer=bearer)
    reflect(scene)
    effects(scene, poses)
