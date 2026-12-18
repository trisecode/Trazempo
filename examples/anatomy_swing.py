"""Build a bilateral FK swing, fixed IK contact, then release (v3 graph)."""

import argparse

from trazempo.body import body_template
from trazempo.graph import SceneGraph, ellipse, line, rect, stroke
from trazempo.pose_blend import FixedArm

FPS = 24
FRAMES = 64
LENGTHS = (64, 52)
LIMITS = (30, 175)
ENGAGE = (16 / FPS, 24 / FPS)
RELEASE = (40 / FPS, 47 / FPS)


def build_scene(*, direct=False):
    """Use the same pose beats with linear wrist chords for the direct control."""
    graph = SceneGraph(400, 270, duration=FRAMES / FPS, fps=FPS)
    rig = body_template(profile="human", arm_lengths=LENGTHS, torso_offset=(0, -75),
                        left_shoulder_offset=(-32, -10), right_shoulder_offset=(32, -10))
    ids = graph.instantiate(rig, "study")
    background = (22, 28, 40, 255)
    torso = (84, 99, 125, 255)
    graph.shape("background", rect((0, 0), (400, 270), fill=background), order=-2)
    graph.shape("trunk", ellipse((-38, -16), (76, 110), fill=torso), parent=ids["torso"], order=-1)
    graph.shape("head", ellipse((-18, -64), (36, 44), fill=torso), parent=ids["torso"], order=-1)
    for axis, value in (("x", 200), ("y", 194)):
        graph.set_keyframes(ids["hip"], axis, [(0, value, "hold")])

    for side, bend, color, mirror in (("left", "counterclockwise", (105, 222, 201, 255), True),
                                       ("right", "clockwise", (255, 163, 115, 255), False)):
        arm = FixedArm(LENGTHS, bend, LIMITS)
        fk = [(frame / FPS, 180 - heading if mirror else heading, interior)
              for frame, heading, interior in ((0, 105, 142), (24, 18, 125), (40, 18, 125), (63, 97, 150))]
        contact = arm.fk_wrist(*fk[1][1:])
        controller = ids[f"{side}_arm"]
        if direct:
            chords = [(t, arm.fk_wrist(h, a)) for t, h, a in fk]
            tracks = {axis: [(t, p[i], "linear") for t, p in chords] for i, axis in enumerate("xy")}
        else:
            tracks = arm.bake(fk, [(ENGAGE[1], contact)], engage=ENGAGE, release=RELEASE)
        for axis, keys in tracks.items():
            graph.set_keyframes(controller, axis, keys)
        sx = 168 if mirror else 232
        px, py = sx + contact[0], 109 + contact[1]
        graph.shape(f"{side}-anchor", ellipse((px - 10, py - 10), (20, 20),
                    stroke=stroke((225, 234, 246, 255), 2)))
        for socket, length, width in (("upper", LENGTHS[0], 14), ("forearm", LENGTHS[1], 10)):
            link = graph.shape(f"{side}-{socket}", line((0, 0), (length, 0), stroke=stroke(color, width)),
                               parent=controller)
            graph.set_socket(link, socket)
            joint = graph.shape(f"{side}-{socket}-joint", ellipse((-7, -7), (14, 14), fill=color),
                                parent=controller)
            graph.set_socket(joint, socket)
        graph.shape(f"{side}-hand", ellipse((-6, -6), (12, 12), fill=color), parent=ids[f"{side}_wrist"])
    return graph


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", help="new project directory")
    parser.add_argument("--validator", required=True, help="native validate_graph executable")
    parser.add_argument("--direct", action="store_true", help="save the linear-target comparison")
    args = parser.parse_args()
    build_scene(direct=args.direct).save(args.output, validator=args.validator)


if __name__ == "__main__":
    main()
