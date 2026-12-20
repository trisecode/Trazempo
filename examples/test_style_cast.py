import json
import unittest

from .parcel_arrival import build
from .style_cast import dress
from .style_reference import motion_key


class CastPaint(unittest.TestCase):
    def test_door_costume_changes_only_vela_paint(self):
        graph, _ = build(2)
        before = json.dumps(graph)
        for preset in ('cartoon', 'anime', 'minimal'):
            painted = dress(graph, {'vela': preset})
            self.assertEqual(motion_key(graph), motion_key(painted))
            by_id = {n['id']: n for n in painted['nodes']}
            self.assertEqual(by_id['vela']['style'], {'preset': preset})
            for node in graph['nodes']:
                if not node['id'].startswith('vela--') and node['id'] != 'vela':
                    self.assertEqual(node, by_id[node['id']])
            for part, role in [('face-iris', 'detail'), ('vela-profile', 'skin'),
                               ('vela-braided-crown', 'hair'), ('near_arm-shell', 'cloth'),
                               ('vela-pendant', 'metal'), ('near_boot-sole', 'ground')]:
                self.assertEqual(by_id['vela--' + part]['paint_role'], role)
        self.assertEqual(json.dumps(graph), before)
