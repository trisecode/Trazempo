import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from trazempo.graph import SceneGraph, path
from trazempo.shoe_materials import REINFORCED_LEATHER, RIDING_LEATHER, SPRING_KNIT
from trazempo.sole import fit_sole


def fixture():
    graph = SceneGraph(96, 96, duration=2, fps=24)
    boot = graph.group('boot')
    graph.set_keyframes(boot, 'rotation', [(0, 0, 'linear'), (.6, 0, 'linear'), (1, 18, 'linear'),
                                           (1.3, 18, 'linear'), (1.6, 0, 'linear')])
    for key, points, order in (('plate', [(25, 15), (30, 7), (46, 15)], 2),
                               ('glint', [(31, 11), (36, 9), (41, 12)], 2),
                               ('sole', [(-22, 24), (-22, 16), (47, 16), (47, 24)], 3)):
        cut = path([{'op': 'move_to' if i == 0 else 'line_to', 'to': xy}
                    for i, xy in enumerate(points)] + [{'op': 'close'}], fill=(64, 36, 37, 255))
        graph.shape(key, cut, parent=boot, order=order)
    return graph


def fit(scene, material, rigid_layers=('plate', 'glint')):
    fit_sole(scene, boot='boot', layers=('sole',), rigid_layers=rigid_layers, heel=(-22, 24),
             ball_x=26, toe=(47, 24), heel_plants=((0, .6), (1.6, 2)), toe_plants=((0, 1.3), (1.6, 2)),
             flexibility=material.flexibility, release=material.release)


def nodes(scene):
    return {n['id']: n for n in json.loads(scene.to_json())['nodes']}


class MaterialTests(unittest.TestCase):
    def test_materials_have_distinct_height_recovery_compression_and_toe_off(self):
        self.assertLess(SPRING_KNIT.cuff_height, REINFORCED_LEATHER.cuff_height)
        self.assertLess(REINFORCED_LEATHER.cuff_height, RIDING_LEATHER.cuff_height)
        self.assertLess(REINFORCED_LEATHER.compression, SPRING_KNIT.compression)
        self.assertLess(SPRING_KNIT.compression, RIDING_LEATHER.compression)
        self.assertLess(REINFORCED_LEATHER.release, RIDING_LEATHER.release)
        self.assertLess(RIDING_LEATHER.release, SPRING_KNIT.release)
        drops = []
        for material in (REINFORCED_LEATHER, RIDING_LEATHER, SPRING_KNIT):
            scene = fixture()
            fit(scene, material)
            ends = nodes(scene)['sole']['deform']['bend']['commands']
            drops.append(max(c.get('to', [0, 0])[1] for c in ends))
        self.assertLess(drops[0], drops[1])
        self.assertLess(drops[1], drops[2])

    def test_rigid_cap_shares_one_toe_pivot_and_keeps_exact_paths(self):
        scene = fixture()
        old = nodes(scene)
        fit(scene, REINFORCED_LEATHER)
        new = nodes(scene)
        self.assertEqual(old['boot'], new['boot'])
        cap = new['plate']['parent']
        self.assertEqual(new['glint']['parent'], cap)
        self.assertEqual(new[cap]['pivot'], [47, 24])
        self.assertEqual(new[cap]['parent'], new['sole']['parent'])
        angles = {round(t*2, 8): angle for t, angle, _ in new[cap]['motion']['rotation']}
        self.assertEqual(angles[.6], 0)
        self.assertLess(angles[1], -4.)
        self.assertEqual(angles[1.6], 0)
        for layer in ('plate', 'glint'):
            self.assertEqual(old[layer]['shape'], new[layer]['shape'])
            self.assertNotIn('deform', new[layer])
        with TemporaryDirectory() as scratch:
            project = scene.save(Path(scratch)/'fitted', validator=os.environ['TRAZEMPO_GRAPH'])
            self.assertEqual((project/'graph.json').read_text(), scene.to_json())

    def test_invalid_panel_assignment_is_atomic(self):
        scene = fixture()
        before = scene.to_json()
        with self.assertRaisesRegex(ValueError, 'sole layers and rigid layers must partition the direct boot paint'):
            fit(scene, REINFORCED_LEATHER, rigid_layers=('plate', 'glint', 'sole'))
        self.assertEqual(scene.to_json(), before)
