"""Source contract and geometric checks for the two original parcel shots."""

import math
import unittest

from examples.objects_hands import _center, _chain, _envelope, _value, _world
from examples.parcel_reveal import build
from trazempo.reach import SOLE_HEEL, SOLE_TOE


def nodes(graph):
    return {node['id']: node for node in graph['nodes']}


def value(graph, name, channel, frame, default=0):
    return _value(nodes(graph)[name], channel, frame / (24 * graph['duration']), default)


class ParcelRevealTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.shots = {index: build(index) for index in (4, 5)}

    def test_only_shots_four_and_five_are_sources(self):
        for index in (-1, 0, 1, 3, 6, True, 4.0):
            with self.subTest(index=index), self.assertRaisesRegex(ValueError, 'shot index must be 4 or 5'):
                build(index)
        for index, (graph, records) in self.shots.items():
            self.assertEqual(set(graph), {'version', 'canvas', 'duration', 'fps', 'nodes'})
            self.assertEqual((graph['version'], graph['canvas'], graph['duration'], graph['fps']),
                             (3, {'width': 1920, 'height': 1080}, {4: 12, 5: 10}[index], 24))
            self.assertIsInstance(records, list)
            self.assertEqual(build(index), (graph, records))
            self.assertTrue({'pip--face-mouth', 'oro--face-mouth'} <= nodes(graph).keys())

    def test_shared_stage_lid_and_reveal_at_frame_240(self):
        wide, close = (self.shots[index][0] for index in (4, 5))
        for name in ('workshop', 'work-table-table', 'floor', 'parcel-box', 'parcel-lid', 'rubber-duck'):
            self.assertIn(name, nodes(wide))
            self.assertIn(name, nodes(close))
        self.assertLess(value(wide, 'pip', 'x', 0), value(wide, 'oro', 'x', 0))
        self.assertEqual(value(wide, 'parcel-lid', 'rotation', 0), 0)
        self.assertLess(value(wide, 'parcel-lid', 'rotation', 239), -40)
        self.assertEqual(value(wide, 'rubber-duck', 'opacity', 239), 0)
        self.assertEqual(value(wide, 'rubber-duck', 'opacity', 240), 1)
        self.assertEqual(value(close, 'rubber-duck', 'opacity', 0), 1)
        self.assertGreater(value(close, 'camera--lens', 'scale', 0), value(wide, 'camera--lens', 'scale', 0))
        cut = {'parcel-box': ('x', 'y'), 'parcel-lid': ('x', 'y', 'rotation'),
               'rubber-duck': ('x', 'y', 'rotation')}
        for actor in ('pip', 'oro'):
            for part in ('near_arm', 'far_arm', 'near_leg', 'far_leg'):
                cut[f'{actor}--{part}'] = ('x', 'y')
            cut[actor] = ('x', 'y')
            cut[f'{actor}--head'] = ('rotation',)
        for name, channels in cut.items():
            for channel in channels:
                self.assertAlmostEqual(value(wide, name, channel, 287), value(close, name, channel, 0),
                                       delta=.09, msg=f'{name}.{channel} drifts across the cut')

    def test_every_grip_is_bindable_and_within_one_pixel(self):
        expected = {'pip-handoff', 'oro-handoff', 'oro-opens-lid'}
        for index, (graph, records) in self.shots.items():
            n = nodes(graph)
            if index == 4:
                self.assertTrue(expected <= {row['id'] for row in records})
            for row in records:
                with self.subTest(shot=index, contact=row['id']):
                    self.assertEqual(set(row), {'id', 'actor_id', 'hand', 'prop_id', 'grip', 't0', 't1',
                                                 'offset', 'reach_margin'})
                    self.assertEqual(row['offset'], [0, 0])
                    self.assertGreater(row['reach_margin'], 0)
                    grip_id = row['prop_id'] + '-handle' + ('' if row['grip'] == 'handle' else '-' + row['grip'])
                    self.assertEqual(n[grip_id]['parent'], row['prop_id'])
                    self.assertEqual(n[grip_id]['shape']['geometry']['kind'], 'rect')
                    arm = n[f"{row['actor_id']}--{row['hand']}_arm"]
                    arm_chain = tuple(_chain(n, arm['parent']))
                    grip_chain = tuple(_chain(n, grip_id))
                    palm = n[f"{row['actor_id']}--{row['hand']}_palm"]
                    for sample in range(math.ceil(row['t0']*96), math.floor(row['t1']*96) + 1):
                        u = sample / (96 * graph['duration'])
                        wrist = tuple(_value(arm, axis, u) for axis in 'xy')
                        painted_wrist, scale = _world(arm_chain, u, wrist)
                        gap = math.dist(painted_wrist, _world(grip_chain, u, _center(n[grip_id]))[0])
                        self.assertLessEqual(gap + abs(_value(palm, 'x', u))*scale, 1)

    def test_dialogue_cues_lead_the_authored_gestures(self):
        for index, actor, cue in ((4, 'oro', 96), (5, 'oro', 48), (5, 'pip', 144)):
            graph, _ = self.shots[index]
            head = actor + '--head'
            self.assertAlmostEqual(value(graph, head, 'rotation', cue-1), value(graph, head, 'rotation', cue),
                                   delta=.1)
            self.assertGreater(abs(value(graph, head, 'rotation', cue+12) - value(graph, head, 'rotation', cue)), 2)
            self.assertEqual(value(graph, actor+'--face-mouth', 'scale', cue), 0)

    def test_every_limb_stays_inside_ik_limits_and_soles_are_planted(self):
        for index, (graph, _) in self.shots.items():
            n = nodes(graph)
            for limb in (node for node in n.values() if 'arm' in node):
                with self.subTest(shot=index, limb=limb['id']):
                    inner, outer = _envelope(limb['arm'])
                    is_leg = limb.get('parent_space_target', False)
                    if is_leg:
                        root = tuple(node for node in _chain(n, n[limb['parent']]['parent'])
                                     if not node['id'].startswith('camera--'))
                    initial = []
                    for sample in range(graph['duration'] * 96):
                        u = sample / (96 * graph['duration'])
                        target = tuple(_value(limb, axis, u) for axis in 'xy')
                        radius = math.dist(target, limb['arm']['shoulder'])
                        self.assertTrue(inner < radius < outer, (sample/4, radius, inner, outer))
                        if is_leg:
                            for i, sole in enumerate((SOLE_HEEL, SOLE_TOE)):
                                world, _ = _world(root, u, (target[0]+sole[0], target[1]+sole[1]))
                                if sample == 0:
                                    initial.append((world[0], 980))
                                self.assertLessEqual(math.dist(world, initial[i]), 1)


if __name__ == '__main__':
    unittest.main()
