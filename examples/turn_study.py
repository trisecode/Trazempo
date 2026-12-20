"""A four-second round trip for the three production rigs, in one fixed camera."""
import argparse
from pathlib import Path

from trazempo.graph import SceneGraph, rect
from examples.cast_v07 import build as performance
from examples.turn_art import install_turn_art


def place(scene, body, center, direction):
    # Retain the fitted costume and the last, double-support recovery pose.
    # Travel in the motion study lives on the hip and both plant targets;
    # recenter all three, not just the hip, before turning about the actor.
    source, _, actor = performance(body)
    root = actor.root_id
    origin = source._nodes[root+'--hip']['motion']['x'][-1][1]
    for node_id, node in source._nodes.items():
        if not node_id.startswith(root+'--'):
            continue
        for channel, keys in node.get('motion', {}).items():
            value = keys[-1][1]
            if channel == 'x' and node_id in (root+'--hip', root+'--near_leg', root+'--far_leg'):
                value = round(value-origin, 6)
            source.set_keyframes(node_id, channel, [(0, value, 'hold')])
    source.duration = scene.duration
    source.set_keyframes(root, 'x', [(0, center, 'hold')])
    source.set_keyframes(root, 'y', [(0, 950 - 843, 'hold')])
    install_turn_art(source, actor, body)
    actor.face(direction)
    actor.turn_to('right' if direction == 'left' else 'left', start=.5, duration=1, support='near')
    actor.turn_to(direction, start=2.5, duration=1, support='far')
    scene._insert({k: v for k, v in source._nodes.items() if k == root or k.startswith(root+'--')})


def build():
    scene = SceneGraph(1920, 1080, duration=4, fps=24)
    scene.shape('wall', rect((0, 0), (1920, 950), fill=(227, 231, 225, 255)), order=-2)
    scene.shape('floor', rect((0, 950), (1920, 130), fill=(126, 148, 151, 255)), order=-1)
    for i, body in enumerate(('short', 'tall', 'broad')):
        place(scene, body, 360 + 600*i, 'left' if i == 1 else 'right')
    return scene


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    parser.add_argument('--validator', type=Path, required=True)
    args = parser.parse_args()
    build().save(args.output, validator=args.validator)
