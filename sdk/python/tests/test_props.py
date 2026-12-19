"""Contracts for reusable props, grips and hand poses (v0.11 T2)."""

import unittest

from trazempo.graph import SceneGraph
from trazempo.props import HAND_POSES, PropDefinition, apply_hand_pose
from trazempo.rig import ProfileProportions, profile_character


class _Actor:
    def __init__(self, namespace):
        self.namespace = namespace

    def node_id(self, role):
        return f'{self.namespace}-{role}'


class Props(unittest.TestCase):
    def test_box_grips_and_supports(self):
        box = PropDefinition('box', width=160, height=140)
        left, right = box.grips['left'], box.grips['right']
        self.assertEqual(left[1], right[1])
        self.assertEqual(left[0], -right[0])
        self.assertEqual(box.supports['bottom'], (0.0, 0.0))
        self.assertEqual(box.supports['top'], (0.0, -140.0))

    def test_door_handle_must_lie_on_leaf(self):
        PropDefinition('door', width=150, height=780, handle_radius=130)
        with self.assertRaises(ValueError):
            PropDefinition('door', width=150, handle_radius=150)
        with self.assertRaises(ValueError):
            PropDefinition('crate')
        with self.assertRaises(ValueError):
            PropDefinition('box', width=0)

    def test_instances_are_namespaced_and_stable(self):
        scene = SceneGraph(1920, 1080, duration=1, fps=24)
        box = PropDefinition('box')
        a = box.instantiate(scene, 'pip', at=(100, 200))
        b = box.instantiate(scene, 'oro', at=(300, 400))
        self.assertNotEqual(a.root_id, b.root_id)
        ids = {n['id'] for n in scene.snapshot()['nodes']}
        for part in ('body', 'lid', 'handle-left', 'handle-right'):
            self.assertIn(a.node_id(part), ids)
            self.assertIn(b.node_id(part), ids)
        self.assertEqual(a.grip_world('left'), (20.0, 130.0))
        self.assertEqual(b.support_world('top'), (300.0, 260.0))
        with self.assertRaises(ValueError):
            box.instantiate(scene, 'pip', at=(0, 0))

    def test_props_coexist_with_all_three_bodies(self):
        bodies = (ProfileProportions(111, 78, (76, 71), (96, 92)),
                  ProfileProportions(176, 73, (115, 107), (155, 146)),
                  ProfileProportions(144, 119, (100, 99), (119, 115)))
        for i, proportions in enumerate(bodies):
            scene = SceneGraph(1920, 1080, duration=1, fps=24)
            actor = profile_character(proportions).instantiate(scene, f'body{i}')
            box = PropDefinition('box').instantiate(scene, f'body{i}', at=(900, 600))
            ids = {n['id'] for n in scene.snapshot()['nodes']}
            self.assertIn(actor.root_id, ids)
            self.assertIn(box.node_id('handle-left'), ids)
            for point in box.definition.grips.values():
                x, y = box.world(point)
                self.assertTrue(0 <= x <= 1920 and 0 <= y <= 1080)
            apply_hand_pose(scene, actor, 'near', 'grip', 0.25)

    def test_sequential_poses_accumulate_on_one_track(self):
        scene = SceneGraph(1920, 1080, duration=2, fps=24)
        actor = _Actor('pip')
        scene.group(actor.node_id('arm.near.hand'))
        for t, pose in ((0.0, 'open'), (0.5, 'grip'), (1.5, 'release')):
            apply_hand_pose(scene, actor, 'near', pose, t)
        node = next(n for n in scene.snapshot()['nodes'] if n['id'] == actor.node_id('arm.near.hand'))
        self.assertEqual(node['motion']['rotation'],
                         [[0.0, 0.0, 'hold'], [0.25, -18.0, 'hold'], [0.75, 8.0, 'hold']])
        apply_hand_pose(scene, actor, 'near', 'grip', 0.5)
        node = next(n for n in scene.snapshot()['nodes'] if n['id'] == actor.node_id('arm.near.hand'))
        self.assertEqual(len(node['motion']['rotation']), 3)

    def test_hand_poses_key_only_the_hand(self):
        scene = SceneGraph(1920, 1080, duration=1, fps=24)
        actor = _Actor('pip')
        scene.group(actor.node_id('arm.near.hand'))
        before = scene.to_json()
        apply_hand_pose(scene, actor, 'near', 'grip', 0.5)
        node = next(n for n in scene.snapshot()['nodes'] if n['id'] == actor.node_id('arm.near.hand'))
        self.assertEqual(node['motion']['rotation'], [[0.5, -18.0, 'hold']])
        self.assertNotEqual(scene.to_json(), before)
        for pose in HAND_POSES.values():
            self.assertTrue(0.0 <= pose['curl'] <= 1.0)
        with self.assertRaises(ValueError):
            apply_hand_pose(scene, actor, 'near', 'wave', 0)
        with self.assertRaises(ValueError):
            apply_hand_pose(scene, actor, 'middle', 'grip', 0)


if __name__ == '__main__':
    unittest.main()