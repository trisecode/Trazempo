"""Capture three courier poses and apply one to a fresh cast of profile rigs."""

import argparse
from types import MappingProxyType

from trazempo.graph import GraphError, SceneGraph, line, rect, stroke
from trazempo.poses import ARM_ROLES, Pose, apply_pose, capture_pose
from trazempo.rig import profile_character

if __package__:
    from .character_rigs import CAST, FLOOR, HEIGHT, WIDTH, paint, rgba
else:
    from character_rigs import CAST, FLOOR, HEIGHT, WIDTH, paint, rgba

_STUDIES = {
    'guard': ((-.075, .12), (10, -4), ((.51, .13, -31), (.60, .28, -24))),
    'crouch': ((-.10, .36), (27, -12), ((.43, .36, -17), (.50, .54, -5))),
}


def _hold(scene, node, **channels):
    for channel, value in channels.items():
        scene.set_keyframes(node, channel, [(0, value, 'hold')])


def capture_library(proportions, definition):
    """Author each static study independently and capture its controller values."""
    scene = SceneGraph(WIDTH, HEIGHT, duration=1/24, fps=24)
    poses = {}
    for name in ('rest', *_STUDIES):
        actor = definition.instantiate(scene, name)
        if name != 'rest':
            (hx, hy), (torso, head), arms = _STUDIES[name]
            leg_reach = sum(proportions.leg_lengths)
            arm_reach = sum(proportions.arm_lengths)
            _hold(scene, actor.node_id('hip'), x=hx*leg_reach, y=hy*leg_reach)
            _hold(scene, actor.node_id('torso'), rotation=torso)
            _hold(scene, actor.node_id('head'), rotation=head)
            for side, (x, y, pitch) in zip(('far', 'near'), arms):
                _hold(scene, actor.node_id(f'arm.{side}.target'), x=x*arm_reach, y=y*arm_reach)
                _hold(scene, actor.node_id(f'arm.{side}.hand'), rotation=pitch)
            # Leave the authored ankle targets and flat boots planted.
        poses[name] = capture_pose(name, actor)
    return MappingProxyType(poses)


def build(pose='rest'):
    """Build one render frame; the arms-only study overlays guard on crouch."""
    scene = SceneGraph(WIDTH, HEIGHT, duration=1/24, fps=24)
    scene.shape('paper', rect((0, 0), (WIDTH, HEIGHT), fill=rgba('f6ebd9')), order=-3)
    scene.shape('ground', rect((0, FLOOR), (WIDTH, HEIGHT-FLOOR), fill=rgba('e8d8bd')), order=-2)
    scene.shape('horizon', line((0, FLOOR), (WIDTH, FLOOR), stroke=stroke(rgba('baa98c'), 1)), order=-1)
    for name, x, dimensions in CAST:
        definition = profile_character(dimensions, paint=paint)
        library = capture_library(dimensions, definition)
        actor = definition.instantiate(scene, name)
        _hold(scene, actor.root_id, x=x, y=FLOOR-dimensions.neutral_floor_y)

        def load(name):
            return Pose.from_json(library[name].to_json())

        if pose == 'arms-only':
            apply_pose(load('crouch'), actor)
            apply_pose(load('guard'), actor, roles=ARM_ROLES)
        else:
            apply_pose(load(pose), actor)
    return scene


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', help='new project directory for graph.json')
    parser.add_argument('--validator', required=True, help='prebuilt validate_graph executable')
    parser.add_argument('--pose', choices=('rest', *_STUDIES, 'arms-only'), default='rest',
                        help='study to apply (arms-only overlays guard arms on crouch)')
    args = parser.parse_args()
    try:
        build(args.pose).save(args.output, validator=args.validator)
    except (GraphError, OSError) as error:
        parser.exit(1, f'error: {error}\n')
    print('Saved graph.json.')


if __name__ == '__main__':
    main()
