import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.footwear import fit_footwear
from trazempo.graph import SceneGraph, Template, path, rect, stroke


LEATHER = (67, 52, 84, 255)
INK = stroke((41, 40, 56, 255), 2)
GOLD = (232, 188, 131, 255)


def panel(points, fill=LEATHER):
    return path([{'op': 'move_to' if i == 0 else 'line_to', 'to': p}
                 for i, p in enumerate(points)] + [{'op': 'close'}], fill=fill, stroke=INK)


def rig(graph):
    hip = graph.group('hip')
    leg = graph.leg('leg', parent=hip, hip_offset=(20, 20), lengths=(20, 24), bend='clockwise')
    graph.set_leg_targets(leg, [(0, (20, 61), 'hold')])
    boot = graph.group('boot', parent=leg, order=3)
    graph.set_socket(boot, 'wrist')
    graph.set_keyframes(boot, 'rotation', [(0, 15, 'hold')])
    graph.shape('sole', rect((-7, 7), (22, 2), fill=LEATHER), parent=boot, order=4)
    return graph


def artwork():
    return dict(leg='leg', boot='boot', sleeve_id='shaft', lower_id='vamp',
                sleeve=panel([(10, 5), (10, -5), (27, -3), (27, 3)]),
                lower=panel([(-7, -2), (1, -6), (15, 2), (15, 8), (-7, 8)]),
                sleeve_trim={'cuff': rect((11, -4), (2, 8), fill=GOLD)},
                lower_trim={'piping': rect((6, 3), (7, 1), fill=GOLD)})


def by_id(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


class FootwearTests(unittest.TestCase):
    def test_separate_native_frames_preserve_boot_and_sole(self):
        scene = rig(SceneGraph(96, 96, duration=1, fps=24))
        scene.shape('vamp', artwork()['sleeve'], parent='boot', order=0)
        before = by_id(scene)
        art = artwork()
        fit_footwear(scene, **art)
        nodes = by_id(scene)
        self.assertEqual({key: nodes[key] for key in before if key != 'vamp'},
                         {key: node for key, node in before.items() if key != 'vamp'})
        self.assertEqual(nodes['vamp'], {**before['vamp'], 'shape': art['lower']})
        outer, inner = nodes['shaft-outline'], nodes['shaft']
        for node in (outer, inner):
            self.assertEqual((node['parent'], node['socket']), ('leg', 'forearm'))
            self.assertEqual(node['shape']['geometry'], art['sleeve']['geometry'])
            self.assertFalse({'motion', 'deform', 'pivot'} & node.keys())
        self.assertLess(outer['order'], nodes['boot']['order'])
        self.assertGreater(inner['order'], nodes['boot']['order'])
        self.assertEqual(outer['shape']['stroke'], INK)
        self.assertNotIn('stroke', inner['shape'])
        self.assertEqual(inner['shape']['fill'], list(LEATHER))
        self.assertEqual(nodes['cuff']['parent'], 'shaft')
        self.assertEqual(nodes['piping']['parent'], 'boot')
        art['sleeve']['fill'][0] = 0
        self.assertEqual(by_id(scene), nodes)
        with TemporaryDirectory() as scratch:
            validator = os.environ['TRAZEMPO_GRAPH']
            project = scene.save(Path(scratch) / 'fitted', validator=validator)
            run = subprocess.run([validator, project], capture_output=True, check=False)
            self.assertEqual((run.returncode, run.stdout, run.stderr), (0, b'', b''))

    def test_template_fit_yields_scoped_native_frames_and_new_lower(self):
        template = rig(Template())
        fit_footwear(template, **artwork())
        scene = SceneGraph(96, 96, duration=1, fps=24)
        scene.instantiate(template, 'one')
        scene.instantiate(template, 'two')
        nodes = by_id(scene)
        for ns in ('one', 'two'):
            self.assertEqual(nodes[f'{ns}--shaft']['parent'], f'{ns}--leg')
            self.assertEqual(nodes[f'{ns}--vamp']['parent'], f'{ns}--boot')
            self.assertEqual(nodes[f'{ns}--cuff']['parent'], f'{ns}--shaft')

    def test_rejections_do_not_partially_replace_or_insert_art(self):
        cases = (
            ('wrong boot frame', lambda s, a: s.set_socket('boot', 'forearm'),
             "boot 'boot' must be a wrist socket of leg 'leg'"),
            ('overlap paint differs', lambda s, a: a['lower'].update(fill=list(GOLD)),
             'footwear panels must share an opaque fill'),
            ('collision late in assembly', lambda s, a: s.group('cuff'),
             "duplicate node id 'cuff'"),
            ('pivoted existing lower', lambda s, a: s.set_keyframes('vamp', 'rotation', [(0, 5, 'hold')]),
             "cannot replace footwear art 'vamp'"),
        )
        for label, setup, message in cases:
            with self.subTest(label=label):
                scene, art = rig(SceneGraph(96, 96, duration=1, fps=24)), artwork()
                scene.shape('vamp', art['sleeve'], parent='boot')
                setup(scene, art)
                before = scene.to_json()
                with self.assertRaises(ValueError) as error:
                    fit_footwear(scene, **art)
                self.assertEqual(str(error.exception), message)
                self.assertEqual(scene.to_json(), before)
