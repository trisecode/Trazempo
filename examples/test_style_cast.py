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

    def test_costume_materials_survive_both_intermediate_portraits(self):
        from .turn_study import build as turn
        graph = turn().snapshot()
        for preset in ('cartoon', 'anime', 'minimal'):
            cast = dict.fromkeys(('vela', 'pip', 'oro'), preset)
            painted = dress(graph, cast, texture=True)
            self.assertEqual(motion_key(graph), motion_key(painted))
            nodes = {n['id']: n for n in painted['nodes']}
            for who in cast:
                self.assertEqual(nodes[who]['style'], {'preset': preset, 'texture': True})
                for view in ('q', 'f'):
                    head = f'{who}--head-{view}-'
                    self.assertEqual(nodes[head + 'face']['paint_role'], 'skin')
                    self.assertEqual(nodes[head + 'mouth']['paint_role'], 'detail')
                    hair = {'pip': 'swept-quiff', 'vela': 'braided-crown', 'oro': 'brush-cut'}
                    self.assertEqual(nodes[head + hair[who]]['paint_role'], 'hair')
                for side in ('near', 'far'):
                    self.assertEqual(nodes[f'{who}--{side}_boot-sole']['paint_role'], 'ground')
                    self.assertEqual(nodes[f'{who}--{side}_hand-fist']['paint_role'], 'cloth')
            self.assertEqual(nodes['oro--near_boot-oro-steel-toe']['paint_role'], 'metal')
            self.assertEqual(nodes['pip--near_boot-pip-spring-shoe']['paint_role'], 'cloth')
