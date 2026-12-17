"""Author The Long Way Home, a 4-second Full HD stickman short, as a v3 graph."""

import argparse
from math import acos, atan2, cos, degrees, hypot, pi, radians, sin
from pathlib import Path

from trazempo.graph import GraphError, SceneGraph, ellipse, line, path, rect, stroke

WIDTH, HEIGHT, FPS = 1920, 1080, 24
INK, FAR, PAPER, CLAY = (60, 37, 49, 255), (110, 61, 65, 255), (255, 236, 192, 255), (174, 89, 72, 255)
START, GROUND, THIGH, SHIN = 647, 825, 126, 129
ANKLE = THIGH + SHIN


def curve(start, *segments, fill=None, outline=None, close=False):
    commands = [{"op": "move_to", "to": start}]
    commands.extend({"op": "cubic_to", "control1": a, "control2": b, "to": p} for a, b, p in segments)
    if close:
        commands.extend([{"op": "line_to", "to": (WIDTH, HEIGHT)},
                         {"op": "line_to", "to": (0, HEIGHT)}, {"op": "close"}])
    return path(commands, fill=fill, stroke=outline)


def landscape(scene):
    scene.shape("sky", rect((0, 0), (WIDTH, HEIGHT), fill=(251, 212, 160, 255)), order=-20)
    scene.shape("sun-halo", ellipse((1348, 138), (364, 364), fill=(253, 222, 164, 255)), order=-19)
    scene.shape("sun", ellipse((1380, 170), (300, 300), fill=(249, 171, 97, 255)), order=-18)
    scene.shape("ridge", curve((0, 612), ((358, 669), (560, 462), (890, 445)),
                               ((1190, 428), (1376, 643), (1920, 429)),
                               fill=(228, 151, 119, 255), close=True), order=-16)
    scene.shape("bluff", curve((0, 540), ((415, 452), (510, 710), (991, 654)),
                               ((1410, 604), (1518, 480), (1920, 573)),
                               fill=(204, 121, 101, 255), close=True), order=-15)
    scene.shape("plain", curve((0, 740), ((512, 562), (708, 750), (1130, 697)),
                               ((1430, 660), (1644, 597), (1920, 702)),
                               fill=(238, 172, 122, 255), close=True), order=-14)
    scene.shape("trail", curve((0, 849), ((298, 751), (882, 760), (1376, 779)),
                               ((1620, 790), (1794, 762), (1920, 731)),
                               fill=(251, 204, 148, 255), close=True), order=-13)
    scene.shape("foreground", curve((0, 926), ((430, 899), (657, 1001), (1040, 958)),
                                    ((1524, 903), (1640, 812), (1920, 905)),
                                    fill=(222, 142, 101, 255), close=True), order=-12)
    for i, (x, y, w) in enumerate(((163, 840, 112), (341, 807, 65), (485, 870, 104),
                                  (810, 902, 77), (1099, 869, 132), (1475, 829, 95), (1687, 808, 53))):
        scene.shape(f"trail-mark-{i}", line((x, y), (x + w, y - 3), stroke=stroke(CLAY, 2)), order=-11)
    for i, (x, y, h) in enumerate(((77, 977, 155), (137, 988, 97), (245, 1030, 66),
                                  (1601, 1005, 73), (1733, 978, 115), (1823, 997, 165))):
        scene.shape(f"stalk-{i}", curve((x, y), ((x + 5, y - h / 2), (x - 15, y - h), (x - 40, y - h)),
                                        outline=stroke(FAR, 4)), order=10)
        for j in (1, 2, 3):
            a, b = x - j * j * 3, y - h * (0.28 + j * 0.16)
            scene.shape(f"leaf-{i}-{j}", ellipse((a - 12, b), (38 - j * 4, 11), fill=FAR), order=10)
    for i, (x, y) in enumerate(((1578, 290), (1641, 254), (1685, 307))):
        scene.shape(f"swallow-{i}", curve((x - 19, y - 4), ((x - 12, y - 9), (x - 4, y - 5), (x, y)),
                                         ((x + 5, y - 7), (x + 12, y - 10), (x + 21, y - 8)),
                                         outline=stroke(FAR, 3)), order=-17)
    scene.shape("masthead-rule", line((118, 129), (1802, 129), stroke=stroke(CLAY, 2)))
    for node, copy, x, y, size in (("series", "FIELD NOTES   /   01", 118, 106, 21),
                                   ("time", "GOLDEN HOUR", 1633, 106, 21),
                                   ("title-1", "THE LONG", 112, 263, 86),
                                   ("title-2", "WAY HOME", 112, 350, 86),
                                   ("subtitle", "A WALK AT SUNDOWN", 118, 404, 23)):
        scene.shape(node, {"geometry": {"kind": "text", "text": copy, "origin": [x, y],
                                       "size": size, "align": "left"}, "fill": list(INK)})


def travel(frame):
    # Coast into the last two contacts; velocity reaches zero at frame 64.
    brake = min(16, max(0, frame - 48))
    return START + 10.8 * (min(frame, 48) + brake - brake * brake / 32)


def ease(u):
    return u * u * (3 - 2 * u)


def foot_pose(frame, first, last, parking):
    contact = min(last, first + 24 * ((frame - first) // 24))
    age = frame - contact

    def land(step):
        return travel(64) + parking if step == last else travel(step) + 72

    x, lift = land(contact), 0
    if age < 4:
        angle, anchor = -17 * (1 - ease(age / 4)), -11  # heel strike
    elif contact == last or age < 10:
        angle, anchor = 0, 0
    elif age <= 15:
        angle, anchor = 29 * ease((age - 10) / 5), 28  # push off the toe
    else:
        u = (age - 15) / 9
        blend = ease(u)
        x += (land(contact + 24) - x) * blend
        angle, anchor, lift = 29 - 46 * blend, 28 - 39 * blend, 56 * sin(pi * u)
    tilt = radians(angle)
    return x + anchor * (1 - cos(tilt)) + 8 * sin(tilt), GROUND - lift - anchor * sin(tilt) - 8 * cos(tilt), angle


def joint_pair(scene, name, parent, x, y, a, b, color, width, order):
    upper = scene.group(name, parent=parent, pivot=(x, y), order=order)
    lower = scene.group(f"{name}-lower", parent=upper, pivot=(x, y + a), order=1)
    for joint, origin, length in ((upper, y, a), (lower, y + a, b)):
        scene.shape(f"{joint}-ink", line((x, origin), (x, origin + length), stroke=stroke(color, width)), parent=joint)
    return upper, lower


def build_scene() -> SceneGraph:
    scene = SceneGraph(WIDTH, HEIGHT, duration=4, fps=FPS)
    landscape(scene)
    shadow = scene.shape("shadow", ellipse((-115, GROUND - 8), (230, 25), fill=(154, 82, 72, 75)), order=1)
    walker = scene.group("walker", order=3)
    frames = range(4 * FPS + 1)
    xs = [travel(f) for f in frames]
    ys = [584 + 7 * sin(pi * f / 6) * min(1, max(0, (64 - f) / 16))
          - 17 * ease(min(1, max(0, (f - 61) / 8))) for f in frames]

    def track(node, channel, values):
        scene.set_keyframes(node, channel, [(f / FPS, v, "linear") for f, v in enumerate(values)])

    track(walker, "x", xs)
    track(walker, "y", ys)
    track(shadow, "x", xs)
    for name, first, last, park, color, order in (("far-leg", -12, 60, 40, FAR, -3), ("near-leg", 0, 48, -33, INK, -2)):
        thigh, shin = joint_pair(scene, name, walker, 0, 0, THIGH, SHIN, color, 16, order)
        shoe = scene.shape(f"{name}-shoe", line((-11, ANKLE), (28, ANKLE), stroke=stroke(color, 16)),
                           parent=shin, pivot=(0, ANKLE), order=2)
        angles = []
        for f, x, y in zip(frames, xs, ys):
            ax, ay, foot = foot_pose(f, first, last, park)
            dx, dy = ax - x, ay - y - (4 if name == "far-leg" else 0)
            d = min(hypot(dx, dy), ANKLE)  # guard the inverse cosine at full extension
            hip = atan2(-dx, dy) - acos((THIGH**2 + d*d - SHIN**2) / (2 * THIGH * d))
            knee = atan2(-dx - THIGH * sin(hip), dy - THIGH * cos(hip))
            angles.append((degrees(hip), degrees(knee - hip), foot - degrees(knee)))
        for node, values in zip((thigh, shin, shoe), zip(*angles)):
            track(node, "rotation", values)
    scene.shape("spine", line((0, 0), (14, -114), stroke=stroke(INK, 22)), parent=walker)
    for name, x, color, order, sign in (("far-arm", 2, FAR, -4, -1), ("near-arm", 14, INK, 2, 1)):
        arm, elbow = joint_pair(scene, name, walker, x, -100, 71, 67, color, 13, order)
        scene.shape(f"{name}-hand", ellipse((x - 11, 28), (22, 25), fill=color), parent=elbow, order=2)
        if sign > 0:
            scene.shape("thumb", ellipse((x - 16, 31), (14, 12), fill=color), parent=elbow, order=2)
        swing = [sign * 24 * cos(pi * f / 12) * min(1, max(0, (64 - f) / 16)) for f in frames]
        wave_frames = (62, 72, 77, 83, 89, 94)
        for node, rest, poses in ((arm, -7, (-9, -108, -98, -108, -98, -103)),
                                  (elbow, -22, (-23, -66, -38, -66, -38, -57))):
            walk = [(f / FPS, rest + (v if node == arm else v * 0.36), "linear") for f, v in enumerate(swing)]
            wave = [(f / FPS, angle, "ease_in_out") for f, angle in zip(wave_frames, poses)]
            scene.set_keyframes(node, "rotation", walk if sign < 0 else walk[:62] + wave)
    scarf = scene.group("scarf", parent=walker, pivot=(9, -97), order=1)
    scene.shape("scarf-tail", curve((12, -98), ((-18, -115), (-47, -80), (-88, -103)),
                                   outline=stroke((190, 66, 47, 255), 15)), parent=scarf)
    track(scarf, "rotation", (7 * sin(f / 4) for f in frames))
    head = scene.shape("head", ellipse((-31, -209), (96, 96), fill=PAPER, stroke=stroke(INK, 11)),
                       parent=walker, pivot=(17, -161), order=3)
    scene.set_keyframes(head, "rotation", [(0, -3, "hold"), (62 / FPS, -3, "ease_in_out"), (72 / FPS, 8, "hold")])
    scene.shape("eye", ellipse((38, -177), (9, 13), fill=INK), parent=head)
    scene.shape("smile", curve((23, -150), ((29, -142), (37, -143), (46, -152)), outline=stroke(INK, 4)), parent="head")
    return scene


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--validator", type=Path, required=True, help="prebuilt validate_graph executable")
    parser.add_argument("output", type=Path, help="new project directory for graph.json")
    args = parser.parse_args()
    try:
        build_scene().save(args.output, validator=args.validator)
    except GraphError as error:
        parser.exit(1, f"{error}\n")
    except (OSError, TypeError, ValueError) as error:
        parser.exit(1, f"error: {error}\n")
    print("Saved graph.json.")


if __name__ == "__main__":
    main()
