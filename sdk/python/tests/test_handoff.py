"""Shared-grip handoff continuity, reach and control transfer (v0.11 T7)."""

import unittest

from trazempo.graph import SceneGraph
from trazempo.handoff import hand_over
from trazempo.manipulation import sample_keys
from trazempo.props import HAND_POSES, PropDefinition
from trazempo.rig import ProfileProportions, profile_character

TIMES = {'reach': 0.4, 'grip': 0.8, 'share0': 1.2, 'transfer': 1.5,
         'share1': 1.9, 'rest': 2.4, 'end': 3.0}
GIVER = ProfileProportions(111, 78, (76, 71), (96, 92))
RECEIVER = ProfileProportions(176, 73, (115, 107), (155, 146))
GIVER_ROOT = (700.0, 600.0, 2.0)
RECEIVER_ROOT = (1250.0, 600.0, 1.6)
STATION = (900.0, 600.0)
REST = (1100.0, 600.0)
SCALE = 2.0


def _stage(receiver_x=RECEIVER_ROOT[0]):
    scene = SceneGraph(1920, 1080, duration=3.2, fps=24)
    giver = profile_character(GIVER).instantiate(scene, 'pip')
    for channel, value in (('x', GIVER_ROOT[0]), ('y', GIVER_ROOT[1]), ('scale', GIVER_ROOT[2])):
        scene.set_keyframes(giver.root_id, channel, [(0, value, 'hold')])
    receiver = profile_character(RECEIVER).instantiate(scene, 'oro')
    for channel, value in (('x', receiver_x), ('y', RECEIVER_ROOT[1]), ('scale', RECEIVER_ROOT[2])):
        scene.set_keyframes(receiver.root_id, channel, [(0, value, 'hold')])
    prop = PropDefinition('box').instantiate(scene, 'handoff', at=STATION)
    return scene, giver, receiver, prop, {n['id'] for n in scene.snapshot()['nodes']}


def _tracks(scene, node):
    motion = next(n for n in scene.snapshot()['nodes'] if n['id'] == node)['motion']
    # snapshot normalizes key times by duration; restore seconds for sampling.
    return ([(t * scene.duration, v, c) for t, v, c in motion['x']],
            [(t * scene.duration, v, c) for t, v, c in motion['y']])


class Handoff(unittest.TestCase):
    def test_contact_continuous_at_every_boundary(self):
        scene, giver, receiver, prop, _ = _stage()
        result = hand_over(scene, giver, receiver, prop, GIVER, RECEIVER, TIMES,
                           giver_at=STATION, receiver_at=REST, scale=SCALE)
        px, py = _tracks(scene, prop.root_id)
        g_wrists = _tracks(scene, giver.node_id('arm.near.target'))
        r_wrists = _tracks(scene, receiver.node_id('arm.near.target'))
        left, right = prop.grips['left'], prop.grips['right']
        exchange = result['exchange']
        self.assertAlmostEqual(exchange[0], (GIVER_ROOT[0] + GIVER_ROOT[2] * 0.08 * GIVER.torso_width
                                             + RECEIVER_ROOT[0] + RECEIVER_ROOT[2] * 0.08 * RECEIVER.torso_width) / 2,
                               places=6)
        self.assertAlmostEqual(exchange[1], STATION[1] - 60 * SCALE, places=6)
        checks = ((TIMES['grip'], g_wrists, GIVER, GIVER_ROOT, left),
                  (TIMES['share0'], g_wrists, GIVER, GIVER_ROOT, left),
                  (TIMES['share1'], g_wrists, GIVER, GIVER_ROOT, left),
                  (TIMES['share0'], r_wrists, RECEIVER, RECEIVER_ROOT, right),
                  (TIMES['share1'], r_wrists, RECEIVER, RECEIVER_ROOT, right),
                  (TIMES['rest'], r_wrists, RECEIVER, RECEIVER_ROOT, right))
        for t, keys, proportions, root, offset in checks:
            shoulder = (0.08 * proportions.torso_width, -0.86 * proportions.torso_length)
            wrist = (root[0] + root[2] * (shoulder[0] + sample_keys(keys[0], t)),
                     root[1] + root[2] * (shoulder[1] + sample_keys(keys[1], t)))
            root_prop = (sample_keys(px, t), sample_keys(py, t))
            self.assertAlmostEqual(wrist[0], root_prop[0] + offset[0], places=6, msg=f'x at t={t}')
            self.assertAlmostEqual(wrist[1], root_prop[1] + offset[1], places=6, msg=f'y at t={t}')
        # the prop rides each carrier between the stations too
        for t, keys, proportions, root, offset in (((TIMES['grip'] + TIMES['share0']) / 2, g_wrists,
                                                    GIVER, GIVER_ROOT, left),
                                                   ((TIMES['share1'] + TIMES['rest']) / 2, r_wrists,
                                                    RECEIVER, RECEIVER_ROOT, right)):
            shoulder = (0.08 * proportions.torso_width, -0.86 * proportions.torso_length)
            wrist = (root[0] + root[2] * (shoulder[0] + sample_keys(keys[0], t)),
                     root[1] + root[2] * (shoulder[1] + sample_keys(keys[1], t)))
            root_prop = (sample_keys(px, t), sample_keys(py, t))
            self.assertAlmostEqual(wrist[0], root_prop[0] + offset[0], places=6)
            self.assertAlmostEqual(wrist[1], root_prop[1] + offset[1], places=6)
        # static through the whole shared interval, station holds at the ends
        for t in (TIMES['share0'] + 1e-3, TIMES['transfer'], TIMES['share1'] - 1e-3):
            self.assertAlmostEqual(sample_keys(px, t), exchange[0], places=6)
            self.assertAlmostEqual(sample_keys(py, t), exchange[1], places=6)
        for t, expected in ((0.0, STATION), (TIMES['grip'] - 1e-4, STATION),
                            (TIMES['rest'] + 1e-4, REST), (3.1, REST)):
            self.assertAlmostEqual(sample_keys(px, t), expected[0], places=3)
            self.assertAlmostEqual(sample_keys(py, t), expected[1], places=3)

    def test_no_jump_across_boundaries_and_reverse_seeks(self):
        scene, giver, receiver, prop, _ = _stage()
        hand_over(scene, giver, receiver, prop, GIVER, RECEIVER, TIMES,
                  giver_at=STATION, receiver_at=REST, scale=SCALE)
        tracks = [_tracks(scene, prop.root_id),
                  _tracks(scene, giver.node_id('arm.near.target')),
                  _tracks(scene, receiver.node_id('arm.near.target'))]
        for keys in tracks:
            for t in TIMES.values():
                # the lift slope is steep (1200 px/s), so probe tightly: the
                # keyed boundary values are equal, only the slope kinks.
                for eps in (1e-6, -1e-6):
                    a = (sample_keys(keys[0], t + eps), sample_keys(keys[1], t + eps))
                    b = (sample_keys(keys[0], t - eps), sample_keys(keys[1], t - eps))
                    self.assertLess(abs(a[0] - b[0]), 1.0, msg=f'x across t={t}')
                    self.assertLess(abs(a[1] - b[1]), 1.0, msg=f'y across t={t}')
        order = [3.0, 1.5, 0.4, 2.4, 0.8, 1.9, 1.2, 0.0, 2.9]
        for keys in tracks:
            forward = [(sample_keys(keys[0], t), sample_keys(keys[1], t)) for t in order]
            backward = [(sample_keys(keys[0], t), sample_keys(keys[1], t)) for t in reversed(order)]
            self.assertEqual(forward, list(reversed(backward)))

    def test_targets_stay_within_arm_reach(self):
        for proportions, root in ((GIVER, GIVER_ROOT), (RECEIVER, RECEIVER_ROOT)):
            scene, giver, receiver, prop, _ = _stage()
            actor = giver if proportions is GIVER else receiver
            hand_over(scene, giver, receiver, prop, GIVER, RECEIVER, TIMES,
                      giver_at=STATION, receiver_at=REST, scale=SCALE)
            tx, ty = _tracks(scene, actor.node_id('arm.near.target'))
            reach = sum(proportions.arm_lengths)
            for keys in (tx, ty):
                for _, value, _ in keys:
                    self.assertLessEqual(abs(value), reach)
            for (_, x, _), (_, y, _) in zip(tx, ty):
                self.assertLessEqual((x * x + y * y) ** 0.5, reach)

    def test_single_prop_node_and_pose_swap_once(self):
        scene, giver, receiver, prop, before = _stage()
        hand_over(scene, giver, receiver, prop, GIVER, RECEIVER, TIMES,
                  giver_at=STATION, receiver_at=REST, scale=SCALE)
        after = [n['id'] for n in scene.snapshot()['nodes']]
        self.assertEqual(set(after), before)
        self.assertEqual(sum(1 for node_id in after if node_id == prop.root_id), 1)
        g_rot = [(t * scene.duration, v) for t, v, _ in
                 next(n for n in scene.snapshot()['nodes']
                      if n['id'] == giver.node_id('arm.near.hand'))['motion']['rotation']]
        r_rot = [(t * scene.duration, v) for t, v, _ in
                 next(n for n in scene.snapshot()['nodes']
                      if n['id'] == receiver.node_id('arm.near.hand'))['motion']['rotation']]
        self.assertEqual(g_rot, [(0.0, HAND_POSES['open']['wrist_pitch']),
                                 (TIMES['grip'], HAND_POSES['grip']['wrist_pitch']),
                                 (TIMES['transfer'], HAND_POSES['release']['wrist_pitch'])])
        self.assertEqual(r_rot, [(0.0, HAND_POSES['open']['wrist_pitch']),
                                 (TIMES['transfer'], HAND_POSES['grip']['wrist_pitch'])])

    def test_rejects_bad_plans(self):
        scene, giver, receiver, prop, _ = _stage()
        with self.assertRaises(ValueError):
            hand_over(scene, giver, receiver, prop, GIVER, RECEIVER,
                      {k: v for k, v in TIMES.items() if k != 'share0'},
                      giver_at=STATION, receiver_at=REST, scale=SCALE)
        with self.assertRaises(ValueError):
            hand_over(scene, giver, receiver, prop, GIVER, RECEIVER, dict(TIMES, apex=1.0),
                      giver_at=STATION, receiver_at=REST, scale=SCALE)
        with self.assertRaises(ValueError):
            hand_over(scene, giver, receiver, prop, GIVER, RECEIVER, dict(TIMES, transfer=1.1),
                      giver_at=STATION, receiver_at=REST, scale=SCALE)
        with self.assertRaises(ValueError):
            hand_over(scene, giver, receiver, prop, GIVER, RECEIVER, dict(TIMES, rest=TIMES['share1']),
                      giver_at=STATION, receiver_at=REST, scale=SCALE)
        with self.assertRaises(ValueError):
            hand_over(scene, giver, receiver, prop, GIVER, RECEIVER, TIMES,
                      giver_at=(890.0, 600.0), receiver_at=REST, scale=SCALE)
        with self.assertRaises(ValueError):
            hand_over(scene, giver, receiver, prop, GIVER, RECEIVER, TIMES,
                      giver_at=STATION, receiver_at=REST, scale=0)
        with self.assertRaises(ValueError):
            hand_over(scene, giver, receiver, prop, GIVER, RECEIVER, TIMES,
                      giver_at=STATION, receiver_at=REST, scale=-2.0)
        spare = PropDefinition('table').instantiate(scene, 'spare', at=STATION)
        with self.assertRaises(ValueError):
            hand_over(scene, giver, receiver, spare, GIVER, RECEIVER, TIMES,
                      giver_at=STATION, receiver_at=REST, scale=SCALE)
        away, _, _, away_prop, _ = _stage(receiver_x=2500.0)
        with self.assertRaises(ValueError):
            hand_over(away, giver, receiver, away_prop, GIVER, RECEIVER, TIMES,
                      giver_at=STATION, receiver_at=REST, scale=SCALE)


if __name__ == '__main__':
    unittest.main()
