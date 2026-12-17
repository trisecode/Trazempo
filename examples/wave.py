"""Program a robot wave, then retime it without rewriting the wrist correction."""

import argparse
from pathlib import Path

from trazempo import PoseError, Scene, render_svg


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pose", type=Path, required=True, help="prebuilt local pose executable")
    parser.add_argument("output", type=Path, help="new directory for both versions and the SVG")
    args = parser.parse_args()

    scene = Scene("python-scout", "python-wave", [(192, 171), (0, -45), (0, -35)])
    times = (0, 0.2, 0.5, 0.8, 1)
    for joint, angles in (
        ("shoulder", (55, 40, 12, 40, 55)),
        ("elbow", (-38, -14, 16, -24, -38)),
        ("wrist", (-6, 18, -10, 18, -6)),
    ):
        scene.set_rotation(joint, zip(times, angles))
    edits = [{
        "character": scene.character,
        "action": scene.action,
        "joint": "wrist",
        "rotation": [(0.375, 0), (0.5, 30), (0.625, 0)],
    }]

    try:
        args.output.mkdir()
        original = scene.save(args.output / "wave-2s", pose=args.pose, edits=edits)
        scene.duration = 4
        retimed = scene.save(args.output / "wave-4s", pose=args.pose, edits_from=original)
        svg = render_svg(retimed, pose=args.pose)
        with (args.output / "preview.svg").open("xb") as preview:
            preview.write(svg)
    except PoseError as error:
        parser.exit(1, f"{error}\n")
    except (OSError, TypeError, ValueError) as error:
        parser.exit(1, f"error: {error}\n")
    print("Saved wave-2s, wave-4s, and preview.svg.")


if __name__ == "__main__":
    main()
