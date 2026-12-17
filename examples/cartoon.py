"""Author The Lantern Visit, a four-second vector cartoon, as a v3 graph."""

import argparse
from pathlib import Path

from trazempo.graph import GraphError, SceneGraph, ellipse, path, rect, stroke

WIDTH, HEIGHT = 1920, 1080
INK, PLUM, DOWN, CREAM = "35283f", "706181", "bd8794", "ffe1bc"


def rgba(color):
    channels = tuple(bytes.fromhex(color))
    return channels if len(channels) == 4 else (*channels, 255)


def oval(scene, name, x, y, rx, ry, color, **layer):
    return scene.shape(name, ellipse((x - rx, y - ry), (2 * rx, 2 * ry), fill=rgba(color)), **layer)


def contour(scene, name, color, start, *segments, edge=None, **layer):
    """Draw a path from an origin and straight, quadratic or cubic segments."""
    commands = [{"op": "move_to", "to": start}]
    for segment in segments:
        command = {"op": {2: "line_to", 4: "quad_to", 6: "cubic_to"}[len(segment)], "to": segment[-2:]}
        if len(segment) == 4:
            command["control"] = segment[:2]
        elif len(segment) == 6:
            command.update(control1=segment[:2], control2=segment[2:4])
        commands.append(command)
    if color:
        commands.append({"op": "close"})
    return scene.shape(name, path(commands, fill=rgba(color) if color else None,
                                 stroke=stroke(rgba(edge[0]), edge[1]) if edge else None), **layer)


def track(scene, node, channel, *keys, curve="ease_in_out"):
    scene.set_keyframes(node, channel, [(time, value, curve) for time, value in keys])


def leaf(scene, name, x, y, dx, dy, color, **layer):
    return contour(scene, name, color, (x, y),
                   (x + dx * .24 - dy * .26, y + dy * .24 + dx * .26, x + dx, y + dy),
                   (x + dx * .63 + dy * .27, y + dy * .63 - dx * .27, x, y), **layer)


def woodland(scene):
    scene.shape("night", rect((0, 0), (WIDTH, HEIGHT), fill=rgba("102639")), order=-40)
    for i, (rx, ry, color) in enumerate(((810, 610, "183648"), (650, 520, "1d4050"), (486, 412, "224a55"))):
        oval(scene, f"sky-wash-{i}", 1010, 495, rx, ry, color, order=-39 + i)
    oval(scene, "moon-ring", 543, 241, 107, 107, "2a505a", order=-34)
    contour(scene, "crescent", "93c8bf", (567, 156), (454, 151, 424, 295, 533, 321),
            (576, 332, 604, 309, 620, 280), (549, 303, 480, 220, 567, 156), order=-33)
    for i, (x, y, r) in enumerate(((400, 184, 3), (632, 201, 5), (711, 105, 4), (784, 245, 3),
                                     (906, 170, 6), (1043, 271, 3), (1149, 126, 4), (1283, 218, 6),
                                     (1407, 170, 2), (1514, 313, 5), (640, 350, 4), (346, 383, 4))):
        contour(scene, f"sky-star-{i}", "6da29e", (x, y - 2*r), (x + r, y), (x, y + 2*r), (x - r, y), order=-32)
    for i, (x, top, bend, color) in enumerate(((368, 289, -48, "1a3a48"), (622, 426, 70, "1b3e4c"),
                                               (1107, 382, -72, "204754"), (1476, 248, 63, "1a3b48"),
                                               (1625, 370, -32, "193844"))):
        contour(scene, f"distant-tree-{i}", color, (x - 23, 859), (x + 18, 625, x + bend, top),
                (x + bend + 37, top + 61, x + 24, top + 332, x + 40, 847), order=-29)
        leaf(scene, f"distant-bough-{i}", x + bend // 2, top + 199, -110, -84, color, order=-28)
    contour(scene, "far-hill", "234c54", (0, 719), (242, 671, 310, 877, 644, 751),
            (979, 637, 1231, 830, 1539, 691), (1759, 615, 1920, 737), (1920, 1080), (0, 1080), order=-26)
    contour(scene, "clearing", "1b4148", (0, 853), (395, 923, 560, 747, 957, 799),
            (1182, 816, 1532, 935, 1920, 786), (1920, 1080), (0, 1080), order=-25)
    contour(scene, "clearing-rim", None, (239, 849), (492, 842, 631, 787, 785, 798), edge=("3f6766", 4), order=-24)
    oval(scene, "landing-shadow", 859, 815, 194, 25, "102c37", pivot=(859, 815), order=-23)
    track(scene, "landing-shadow", "x", (0, 0), (1.33, 0), (2.1, 119), (2.72, 119), (3.18, 85))
    track(scene, "landing-shadow", "scale", (0, 1), (1.35, 1), (1.76, .73), (2.1, 1), (2.76, 1), (2.99, .87), (3.18, 1))
    for side, x in ((1, 0), (-1, WIDTH)):
        def sx(offset):
            return x + side * offset

        contour(scene, f"trunk-{side}", "0d2936", (x, 0), (sx(213), 0),
                (sx(124), 203, sx(74), 630, sx(154), 850), (sx(190), 980, sx(271), 1060, sx(338), 1080),
                (x, 1080), order=-19)
        contour(scene, f"bough-{side}", "0d2936", (sx(89), 341), (sx(185), 220, sx(233), 248, sx(380), 166),
                (sx(260), 295, sx(162), 255, sx(83), 420), order=-18)
        for i, (lx, y, dx, dy) in enumerate(((180, 266, 64, -124), (223, 250, 107, 17), (274, 226, 38, -98),
                                              (109, 946, 82, -146), (134, 979, 137, -99), (161, 1001, 155, -27))):
            leaf(scene, f"foliage-{side}-{i}", sx(lx), y, side * dx, dy, "18404a" if i % 2 else "25515a", order=-17)
    for i, (x, y, size) in enumerate(((426, 921, 45), (482, 941, 27), (1457, 937, 34), (1526, 922, 51))):
        contour(scene, f"mushroom-stem-{i}", None, (x, y), (x - 9, y - 16, x, y - size), edge=("50827a", 8), order=-16)
        contour(scene, f"mushroom-cap-{i}", "639c87", (x - size / 2, y - size), (x, y - size * 2, x + size / 2, y - size),
                (x, y - size * .74, x - size / 2, y - size), order=-15)
        oval(scene, f"mushroom-spot-{i}", x + 5, y - size * 1.34, 4, 3, "a5c7a4", order=-14)


def owl(scene):
    root = scene.group("owl", order=0)
    track(scene, root, "x", (0, 818), (1.35, 818), (2.1, 948), (2.76, 948), (3.18, 909))
    track(scene, root, "y", (0, 800), (1.13, 800), (1.35, 811), (1.74, 645), (2.1, 800),
          (2.22, 808), (2.41, 800), (2.76, 809), (2.98, 738), (3.18, 800), (3.28, 807), (3.44, 800))
    track(scene, root, "scale", (0, 1), (1.14, 1.02), (1.35, .93), (1.55, 1.03), (2.04, 1),
          (2.22, .94), (2.41, 1), (2.76, .97), (2.98, 1.02), (3.28, .97), (3.44, 1))
    for side in (-1, 1):
        x = side * 72
        contour(scene, f"foot-{side}", "de976c", (x - 21, -44), (x + 18, -42),
                (x + 51, -2, x + 23, 4), (x + 8, 4, x + 5, -10), (x - 4, 14, x - 18, 0),
                (x - 22, -5, x - 16, -16), (x - 49, 2, x - 43, -17), edge=(INK, 5), parent=root, order=-2)
        wing = scene.group(f"wing-{side}", parent=root, pivot=(side * 127, -230), order=-1)
        contour(scene, f"wing-feathers-{side}", PLUM, (side * 110, -246),
                (side * 203, -287, side * 274, -182, side * 257, -104), (side * 244, -81, side * 224, -132),
                (side * 224, -88, side * 201, -107), (side * 182, -141, side * 117, -124, side * 110, -246),
                edge=(INK, 7), parent=wing)
        contour(scene, f"wing-stripe-{side}", None, (side * 169, -237), (side * 219, -210, side * 234, -166),
                edge=("aa819c", 8), parent=wing, order=1)
        track(scene, wing, "rotation", *((t + (.04 if side == 1 and t > 0 else 0), -side * angle)
              for t, angle in ((0, 0), (1.31, -8), (1.55, 68), (1.73, 12), (1.92, 60), (2.14, -4),
                               (2.38, 0), (2.78, 12), (2.96, 46), (3.16, 0), (3.31, -5), (3.49, 0))))
    contour(scene, "body", DOWN, (-157, -257), (-190, -207, -192, -139, -172, -102),
            (-195, -107, -161, -80), (-180, -80, -146, -65), (-123, -36, -95, -19, -70, -18),
            (32, 12, 150, -23, 176, -99), (210, -197, 148, -273, 97, -282), edge=(INK, 8), parent=root)
    oval(scene, "bib", 0, -112, 123, 82, "eeb2a1", parent=root, order=1)
    for i, (x, y) in enumerate(((-57, -112), (0, -104), (57, -112), (-28, -72), (28, -72))):
        contour(scene, f"bib-feather-{i}", None, (x - 13, y), (x, y + 19, x + 13, y),
                edge=("c98991", 5), parent=root, order=2)
    head = scene.group("head", parent=root, pivot=(0, -253), order=3)
    track(scene, head, "rotation", (0, -8), (.44, -10), (1.04, 9), (1.35, 14), (1.75, 2),
          (2.18, 10), (2.54, 17), (2.76, 4), (3.24, -6), (3.65, -9), (4, -6))
    contour(scene, "fluffy-crown", DOWN, (-184, -324), (-210, -373, -172, -431, -148, -442),
            (-163, -454, -170, -482, -163, -490), (-136, -471, -111, -479, -92, -451),
            (-46, -478, 21, -478, 62, -464), (84, -477, 90, -493, 99, -499), (119, -485, 116, -463),
            (146, -473, 163, -485), (171, -458, 158, -437), (187, -423, 203, -380, 189, -338),
            (209, -312, 187, -306), (200, -289, 170, -278), (132, -219, -98, -207, -156, -269),
            (-189, -277, -173, -293), (-205, -303, -184, -324), edge=(INK, 8), parent=head)
    contour(scene, "forehead-tuft", None, (-30, -443), (-2, -424, 25, -446), edge=("e1a4a3", 9), parent=head, order=1)
    for side in (-1, 1):
        x = side * 77
        tag = "left" if side < 0 else "right"
        oval(scene, f"mask-rim-{tag}", x, -338, 100, 104, "a56580", parent=head, order=1)
        oval(scene, f"mask-{tag}", x, -344, 94, 95, CREAM, parent=head, order=2)
        oval(scene, f"blush-{tag}", side * 125, -291, 28, 12, "efaa9a", parent=head, order=3)
        for i in range(3):
            oval(scene, f"freckle-{tag}-{i}", side * 125 + 13 * (i - 1), -294 + (i % 2) * 6,
                 2.5, 2.5, "c97782", parent=head, order=4)
        eye = scene.group(f"eye-{tag}", parent=head, order=4)
        oval(scene, f"iris-{tag}", x, -352, 41, 51, INK, parent=eye)
        oval(scene, f"iris-color-{tag}", x + 3, -342, 33, 37, "4c6178", parent=eye, order=1)
        oval(scene, f"pupil-{tag}", x + 5, -355, 30, 36, "241f35", parent=eye, order=2)
        oval(scene, f"gleam-{tag}", x - 7, -369, 12, 13, "fff2d5", parent=eye, order=3)
        oval(scene, f"pinlight-{tag}", x + 19, -337, 5, 5, "eed0ba", parent=eye, order=3)
        track(scene, eye, "x", (0, 4), (.58, 5), (.94, 18), (1.79, 21), (2.5, 22), (3.35, 17))
        track(scene, eye, "y", (0, 0), (.96, 5), (1.62, -9), (2.32, 9), (2.72, 3), (3.38, -7))
        lid = contour(scene, f"happy-lid-{tag}", None, (x - 36, -341), (x, -377, x + 36, -341),
                      edge=(INK, 9), parent=head, order=5)
        blink = ((0, 1), (.42, 0), (.5, 1), (2.53, 0), (2.68, 1), (3.60, 0), (3.71, 1))
        track(scene, eye, "opacity", *blink, curve="hold")
        track(scene, lid, "opacity", *((t, 1 - value) for t, value in blink), curve="hold")
    contour(scene, "beak", "f6ac62", (-25, -310), (-18, -338, 34, -324, 31, -309), (13, -272, -8, -279, -25, -310),
            edge=("854a57", 5), parent=head, order=6)
    contour(scene, "beak-glint", None, (-11, -315), (-1, -322, 10, -316), edge=("ffe0a1", 5), parent=head, order=7)


def firefly(scene):
    bug = scene.group("firefly", order=10)
    track(scene, bug, "x", (0, 1460), (.6, 1352), (1.04, 1252), (1.72, 1195), (2.05, 1238),
          (2.47, 1137), (2.77, 1192), (3.25, 1317), (3.93, 1440), curve="ease_out")
    track(scene, bug, "y", (0, 495), (.6, 378), (1.04, 455), (1.72, 354), (2.05, 488),
          (2.47, 508), (2.77, 429), (3.25, 322), (3.93, 443))
    glow = scene.group("lantern-glow", parent=bug, order=-3)
    for i, (radius, color) in enumerate(((120, "f2e7800b"), (88, "f2e78014"), (62, "f2e78028"), (37, "f9d47f48"))):
        oval(scene, f"glow-ring-{i}", 0, 4, radius, radius, color, parent=glow, order=i)
    track(scene, glow, "scale", (0, .8), (.52, 1.05), (1.04, .7), (1.72, .94), (2.35, .88), (2.55, 1.46), (2.94, .75), (4, 1.03))
    for side in (-1, 1):
        wing = leaf(scene, f"firefly-wing-{side}", 0, -3, side * 32, -28, "b7e1c6d4", parent=bug, order=-1)
        # Leaves stand in for the wings; their origins lie at the wing hinges.
        track(scene, wing, "rotation", *((i / 12, side * (34 if i % 2 else -20)) for i in range(49)))
    oval(scene, "lantern", 0, 6, 16, 18, "ffda79", parent=bug)
    oval(scene, "lantern-hotspot", -3, 7, 11, 11, "fff7be", parent=bug, order=1)
    oval(scene, "firefly-head", 0, -12, 11, 9, "55465a", parent=bug, order=2)
    oval(scene, "firefly-eye", -5, -13, 2, 2, "fff7be", parent=bug, order=3)
    for i, (x, y, size) in enumerate(((37, 25, 8), (-44, -18, 6), (4, -49, 5), (-27, 46, 4))):
        mote = contour(scene, f"spark-{i}", "fff0aa", (x, y - 2*size), (x + size, y), (x, y + 2*size),
                       (x - size, y), parent=glow, order=5)
        track(scene, mote, "opacity", (0, .5), (.65 + .05*i, .9), (1.27, .1), (2.3, .25), (2.55 + .04*i, 1), (3.1, 0), (4, .6))


def build_scene() -> SceneGraph:
    scene = SceneGraph(WIDTH, HEIGHT, duration=4, fps=24)
    woodland(scene)
    owl(scene)
    firefly(scene)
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
