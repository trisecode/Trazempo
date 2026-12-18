"""Render two instances of one scout; --edited changes only the left scout."""

import argparse

from trazempo.character import CharacterDefinition
from trazempo.graph import GraphError, SceneGraph, Template, ellipse, rect, stroke

INK = (21, 31, 50, 255)
OUTLINE = stroke(INK, 2.5)


def scout():
    art = Template()
    torso = art.group("torso")
    arm = art.group("arm-right", parent=torso, order=-1, pivot=(19, -30))
    art.shape("sleeve", rect((16, -34), (15, 43), fill=(173, 191, 209, 255), stroke=OUTLINE),
              parent=arm)
    art.shape("glove", ellipse((16, 0), (15, 15), fill=INK), parent=arm)
    for x, side in ((-18, "left"), (5, "right")):
        art.shape(f"boot-{side}", rect((x, 8), (13, 35), fill=INK), parent=torso, order=-2)
    art.shape("vest", rect((-22, -37), (44, 56), fill=(192, 84, 83, 255), stroke=OUTLINE),
              parent=torso)
    art.shape("cloak", ellipse((-29, -44), (58, 69), fill=(113, 131, 196, 255), stroke=OUTLINE),
              parent=torso)
    art.shape("badge", rect((-13, -23), (26, 9), fill=(236, 143, 162, 255), stroke=OUTLINE),
              parent=torso, order=1)
    art.shape("helmet", ellipse((-24, -68), (48, 36), fill=(211, 225, 234, 255), stroke=OUTLINE),
              parent=torso, order=2)
    art.shape("visor", ellipse((-15, -59), (33, 13), fill=INK), parent=torso, order=3)
    return CharacterDefinition(art, controls={"torso": torso, "arm.right": arm, "accent": "badge"},
                               garments={"vest": "vest", "cloak": "cloak"}, default_garment="vest")


def pair(*, edited=False):
    scene = SceneGraph(320, 180, duration=1, fps=2)
    scene.shape("stage", rect((0, 0), (320, 180), fill=(42, 51, 70, 255)), order=-1)
    original = scout()
    left = original.instantiate(scene, "left")
    right = original.variant(garment="cloak", colors={"accent": (255, 195, 93, 255)},
                             pose={"arm.right": -52}).instantiate(scene, "right")
    for actor, x in ((left, 80), (right, 240)):
        scene.set_keyframes(actor.root_id, "x", [(0, x, "hold")])
        scene.set_keyframes(actor.root_id, "y", [(0, 108, "hold")])
    if edited:
        left.override(garment="cloak", colors={"accent": (62, 224, 173, 255)},
                      pose={"arm.right": -115})
    return scene


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", help="new graph project directory")
    parser.add_argument("--validator", required=True, help="path to the built validate_graph executable")
    parser.add_argument("--edited", action="store_true", help="change the left scout's garment, badge and pose")
    args = parser.parse_args()
    try:
        pair(edited=args.edited).save(args.output, validator=args.validator)
    except (GraphError, OSError) as error:
        parser.exit(1, f"error: {error}\n")
    print("Saved graph.json.")


if __name__ == "__main__":
    main()
