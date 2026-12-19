"""Contact continuity and reach for pick-carry-place (v0.11 T3)."""

import unittest

from trazempo.graph import SceneGraph
from trazempo.manipulation import pick_and_place, sample_keys
from trazempo.props import PropDefinition
from trazempo.rig import ProfileProportions, profile_character

TIMES = {'reach': 0.4, 'grip': 0.8, 'lift': 1.2, 'place': 2.0, 'release': 2.4, 'end': 3.0}
BODIES = (ProfileProportions(111, 78, (76, 71), (96, 92)),
          ProfileProportions(176, 73, (115, 107), (155, 146)),
          ProfileProportions(144, 119, (100, 99), (119, 115)))


def _stage(proportions):
    scene = SceneGraph(1920, 1080, duration=3.2, fps=24)
    actor = profile_character(proportions).instantiate(scene, 'pip')
    for channel, value in (('x', 900.0), ('y', 600.0), ('scale', 2.0)):
        scene.set_keyframes(actor.root_id, channel, [(0, value, 'hold')])
    prop = PropDefinition('box').instantiate(scene, 'pip', at=(1100.0, 600.0))
    return scene, actor, prop


def _tracks(scene, node):
    motion = next(n for n in scene.snapshot()['nodes'] if n['id'] == node)['motion']
    # snapshot normalizes key times by duration; restore seconds for sampling.
    return ([(t * scene.duration, v, c) for t, v, c in motion['x']],
            [(t * scene.duration, v, c) for t, v, c in motion['y']])


class Manipulation(unittest.TestCase):
    def test_contact_continuous_at_every_boundary(self):
        for proportions in BODIES:
            scene, actor, prop = _stage(proportions)
            rest, place = (1100.0, 600.0), (700.0, 600.0)
            path = pick_and_place(scene, actor, prop, proportions, rest=rest, place=place, times=TIMES)
            px, py = _tracks(scene, prop.root_id)
            tx, ty = _tracks(scene, actor.node_id('arm.near.target'))
            offset = prop.grips['right']
            for t in (TIMES['grip'], TIMES['lift'], TIMES['place'], TIMES['release']):
                wrist = (900 + 2 * (0.08 * proportions.torso_width + sample_keys(tx, t)),
                         600 + 2 * (-0.86 * proportions.torso_length + sample_keys(ty, t)))
                root = (sample_keys(px, t), sample_keys(py, t))
                self.assertAlmostEqual(wrist[0], root[0] + offset[0], places=6)
                self.assertAlmostEqual(wrist[1], root[1] + offset[1], places=6)
            for t, expected in ((0.0, rest), (TIMES['grip'] - 1e-4, rest),
                                (TIMES['release'] + 1e-4, place), (3.1, place)):
                self.assertAlmostEqual(sample_keys(px, t), expected[0], places=3)
                self.assertAlmostEqual(sample_keys(py, t), expected[1], places=3)
            self.assertEqual(path[2][1], (rest[0] + offset[0], rest[1] + offset[1]))

    def test_no_jump_across_boundaries_and_reverse_seeks(self):
        scene, actor, prop = _stage(BODIES[0])
        pick_and_place(scene, actor, prop, BODIES[0], rest=(1100, 600), place=(700, 600), times=TIMES)
        px, py = _tracks(scene, prop.root_id)
        for t in TIMES.values():
            for eps in (1e-3, -1e-3):
                a = (sample_keys(px, t + eps), sample_keys(py, t + eps))
                b = (sample_keys(px, t - eps), sample_keys(py, t - eps))
                self.assertLess(abs(a[0] - b[0]), 1.0)
                self.assertLess(abs(a[1] - b[1]), 1.0)
        order = [2.2, 0.1, 1.5, 0.8, 2.9, 1.2]
        for t in order:
            self.assertEqual((sample_keys(px, t), sample_keys(py, t)),
                             (sample_keys(px, t), sample_keys(py, t)))

    def test_targets_stay_within_arm_reach(self):
        for proportions in BODIES:
            scene, actor, prop = _stage(proportions)
            pick_and_place(scene, actor, prop, proportions, rest=(1100, 600), place=(700, 600), times=TIMES)
            tx, ty = _tracks(scene, actor.node_id('arm.near.target'))
            reach = sum(proportions.arm_lengths)
            for keys in (tx, ty):
                for _, value, _ in keys:
                    self.assertLessEqual(abs(value), reach)
            for (_, x, _), (_, y, _) in zip(tx, ty):
                self.assertLessEqual((x * x + y * y) ** 0.5, reach)

    def test_rejects_bad_plans(self):
        scene, actor, prop = _stage(BODIES[0])
        bad = dict(TIMES, grip=0.9, reach=1.0)
        with self.assertRaises(ValueError):
            pick_and_place(scene, actor, prop, BODIES[0], rest=(1100, 600), place=(700, 600), times=bad)
        with self.assertRaises(ValueError):
            pick_and_place(scene, actor, prop, BODIES[0], grip='top', rest=(1100, 600), place=(700, 600), times=TIMES)
        with self.assertRaises(ValueError):
            pick_and_place(scene, actor, prop, BODIES[0], rest=(1100, 600), place=(700, 600), times=TIMES, lift=0)


if __name__ == '__main__':
    unittest.main()