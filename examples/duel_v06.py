"""Duelo en las salinas v0.6 — author the eight-second native vector cut."""

import argparse
from pathlib import Path

from trazempo.graph import GraphError, SceneGraph, rect

if __package__:
    from .cartoon import contour
    from .duel_action import COUNTER, COUNTER_SPOT, FRAMES, IMPACTS, TURNS, full_action
    from .duel_rig import BLACK, exposure, pose_fighter
else:
    from cartoon import contour
    from duel_action import COUNTER, COUNTER_SPOT, FRAMES, IMPACTS, TURNS, full_action
    from duel_rig import BLACK, exposure, pose_fighter

WIDTH, HEIGHT, FPS = 1920, 1080, 24


def build(*, silhouette: bool = False) -> SceneGraph:
    """Stage the same editable performance on white or in the painted salt basin."""
    scene = SceneGraph(WIDTH, HEIGHT, duration=FRAMES/FPS, fps=FPS)
    if silhouette:
        scene.shape("white-stage", rect((0, 0), (WIDTH, HEIGHT), fill=(255,)*4), order=-30)
    poses = tuple(full_action())
    rigs = {bearer: pose_fighter(scene, poses, bearer=bearer, later_turns=TURNS,
                                 impacts=IMPACTS, compact=True) for bearer in (True, False)}
    spot = scene.group("hammer_bearer--counter_spot", parent=rigs[True]["coat"])
    for axis, value in zip(("x", "y"), COUNTER_SPOT):
        scene.set_keyframes(spot, axis, [(0, value, "hold")])
    palm = contour(scene, "courier--counter_palm", BLACK if silhouette else "f7b18a",
                   (-16,-8), (-7,-14), (4,-10), (8,-27), (15,-28), (15,-14),
                   (24,-23), (29,-20), (22,-7), (32,-11), (35,-6), (21,5),
                   (24,13), (8,18), (-11,11), parent=rigs[False]["right_wrist"], order=1)
    exposure(scene, {"fist": rigs[False]["right_hand"], "palm": palm},
             ("fist",), ("palm",), (COUNTER-2, COUNTER+3))
    if not silhouette:
        if __package__:
            from .duel_costume import paint
        else:
            from duel_costume import paint
        paint(scene, rigs, poses)
    return scene


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new project directory for graph.json")
    parser.add_argument("--validator", type=Path, required=True, help="prebuilt validate_graph executable")
    parser.add_argument("--silhouette", action="store_true", help="white-stage choreography without color or effects")
    args = parser.parse_args()
    try:
        build(silhouette=args.silhouette).save(args.output, validator=args.validator)
    except (GraphError, OSError, TypeError, ValueError) as error:
        parser.exit(1, f"error: {error}\n")
    print("Saved graph.json.")


if __name__ == "__main__":
    main()
