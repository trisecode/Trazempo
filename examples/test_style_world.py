import unittest

from . import parcel_arrival, parcel_reveal
from .style_reference import motion_key
from .style_world import paint_shot


class WorldPaint(unittest.TestCase):
    def test_mixed_cast_behind_unchanged_captions(self):
        graph, _ = parcel_arrival.build(2)
        graph['nodes'].append({'id': 'caption-plate', 'shape': {'fill': [1, 2, 3, 240]}})
        shot = paint_shot(graph, 'anime', actors={'vela': 'minimal', 'pip': 'cartoon'})
        nodes = {n['id']: n for n in shot['nodes']}
        self.assertEqual(motion_key(shot), motion_key(graph))
        self.assertEqual(nodes['caption-plate'], graph['nodes'][-1])
        self.assertEqual(nodes['front-door-door-leaf']['style'], {'preset': 'anime'})
        self.assertEqual(nodes['front-door-door-handle']['paint_role'], 'metal')
        self.assertEqual(nodes['vela']['style'], {'preset': 'minimal'})
        self.assertEqual(nodes['pip']['style'], {'preset': 'cartoon'})
        self.assertNotIn('style', nodes['front-pip'])

    def test_workshop_props_are_not_character_paint(self):
        graph, _ = parcel_reveal.build(4)
        shot = paint_shot(graph, 'cartoon')
        self.assertEqual(motion_key(shot), motion_key(graph))
        nodes = {n['id']: n for n in shot['nodes']}
        self.assertEqual(nodes['duck-eye']['paint_role'], 'detail')
        self.assertEqual(nodes['parcel-box-handle-right']['paint_role'], 'prop')
        self.assertEqual(nodes['copper-pipe-0']['paint_role'], 'metal')
        self.assertEqual(nodes['oro']['style'], {'preset': 'cartoon', 'texture': True})
