"""Public graph/contacts contract for the first three parcel shots."""
import json
import math
import unittest

from examples.objects_hands import _value
from examples.parcel_arrival import build


def value(node, axis, t, duration):
    return _value(node, axis, t / duration)


class ParcelArrival(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.shots = [build(i) for i in (1, 2, 3)]

    def test_exact_sources_and_native_contact_bindings(self):
        for i, ((graph, contacts), duration) in enumerate(zip(self.shots, (8, 10, 10)), 1):
            with self.subTest(shot=i):
                self.assertEqual(json.loads(json.dumps(graph))['version'], 3)
                self.assertEqual(graph['canvas'], {'width': 1920, 'height': 1080})
                self.assertEqual((graph['fps'], graph['duration']), (24, duration))
                nodes = {n['id']: n for n in graph['nodes']}
                self.assertIn('pip', nodes)
                self.assertEqual('vela' in nodes, i != 1)
                self.assertNotIn('oro', nodes)
                expected = [('pip', 'near', 'parcel-box', 'right'),
                            ('pip', 'far', 'parcel-box', 'left')]
                if i == 2:
                    expected.append(('vela', 'near', 'front-door-door', 'handle'))
                self.assertEqual([(c['actor_id'], c['hand'], c['prop_id'], c['grip'])
                                  for c in contacts], expected)
                for c in contacts:
                    self.assertEqual(set(c), {'id', 'actor_id', 'hand', 'prop_id', 'grip',
                                              't0', 't1', 'offset', 'reach_margin'})
                    self.assertTrue(0 <= c['t0'] < c['t1'] <= duration)
                    self.assertGreater(c['reach_margin'], 0)
                    self.assertEqual(c['offset'], [0, 0])
                    self.assertIn(c['prop_id'], nodes)
                for c in contacts[:2]:
                    self.assertEqual((c['t0'], c['t1']), (0, duration))

    def test_walk_entrance_and_interior_staging(self):
        (wide, _), (welcome, _), (interior, _) = self.shots
        a, b, c = [{n['id']: n for n in g['nodes']} for g in (wide, welcome, interior)]
        self.assertGreater(value(a['pip'], 'x', 8, 8) - value(a['pip'], 'x', 0, 8), 450)
        self.assertEqual(value(a['pip'], 'x', 8, 8), value(b['pip'], 'x', 0, 10))
        self.assertEqual(value(b['front-door-door'], 'rotation', 0, 10), 0)
        self.assertNotEqual(value(b['front-door-door'], 'rotation', 4, 10), 0)
        self.assertGreater(value(c['pip'], 'x', 2, 10), value(c['pip'], 'x', 0, 10))
        self.assertLess(value(c['pip'], 'x', 10, 10), value(c['vela'], 'x', 10, 10))
        for nodes in (a, b, c):
            self.assertEqual(nodes['floor']['shape']['geometry']['origin'][1], 980)

    def test_editable_base_mouths_have_a_single_speaker_on_each_beat(self):
        for index, who, start, delay in ((2, 'vela', 4, 2), (3, 'pip', 2, 0),
                                          (3, 'vela', 6, 2)):
            with self.subTest(shot=index, speaker=who):
                graph, _ = self.shots[index - 1]
                nodes = {n['id']: n for n in graph['nodes']}
                self.assertIn(f'{who}--face-lip', nodes)
                mouth = nodes[f'{who}--face-mouth']
                self.assertFalse(any('_viseme' in n for n in nodes))
                self.assertEqual(value(mouth, 'scale', start - 1 / 24, 10), 0)
                self.assertGreater(value(mouth, 'scale', start + delay / 24, 10), 0)
                other = 'pip' if who == 'vela' else 'vela'
                self.assertEqual(value(nodes[f'{other}--face-mouth'], 'scale', start, 10), 0)

    def test_every_exposure_has_a_legal_solve_and_ground_support(self):
        for graph, _ in self.shots:
            nodes = {n['id']: n for n in graph['nodes']}
            duration = graph['duration']
            for who in ('pip', 'vela'):
                if who not in nodes:
                    continue
                root = nodes[who]
                scale = value(root, 'scale', 0, duration)
                floor = nodes['floor']['shape']['geometry']['origin'][1]
                for frame in range(duration * graph['fps']):
                    t = frame / graph['fps']
                    hip_y = value(nodes[f'{who}--hip'], 'y', t, duration)
                    sole_y = []
                    for side in ('near', 'far'):
                        for kind in ('arm', 'leg'):
                            node = nodes[f'{who}--{side}_{kind}']
                            x, y = (value(node, axis, t, duration) for axis in 'xy')
                            sx, sy = node['arm']['shoulder']
                            reach = math.hypot(x - sx, y - sy - (hip_y if kind == 'leg' else 0))
                            a, b = node['arm']['lengths']
                            low, high = [math.hypot(a - b, 2 * math.sqrt(a*b)*math.sin(math.radians(angle)/2))
                                         for angle in node['arm']['joint_limits']]
                            self.assertTrue(low <= reach <= high, (duration, who, frame, side, kind, reach))
                        pitch = math.radians(value(nodes[f'{who}--{side}_boot'], 'rotation', t, duration))
                        for mark in ('heel', 'toe'):
                            landmark = nodes[f'{who}--{side}_{mark}']
                            lx, ly = (value(landmark, axis, t, duration) for axis in 'xy')
                            sole_y.append(value(root, 'y', t, duration) + scale *
                                          (y + lx*math.sin(pitch) + ly*math.cos(pitch)))
                    self.assertAlmostEqual(max(sole_y), floor, delta=1, msg=(duration, who, frame))

    def test_only_the_three_delegated_shots_are_available(self):
        for i in (0, 4, -1, True, 1.0):
            with self.subTest(index=i), self.assertRaisesRegex(ValueError, 'shot index must be 1, 2, or 3'):
                build(i)


if __name__ == '__main__':
    unittest.main()
