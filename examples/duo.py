"""Author Pip and Mox, two clockwork friends with different moves, as a v3 graph."""

import argparse
from pathlib import Path

from trazempo.graph import GraphError, SceneGraph, Template, ellipse, line, path, rect, stroke


def clockwork_friend() -> Template:
    friend = Template()
    ink = (27, 39, 62, 255)
    outline = stroke(ink, 4)
    limbs = stroke(ink, 10)
    friend.shape("leg-l", line((-22, -35), (-27, 0), stroke=limbs), order=-2)
    friend.shape("leg-r", line((22, -35), (27, 0), stroke=limbs), order=-2)
    friend.shape("body", rect((-42, -100), (84, 74), fill=(150, 185, 201, 255), stroke=outline))
    friend.shape("visor", ellipse((-47, -170), (94, 71), fill=(241, 251, 249, 255), stroke=outline))
    for eye, x in (("eye-l", -24), ("eye-r", 14)):
        friend.shape(eye, ellipse((x, -146), (10, 14), fill=ink), parent="visor")
    friend.shape("smile", path([
        {"op": "move_to", "to": [-11, -123]},
        {"op": "quad_to", "control": [0, -113], "to": [11, -123]},
    ], stroke=stroke(ink, 3)), parent="visor")
    arm = friend.group("arm", pivot=(39, -80), order=-1)
    friend.shape("winder", line((39, -80), (72, -113), stroke=limbs), parent=arm)
    friend.shape("knob", ellipse((63, -124), (22, 22), fill=(255, 211, 108, 255), stroke=outline),
                 parent=arm, order=1)
    return friend


def build_scene() -> SceneGraph:
    scene = SceneGraph(640, 360, duration=4, fps=24)
    scene.shape("backdrop", rect((0, 0), (640, 360), fill=(230, 244, 244, 255)), order=-20)
    scene.shape("floor", rect((0, 288), (640, 72), fill=(194, 221, 218, 255)), order=-10)
    friend = clockwork_friend()
    pip = scene.instantiate(friend, "pip")
    mox = scene.instantiate(friend, "mox", order=1)
    scene.set_fill(pip["body"], (64, 157, 214, 255))
    scene.set_fill(mox["body"], (233, 114, 89, 255))
    scene.set_keyframes("pip", "x", [(0, 154, "ease_in_out"), (2, 220, "ease_in_out"), (4, 154, "hold")])
    scene.set_keyframes("pip", "y", [(0, 282, "hold")])
    scene.set_keyframes(pip["arm"], "rotation", [(0, 45, "ease_out"), (1, -34, "ease_in_out"),
                                                  (1.5, 12, "ease_in_out"), (2, -30, "ease_in_out"),
                                                  (3, 45, "hold")])
    scene.set_keyframes("mox", "x", [(0, 470, "ease_in_out"), (2.5, 510, "ease_in_out"), (4, 470, "hold")])
    scene.set_keyframes("mox", "y", [(0, 282, "hold"), (1.5, 282, "ease_out"),
                                      (2, 244, "ease_in"), (2.5, 282, "hold")])
    scene.set_keyframes(mox["arm"], "rotation", [(0, 62, "hold"), (1.5, 62, "ease_out"),
                                                  (2, 0, "ease_in"), (2.5, 62, "hold")])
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
