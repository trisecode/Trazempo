import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from trazempo.folds import fit_ankle_folds
from trazempo.footwear import fit_footwear
from trazempo.graph import SceneGraph, path, stroke


LEATHER = (60, 55, 79, 255)


def cut(x, y, edge=True):
    return path([{'op': 'move_to', 'to': (x-7, y-4)},
                 {'op': 'cubic_to', 'control1': (x-2, y-5), 'control2': (x+5, y-5), 'to': (x+7, y-3)},
                 {'op': 'line_to', 'to': (x+5, y+3)}, {'op': 'close'}], fill=LEATHER,
                stroke=stroke((41, 40, 56, 255), 2) if edge else None)


def setup():
    scene = SceneGraph(96, 96, duration=2, fps=24)
    hip = scene.group('hip')
    leg = scene.leg('leg', parent=hip, hip_offset=(30, 20), lengths=(20, 24), bend='clockwise')
    scene.set_leg_targets(leg, [(0, (30, 58), 'linear')])
    boot = scene.group('boot', parent=leg, order=2)
    scene.set_socket(boot, 'wrist')
    scene.set_keyframes(boot, 'rotation', [(0, 8, 'linear')])
    scene.shape('sole', cut(0, 19), parent=boot, order=3)
    fit_footwear(scene, leg=leg, boot=boot, sleeve_id='shaft', sleeve=cut(16, 0),
                 lower_id='lower', lower=cut(0, 3), sleeve_trim={'tip': cut(16, 0, False)})
    return scene


def commands(x, y):
    return cut(x, y)['geometry']['commands']


def fit(scene, **overrides):
    values = dict(boot='boot', shaft='shaft', compressed=commands(13, 0), trim={'tip': commands(13, 0)},
                  gusset_id='gusset', gusset=cut(0, 3), loaded_gusset=commands(4, 0),
                  creases={'fold': (cut(1, 1, False), commands(4, 1))},
                  load=[(0, 0), (.4, 0), (1, 1), (1.8, 0)])
    fit_ankle_folds(scene, **{**values, **overrides})


def by_id(scene):
    return {n['id']: n for n in json.loads(scene.to_json())['nodes']}


class FoldTests(unittest.TestCase):
    def test_compression_moves_outline_and_trim_in_the_same_shin_frame(self):
        scene = setup()
        before = by_id(scene)
        fit(scene)
        nodes = by_id(scene)
        for identity in ('leg', 'boot', 'sole', 'lower'):
            self.assertEqual(before[identity], nodes[identity])
        for identity in ('shaft', 'shaft-outline', 'tip'):
            art = nodes[identity]
            self.assertEqual(art['shape'], before[identity]['shape'])
            self.assertNotEqual(art['shape']['geometry']['commands'], art['deform']['bend']['commands'])
            self.assertEqual(set(art['deform']['anchors']), {'wrist'})
            driver = nodes[art['parent']]
            frame = nodes[driver['parent']]
            self.assertEqual((frame['parent'], frame['socket']), ('leg', 'forearm'))
            self.assertEqual(frame['motion']['x'], [[t, -x, curve] for t, x, curve in driver['motion']['x']])
            self.assertEqual(driver['motion']['x'][0][1], driver['motion']['x'][-1][1])
        self.assertEqual(nodes['shaft']['parent'], nodes['tip']['parent'])
        self.assertEqual(nodes['shaft']['deform'], nodes['shaft-outline']['deform'])
        for identity in ('gusset', 'gusset-outline', 'fold'):
            art = nodes[identity]
            driver = nodes[art['parent']]
            frame = nodes[driver['parent']]
            self.assertEqual(frame['parent'], 'boot')
            self.assertEqual(frame['motion']['opacity'], [[0., 0, 'hold'], [.2, 1, 'hold'], [.9, 0, 'hold']])
            self.assertIn('deform', art)
        self.assertNotIn('stroke', nodes['gusset']['shape'])
        with TemporaryDirectory() as root:
            project = scene.save(Path(root) / 'folded', validator=os.environ['TRAZEMPO_GRAPH'])
            self.assertEqual((project / 'graph.json').read_text(), scene.to_json())

    def test_shallower_bridge_keeps_its_two_paint_passes_and_crease_in_sync(self):
        scene = setup()
        fit(scene, gusset_load=[(0, 0), (.4, 0), (1, .5), (1.8, 0)])
        nodes = by_id(scene)

        def drive(name):
            return nodes[nodes[name]['parent']]['motion']['x']

        self.assertGreater(drive('gusset')[2][1], drive('shaft')[2][1])
        self.assertEqual(drive('gusset'), drive('gusset-outline'))
        self.assertEqual(drive('gusset'), drive('fold'))

    def test_bad_motion_and_bad_topology_leave_original_art_untouched(self):
        for label, overrides, error in (
            ('overload', {'load': [(0, 0), (1, 1.01)]}, 'load keys must have increasing in-range times and amounts in [0, 1]'),
            ('topology', {'compressed': commands(13, 0)[:-1]}, 'compressed path topology differs'),
        ):
            with self.subTest(label=label):
                scene = setup()
                before = scene.to_json()
                with self.assertRaises(ValueError) as raised:
                    fit(scene, **overrides)
                self.assertEqual(str(raised.exception), error)
                self.assertEqual(scene.to_json(), before)
