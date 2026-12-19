import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from trazempo.graph import SceneGraph, path
from trazempo.sole import fit_sole


def boot_scene(*, reverse=False):
    scene = SceneGraph(120, 100, duration=2, fps=24)
    boot = scene.group('boot')
    scene.set_keyframes(boot, 'rotation', [(0, 0, 'linear'), (.6, 0, 'linear'),
                                           (1, 18, 'linear'), (1.3, 18, 'linear'),
                                           (1.6, 0, 'linear')])
    scene.group('control', parent=boot)
    commands = [{'op': 'move_to', 'to': [-22, 24]},
                {'op': 'line_to', 'to': [-22, 16]},
                {'op': 'cubic_to', 'control1': [0, 16], 'control2': [50 if reverse else 40, 16],
                 'to': [47, 17]},
                {'op': 'line_to', 'to': [47, 24]}, {'op': 'close'}]
    scene.shape('sole', path(commands, fill=(41, 40, 56, 255)), parent=boot, order=3)
    return scene


def fit(scene):
    fit_sole(scene, boot='boot', layers=('sole',), heel=(-22, 24), ball_x=26, toe=(47, 24),
             heel_plants=((0, .6), (1.6, 2)), toe_plants=((0, 1), (1, 1.3), (1.6, 2)))


class SoleTests(unittest.TestCase):
    def test_paths_split_at_ball_while_heel_toe_and_controls_are_identical(self):
        scene = boot_scene()
        original = {n['id']: n for n in json.loads(scene.to_json())['nodes']}
        fit(scene)
        nodes = {n['id']: n for n in json.loads(scene.to_json())['nodes']}
        for name in ('boot', 'control'):
            self.assertEqual(nodes[name], original[name])
        sole = nodes['sole']
        self.assertEqual(sole['order'], original['sole']['order'])
        self.assertEqual(nodes[sole['parent']]['parent'], 'boot-sole-flex')
        flat = sole['shape']['geometry']['commands']
        flex = sole['deform']['bend']['commands']
        self.assertEqual([c['op'] for c in flat], [c['op'] for c in flex])
        for point in ([-22, 24], [47, 24]):
            self.assertIn(point, [c.get('to') for c in flat])
            self.assertIn(point, [c.get('to') for c in flex])
        ball = next(i for i, c in enumerate(flat) if c.get('to') == [26, 24])
        self.assertEqual(flex[ball]['to'][0], 26)
        self.assertGreater(flex[ball]['to'][1], 29)
        self.assertTrue(all(a == 'wrist' for a in sole['deform']['anchors']))
        with TemporaryDirectory() as root:
            project = scene.save(Path(root) / 'flex', validator=os.environ['TRAZEMPO_GRAPH'])
            self.assertEqual((project / 'graph.json').read_text(), scene.to_json())

    def test_driver_only_bends_for_toe_support_and_releases_during_early_swing(self):
        scene = boot_scene()
        fit(scene)
        nodes = {n['id']: n for n in scene.snapshot()['nodes']}
        driver = nodes[nodes['sole']['parent']]
        key = {round(t * 2, 8): (x, curve) for t, x, curve in driver['motion']['x']}
        self.assertEqual(key[0], key[.6])
        self.assertGreater(key[.6][0], key[1][0])
        self.assertEqual(key[1], key[1.3])
        self.assertEqual(key[1.42], key[0])
        self.assertEqual(key[1.6], key[0])
        self.assertEqual(key[2], key[0])
        self.assertEqual(nodes['boot-sole-flex']['motion']['x'],
                         [[t, -x, mode] for t, x, mode in driver['motion']['x']])

    def test_rejected_hinge_crossing_is_atomic(self):
        scene = boot_scene(reverse=True)
        before = scene.to_json()
        with self.assertRaisesRegex(ValueError, '^path crossing the ball must be monotone in x$'):
            fit(scene)
        self.assertEqual(scene.to_json(), before)
