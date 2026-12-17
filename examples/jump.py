"""Save Scout's jumping salute at 4 s and 8 s with the same manual adjustments."""
import argparse
from pathlib import Path

from trazempo import Scene


def jump():
    scene = Scene('scout', 'jump', [(192, 171), (0, -45), (0, -35)], duration=4)
    scene.set_keyframes('opacity', [(0, 0, 'ease_out'), (0.45, 1, 'hold')])
    scene.set_keyframes('x', [
        (0, -130, 'hold'), (0.5, -130, {'bezier': [0.3, 0, 0.65, 1]}), (2.4, 55, 'hold')])
    scene.set_keyframes('y', [
        (0, 37, 'hold'), (0.4, 37, 'ease_in'), (0.65, 45, 'ease_out'),
        (1.5, -22, 'ease_in'), (2.35, 37, 'ease_out'), (2.55, 33, 'ease_in'), (2.8, 37, 'hold')])
    scene.set_keyframes('rotation', [(0.65, 0, 'ease_in_out'), (2.35, 360, 'hold')])
    scene.set_keyframes('scale', [
        (0, 0.84, 'hold'), (0.4, 0.84, 'ease_in'), (0.65, 0.75, 'ease_out'),
        (1.5, 0.92, 'ease_in'), (2.35, 0.8, 'ease_out'), (2.8, 0.84, 'hold')])
    scene.set_keyframes('shoulder', [(0, 140, 'hold'), (0.65, 140, 'ease_out'),
        (1.5, 85, 'ease_in'), (2.35, 135, 'ease_in_out'), (2.95, 43, 'hold')])
    scene.set_rotation('elbow', [(0, 5), (0.59, 5), (0.74, -43), (1, -43)])
    scene.set_keyframes('wrist', [(2.8, 0, 'ease_out'), (3, -20, 'ease_in_out'),
        (3.25, 20, 'ease_in_out'), (3.5, -20, 'ease_in_out'), (3.75, 20, 'ease_out'), (4, 0, 'hold')])
    return scene


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--pose', type=Path, required=True)
    parser.add_argument('output', type=Path, help='new parent directory for both projects')
    args = parser.parse_args()
    args.output.mkdir()
    scene = jump()
    edits = [dict(character='scout', action='jump', joint='wrist',
                  rotation=[(0.8, 0), (0.875, 12), (0.95, 0)]),
             dict(character='scout', action='jump', property='x', delta=[(0, 0), (0.5, 8), (1, 0)])]
    original = scene.save(args.output / 'jump-4s', pose=args.pose, edits=edits)
    scene.duration = 8
    scene.save(args.output / 'jump-8s', pose=args.pose, edits_from=original)


if __name__ == '__main__':
    main()
