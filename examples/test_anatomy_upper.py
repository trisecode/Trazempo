"""Public graph authoring checks for the two isolated upper-body studies."""

from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from trazempo.graph import SceneGraph

ROOT = Path(__file__).resolve().parents[1]
VALIDATOR = ROOT / 'target/debug/examples/validate_graph'


def nodes(document):
    return {node['id']: node for node in document['nodes']}


class UpperStudyTests(unittest.TestCase):
    def test_each_take_saves_as_a_deterministic_native_project(self):
        from anatomy_upper import build

        with TemporaryDirectory(prefix='upper-authoring-test-') as scratch:
            for name, frames in (('punch', 84), ('hammer', 108)):
                with self.subTest(name=name):
                    scene = build(name)
                    self.assertIsInstance(scene, SceneGraph)
                    document = scene.snapshot()
                    self.assertEqual(document['version'], 3)
                    self.assertEqual(document['canvas'], {'width': 960, 'height': 720})
                    self.assertEqual((document['fps'], document['duration']), (24, frames/24))
                    project = Path(scratch) / name
                    self.assertEqual(scene.save(project, validator=VALIDATOR), project)
                    graph = project / 'graph.json'
                    self.assertEqual(list(project.iterdir()), [graph])
                    self.assertEqual(graph.read_text(), build(name).to_json())

    def test_both_profiles_have_limited_continuous_limbs_and_planted_sole_targets(self):
        from anatomy_upper import build

        for name in ('punch', 'hammer'):
            layers = nodes(build(name).snapshot())
            for side in ('near', 'far'):
                for part, limits in (('arm', [30, 175]), ('leg', [25, 178])):
                    with self.subTest(name=name, side=side, part=part):
                        stem = f'actor--{side}_{part}'
                        self.assertEqual(layers[stem]['arm']['joint_limits'], limits)
                        self.assertEqual(layers[f'{stem}-cloth']['parent'], stem)
                        self.assertIn('bend', layers[f'{stem}-cloth']['deform'])
                        tracks = layers[stem]['motion']
                        for axis in ('x', 'y'):
                            self.assertTrue(tracks[axis])
                            changing = len({key[1] for key in tracks[axis]}) > 1
                            self.assertEqual(changing, part == 'arm')
                for distal in ('hand', 'boot'):
                    self.assertEqual(layers[f'actor--{side}_{distal}']['socket'], 'wrist')

    def test_punch_is_empty_handed_and_hammer_has_a_block_and_two_grip_pairs(self):
        from anatomy_upper import build

        punch, hammer = (nodes(build(name).snapshot()) for name in ('punch', 'hammer'))
        for name in ('actor--hammer', 'block'):
            self.assertNotIn(name, punch)
            self.assertIn(name, hammer)
        self.assertEqual(hammer['block']['shape']['geometry']['kind'], 'rect')
        self.assertNotIn('motion', hammer['block'])
        for side in ('near', 'far'):
            self.assertIn(f'actor--{side}_knuckles', punch)
            self.assertEqual(hammer[f'actor--{side}_palm_grip']['parent'], f'actor--{side}_hand')
            self.assertEqual(hammer[f'actor--{side}_hammer_grip']['parent'], 'actor--hammer')

    def test_rejects_unknown_study(self):
        from anatomy_upper import build

        with self.assertRaisesRegex(ValueError, "^study must be 'punch' or 'hammer'$"):
            build('swipe')


if __name__ == '__main__':
    unittest.main()
