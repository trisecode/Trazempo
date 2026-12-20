import unittest

from examples.parcel_flight import build


class Flight(unittest.TestCase):
    def test_final_sprint_keeps_native_shoe_and_wrist_tracks(self):
        graph, contacts = build(6)
        self.assertEqual((graph['fps'], graph['duration'], contacts), (24, 10, []))
        nodes = {n['id']: n for n in graph['nodes']}
        for side in ('near', 'far'):
            self.assertIn('pip--' + side + '_boot-sole', nodes)
            self.assertEqual(nodes['pip--' + side + '_hand']['socket'], 'wrist')
        x = nodes['pip--hip']['motion']['x']
        self.assertGreater(x[-1][1] - x[0][1], 1000)
        for node in nodes.values():
            for keys in node.get('motion', {}).values():
                self.assertLessEqual(len(keys), 256, node['id'])
                self.assertTrue(all(a[0] < b[0] for a, b in zip(keys, keys[1:])), node['id'])
