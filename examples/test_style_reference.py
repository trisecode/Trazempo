import copy
import unittest

from .style_reference import motion_key


class StyleReference(unittest.TestCase):
    def test_only_paint_is_excluded(self):
        scene = {'fps': 24, 'nodes': [{'id': 'vela', 'motion': {'x': [[0, 1, 'hold']]},
                                      'shape': {'fill': [10, 20, 30, 255], 'geometry': {'radius': 4}}}]}
        changed = copy.deepcopy(scene)
        changed['nodes'][0]['style'] = {'preset': 'anime'}
        changed['nodes'][0]['shape']['fill'][0] = 90
        self.assertEqual(motion_key(changed), motion_key(scene))
        for path in [('motion', 'x'), ('shape', 'geometry')]:
            drift = copy.deepcopy(changed)
            drift['nodes'][0][path[0]][path[1]] = None
            self.assertNotEqual(motion_key(drift), motion_key(scene))
