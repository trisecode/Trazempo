"""Profile contact study: a low, chest and high two-handed carry plus one boot transfer.

Reuse `contact_template()` and `author_contacts()` with new carry and boot
beats. Angles are screen-space degrees, clockwise positive; times are frames.
The authoring math places rigid landmarks. Trazempo alone solves the limbs.
"""

import argparse
from dataclasses import dataclass
from math import cos, dist, hypot, radians, sin
from pathlib import Path

from trazempo.graph import GraphError, SceneGraph, Template, line, rect, stroke

if __package__:
    from .cartoon import contour, oval, rgba
else:
    from cartoon import contour, oval, rgba

WIDTH, HEIGHT, FPS, FRAMES = 960, 720, 24, 120
FLOOR = 648
ARM_LENGTHS = (104, 96)
LEG_LENGTHS = (139, 132)
SHOULDERS = {"near": (6, -144), "far": (22, -150)}
SHAFT_GRIPS = {"near": (-29, 0), "far": (29, 0)}
PALM_GRIP = (27, 0)   # +X from the wrist down the palm, not down the shaft
SOLE = {"heel": (-22, 24), "toe": (47, 24)}
Point = tuple[float, float]


@dataclass(frozen=True)
class Carry:
    frame: int
    hip: Point
    lean: float
    hammer: Point
    shaft: float
    palms: tuple[float, float]  # near, far (independent of shaft pitch)


@dataclass(frozen=True)
class Boot:
    frame: int
    landmark: str
    point: Point
    pitch: float


CARRY = (
    Carry(0, (418, 393), -2, (591, 360), -82, (22, -6)),
    Carry(13, (422, 392), 1, (594, 360), -82, (21, -7)),
    Carry(26, (427, 397), 3, (600, 358), -82, (19, -8)),
    Carry(51, (449, 388), 1, (626, 267), -115, (-15, -44)),
    Carry(64, (454, 382), -1, (622, 267), -115, (-15, -44)),
    # Shift back onto the support boot as the near toe releases.
    Carry(90, (437, 385), -4, (593, 179), -142, (-49, -81)),
    Carry(119, (407, 388), -5, (563, 179), -142, (-50, -82)),
)
STEP = (
    Boot(0, "heel", (449, 612), -14),
    Boot(13, "heel", (474, FLOOR), -20),   # first touch
    Boot(16, "heel", (474, FLOOR), -17),
    Boot(26, "heel", (474, FLOOR), 0),     # both sole points planted
    Boot(72, "toe", (543, FLOOR), 0),      # switch pivots in the same flat pose
    Boot(86, "toe", (543, FLOOR), 25),
    Boot(94, "toe", (543, FLOOR), 32),     # last touch
    Boot(104, "toe", (565, 628), 26),
    Boot(119, "toe", (581, 589), 10),
)
SUPPORT = Boot(0, "heel", (341, FLOOR), 0)


def _offset(p: Point, q: Point, angle: float, factor: int = 1) -> Point:
    """p plus (or minus) a rotated local vector q."""
    c, s = cos(radians(angle)), sin(radians(angle))
    x, y = q
    return p[0] + factor*(c*x - s*y), p[1] + factor*(s*x + c*y)


def _lerp(a: float, b: float, u: float) -> float:
    return a + (b - a)*u


def _mix(a: Point, b: Point, u: float) -> Point:
    return _lerp(a[0], b[0], u), _lerp(a[1], b[1], u)


def _beats(keys, count):
    """Yield the two source beats and their eased weight at each exposure."""
    if (not keys or keys[0].frame != 0 or keys[-1].frame >= count
            or any(a.frame >= b.frame for a, b in zip(keys, keys[1:]))):
        raise ValueError("contact beats must start at zero and increase within the scene")
    i = 0
    for frame in range(count):
        while i + 1 < len(keys) and keys[i + 1].frame <= frame:
            i += 1
        a, b = keys[i], keys[min(i + 1, len(keys) - 1)]
        t = (frame - a.frame)/(b.frame - a.frame) if a != b else 0
        yield a, b, t*t*(3 - 2*t)


def _ankle(beat: Boot) -> Point:
    return _offset(beat.point, SOLE[beat.landmark], beat.pitch, -1)


def _boot_frames(keys, count):
    for a, b, u in _beats(keys, count):
        if a.landmark != b.landmark:
            if a.pitch != b.pitch or dist(_ankle(a), _ankle(b)) > 1e-8:
                raise ValueError("boot pivot may change only in a matching pose")
            yield _ankle(a), a.pitch
        else:
            pitch = _lerp(a.pitch, b.pitch, u)
            yield _ankle(Boot(a.frame, a.landmark, _mix(a.point, b.point, u), pitch)), pitch


def _bake_boot(keys, count):
    frames = list(_boot_frames(keys, count))
    radius = max(hypot(*point) for point in SOLE.values())
    # A linearly interpolated ankle follows the chord, not the rotating sole
    # pivot. Keep the visible sole above ground by the worst vertical chord
    # error on either side of the key: bound its second derivative by r*Δθ².
    guard = [radius*radians(b[1] - a[1])**2/8 for a, b in zip(frames, frames[1:])]
    return [((x, y - max(before, after)), pitch)
            for ((x, y), pitch), before, after in zip(frames, [0, *guard], [*guard, 0])]


def author_contacts(scene: SceneGraph, ids: dict[str, str], *, carry, step,
                    support=(SUPPORT,)) -> None:
    """Bind carry and foot poses to one instance. Socket art follows the solved joints.

    Hammer-local grip centers and sole pivots determine wrist and ankle targets
    by inverse *rigid offsets*. The wrist and ankle sockets inherit position,
    not the lower link's heading. Key the independent art rotations there.
    Adjacent exposures use linear graph tracks; dense native probing measures
    the residual chord error between a rotated point and its baked target.
    """
    count = round(scene.duration * scene.fps)
    poses = []
    for a, b, u in _beats(carry, count):
        poses.append((_mix(a.hip, b.hip, u), _lerp(a.lean, b.lean, u),
                      _mix(a.hammer, b.hammer, u), _lerp(a.shaft, b.shaft, u),
                      _mix(a.palms, b.palms, u)))
    feet = {side: _bake_boot(keys, count)
            for side, keys in (("near", step), ("far", support))}

    def channel(node, axis, values):
        scene.set_keyframes(ids[node], axis, [(f / scene.fps, value, "linear")
                                             for f, value in enumerate(values)])

    def translation(node, points):
        for i, axis in enumerate(("x", "y")):
            channel(node, axis, [point[i] for point in points])

    translation("hip", [p[0] for p in poses])
    translation("hammer", [p[2] for p in poses])
    channel("hammer", "rotation", [p[3] for p in poses])
    channel("torso", "rotation", [p[1] for p in poses])
    for i, side in enumerate(("near", "far")):
        targets = []
        for hip, lean, hammer, shaft, palms in poses:
            grip = _offset(hammer, SHAFT_GRIPS[side], shaft)
            wrist = _offset(grip, PALM_GRIP, palms[i], -1)
            relative = wrist[0] - hip[0], wrist[1] - hip[1]
            # Arm targets and art rotations are torso-local, unlike leg targets.
            targets.append(_offset((0, 0), relative, -lean))
        translation(f"{side}_arm", targets)
        channel(f"{side}_hand", "rotation", [p[4][i] - p[1] for p in poses])
        scene.set_leg_targets(ids[f"{side}_leg"], [(f / scene.fps, ankle, "linear")
                                                   for f, (ankle, _) in enumerate(feet[side])])
        channel(f"{side}_boot", "rotation", [pitch for _, pitch in feet[side]])


INK = "2c343c"
SKIN = "bd795c"
LIGHT_SKIN = "e5a87f"


def _socket(rig, name, parent, socket, *, order=0):
    rig.set_socket(rig.group(name, parent=parent, order=order), socket)
    return name


def _mark(rig, name, parent, point):
    rig.group(name, parent=parent)
    for axis, value in zip(("x", "y"), point):
        rig.set_keyframes(name, axis, [(0, value, "hold")])


def _limb_art(rig, node, length, widths, cloth, lit, z):
    """Round overlaps are inside the joint; sockets keep the two axes distinct."""
    root, tip = widths
    place = dict(parent=node, order=z)
    contour(rig, f"{node}-cloth", cloth, (-root*.72, 0),
            (-root*.72, -root*.75, -root*.4, -root, 2, -root),
            (length*.37, -root, length*.65, -tip-2, length-5, -tip),
            (length+tip*.65, -tip, length+tip*.75, tip, length-5, tip),
            (length*.48, tip+5, length*.24, root-2, 2, root),
            (-root*.5, root, -root*.72, root*.6, -root*.72, 0),
            edge=(INK, 2), **place)
    contour(rig, f"{node}-light", lit, (1, -root+5),
            (length*.44, -root+3, length*.7, -tip+2, length-8, -tip+4),
            (length*.68, -tip+7, length*.32, -root*.45, 3, -root*.48), **place)


def _hand_art(rig, side, node):
    place = dict(parent=node)
    glove, light = ("b46f47", "e6ad70") if side == "near" else ("925638", "ce8b56")
    contour(rig, f"{node}-palm", glove, (-6, -11), (8, -14),
            (17, -17, 24, -14, 31, -15), (39, -15, 44, -10, 43, -3),
            (46, 0, 45, 6, 42, 9), (41, 15, 36, 17, 31, 15),
            (20, 14, 12, 11, -6, 11), edge=(INK, 2), **place)
    # Four short curled fingers and a separate thumb saddle over the haft.
    for i, y in enumerate((-10, -3, 4, 11)):
        length = (12, 15, 14, 10)[i]
        contour(rig, f"{node}-finger-{i}", light, (31, y-3),
                (39, y-5, 31+length, y-4, 31+length, y),
                (31+length, y+3, 37, y+4, 31, y+3),
                (29, y+1, 29, y-1, 31, y-3), edge=("704630", 1), order=1, **place)
    contour(rig, f"{node}-thumb", light, (10, -11),
            (13, -20, 22, -24, 27, -20), (30, -17, 32, -11, 35, -8),
            (32, -4, 26, -5, 23, -8), (18, -13, 15, -6, 10, -7),
            edge=("704630", 1.4), order=2, **place)
    contour(rig, f"{node}-cuff", "546164", (-8, -11), (-1, -13),
            (2, 12), (-8, 11), edge=(INK, 1.4), order=3, **place)


def _boot_art(rig, side, node):
    place = dict(parent=node)
    leather, welt = ("533f3a", "aa7a58") if side == "near" else ("3b3737", "805f4f")
    hx, sy = SOLE["heel"]
    tx, _ = SOLE["toe"]
    contour(rig, f"{node}-leather", leather, (hx, sy-4),
            (-25, 13, -21, 7, -20, 1), (-19, -6, -19, -14, -20, -22),
            (-9, -27, 5, -25, 15, -24), (16, -15, 15, -6, 21, 0),
            (27, 7, 39, 6, 46, 11), (51, 15, 49, 19, tx, sy-4),
            **place)
    contour(rig, f"{node}-sole", INK, (hx, sy),
            (-24, 23, -24, 20, hx, sy-6), (tx+1, sy-6),
            (tx+1, 21, tx+1, 23, tx, sy), order=1, **place)
    contour(rig, f"{node}-welt", welt, (hx+1, sy-5), (tx-1, sy-5),
            (tx-1, sy-3), (hx+1, sy-3), order=2, **place)
    contour(rig, f"{node}-toecap", welt, (23, 11), (30, 7, 41, 10, 46, 14),
            (38, 13, 30, 13, 27, 16), order=2, **place)
    contour(rig, f"{node}-counter", None, (-22, 15), (-12, 14, -9, 4, -13, -10),
            edge=(welt, 1.7), order=2, **place)
    for i in range(3):
        y = -10+5*i
        contour(rig, f"{node}-lace-{i}", None, (4+3*i, y), (11+3*i, y-3),
                edge=(welt, 2.2), order=2, **place)


def _figure_art(rig):
    torso = dict(parent="torso")
    hip = dict(parent="hip", order=29)
    contour(rig, "seat", "51545a", (-41, -35), (18, -38),
            (34, -25, 32, 0, 20, 18), (-2, 25, -23, 18, -39, 11),
            (-47, -5, -48, -23, -41, -35), edge=(INK, 2), **hip)
    contour(rig, "neck", SKIN, (-19, -128), (-23, -154, -17, -179, -16, -188),
            (23, -183), (20, -166, 26, -154, 36, -143), (25, -122),
            edge=(INK, 2), order=28, **torso)
    contour(rig, "work-shirt", "3c6565", (-28, -152),
            (-51, -141, -55, -113, -50, -81), (-48, -50, -39, -30, -42, -13),
            (-22, -6, 9, -10, 29, -19), (24, -46, 43, -77, 42, -103),
            (44, -126, 31, -139, 21, -149), (0, -141, -12, -141, -28, -152),
            edge=(INK, 2.4), order=29, **torso)
    contour(rig, "shirt-panel", "56817a", (-46, -117), (-43, -135, -35, -142, -25, -144),
            (-19, -112, -27, -91, -21, -65), (-19, -41, -4, -25, 12, -19),
            (-12, -17, -32, -27, -36, -42), (-42, -66, -48, -93, -46, -117), order=30, **torso)
    contour(rig, "collar", "adc0a5", (-24, -151), (-5, -145, 6, -145, 20, -150),
            (27, -145), (10, -134, -12, -137, -25, -144), order=31, **torso)
    contour(rig, "waist-seam", None, (-39, -17), (-13, -13, 6, -16, 26, -23),
            edge=("253f41", 2.5), order=31, **torso)
    contour(rig, "work-pocket", None, (-15, -91), (10, -88), (9, -68),
            (-1, -63), (-17, -69), (-15, -91), edge=("2b4d4f", 2), order=31, **torso)
    # Profile: tied hair, ear, nose and chin remain visible at all carry levels.
    oval(rig, "hair-tie", -34, -203, 12, 13, "503c38", order=34, **torso)
    contour(rig, "head", LIGHT_SKIN, (-26, -209), (-29, -231, -13, -251, 11, -247),
            (34, -245, 43, -227, 42, -213), (43, -205, 53, -201, 54, -196),
            (52, -192, 43, -192, 44, -190), (45, -186, 42, -178, 36, -175),
            (23, -167, 9, -178, 5, -184), (-10, -186, -23, -192, -26, -209),
            edge=(INK, 2), order=35, **torso)
    contour(rig, "cheek-plane", "cc8b68", (6, -196), (19, -189, 29, -188, 40, -194),
            (36, -186, 37, -182, 38, -179), (26, -173, 14, -180, 6, -189),
            order=36, **torso)
    contour(rig, "hair", "503c38", (-25, -198), (-39, -210, -40, -236, -22, -248),
            (-13, -257, 1, -262, 23, -253), (37, -248, 42, -242, 43, -232),
            (31, -230, 14, -229, 2, -218), (-3, -211, -10, -210, -13, -202),
            (-17, -197, -21, -194, -25, -198), edge=(INK, 2), order=37, **torso)
    contour(rig, "hair-light", None, (-31, -222), (-25, -241, -10, -251, 13, -251),
            edge=("895b47", 3), order=38, **torso)
    oval(rig, "ear", 0, -203, 8, 10, SKIN, order=38, **torso)
    contour(rig, "ear-fold", None, (-3, -202), (-4, -211, 5, -208, 4, -201),
            edge=("845247", 1.8), order=39, **torso)
    contour(rig, "brow", None, (29, -216), (35, -220, 40, -217),
            edge=("503c38", 2.4), order=39, **torso)
    oval(rig, "eye", 37, -211, 2.2, 2, INK, order=39, **torso)
    contour(rig, "mouth", None, (36, -184), (40, -185, 44, -185),
            edge=("845247", 1.6), order=39, **torso)


def contact_template() -> Template:
    """Return the reusable profile actor, hammer and unkeyed contact controls."""
    rig = Template()
    rig.group("hip")
    rig.group("torso", parent="hip", order=30)
    rig.group("hammer", order=-1)
    for side in ("far", "near"):
        near = side == "near"
        z = 40 if near else 12
        arm = rig.arm(f"{side}_arm", parent="torso", shoulder=SHOULDERS[side],
                      lengths=ARM_LENGTHS, bend="clockwise", joint_limits=(30, 175), order=z)
        leg = rig.leg(f"{side}_leg", parent="hip", hip_offset=(12, 0) if near else (-14, 3),
                      lengths=LEG_LENGTHS, bend="counterclockwise", joint_limits=(25, 178),
                      order=18 if near else 12)
        for limb, lengths, widths, colors in (
            (leg, LEG_LENGTHS, ((27, 18), (19, 12)), ("625f60", "828077") if near else ("434850", "545964")),
            (arm, ARM_LENGTHS, ((23, 14), (15, 10)), ("527d77", "779991") if near else ("304d50", "426467")),
        ):
            for index, (label, socket, length, width) in enumerate(zip(
                    ("upper", "lower"), ("upper", "forearm"), lengths, widths)):
                node = _socket(rig, f"{limb}-{label}", limb, socket, order=index)
                _limb_art(rig, node, length, width, *colors, z)
        hand = _socket(rig, f"{side}_hand", arm, "wrist", order=2)
        boot = _socket(rig, f"{side}_boot", leg, "wrist", order=2)
        _hand_art(rig, side, hand)
        _boot_art(rig, side, boot)
        _mark(rig, f"{side}_hammer_grip", "hammer", SHAFT_GRIPS[side])
        _mark(rig, f"{side}_palm_grip", hand, PALM_GRIP)
        for landmark, point in SOLE.items():
            _mark(rig, f"{side}_{landmark}", boot, point)
    _figure_art(rig)
    tool = dict(parent="hammer")
    contour(rig, "ash-haft", "956c46", (-79, -6), (109, -7), (109, 7), (-79, 7),
            (-86, 5, -86, -4, -79, -6), edge=(INK, 2), **tool)
    contour(rig, "haft-grain", None, (-75, -2), (53, -3, 101, -4),
            edge=("d1a16a", 2), order=1, **tool)
    contour(rig, "steel-head", "515d65", (88, -41), (109, -41), (117, -34),
            (117, 29), (112, 36), (86, 36), (82, 31), (83, 18), (89, 8, 87, -10),
            (81, -24), (81, -36), (88, -41), edge=(INK, 2.5), order=2, **tool)
    contour(rig, "steel-facet", "869397", (88, -36), (109, -37), (110, -31),
            (88, -32), (87, -14), (86, -21), order=3, **tool)
    contour(rig, "steel-face", "a9aca4", (91, 29), (117, 29), (112, 35), (88, 35), order=3, **tool)
    return rig


def build() -> SceneGraph:
    scene = SceneGraph(WIDTH, HEIGHT, duration=FRAMES/FPS, fps=FPS)
    scene.shape("paper", rect((0, 0), (WIDTH, HEIGHT), fill=rgba("f5ece0")), order=-10)
    scene.shape("ground", rect((0, FLOOR), (WIDTH, HEIGHT-FLOOR), fill=rgba("e8dbc9")), order=-9)
    scene.shape("floor-edge", line((0, FLOOR), (WIDTH, FLOOR), stroke=stroke(rgba("c7b8a7"), 1)), order=-8)
    ids = scene.instantiate(contact_template(), "study")
    author_contacts(scene, ids, carry=CARRY, step=STEP)
    return scene


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n", 1)[0])
    parser.add_argument("output", type=Path, help="new project directory for graph.json")
    parser.add_argument("--validator", type=Path, required=True, help="prebuilt validate_graph executable")
    args = parser.parse_args()
    try:
        build().save(args.output, validator=args.validator)
    except (GraphError, OSError, ValueError) as error:
        parser.exit(1, f"error: {error}\n")
    print("Saved graph.json.")


if __name__ == "__main__":
    main()
