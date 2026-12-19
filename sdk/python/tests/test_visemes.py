"""Spanish profile articulation through the public graph authoring API."""

from copy import deepcopy
import unittest

from dialogue_reference import build
from trazempo.expressions import expression_edits
from trazempo.face import apply_face


_NAMES = ('rest', 'MBP', 'F', 'A', 'EI', 'O', 'U', 'L')
_CAST = (('short', 'pip'), ('tall', 'vela'), ('broad', 'oro'))


def _nodes(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


class VisemeTests(unittest.TestCase):
    def test_opt_in_rest_is_unchanged_for_the_whole_cast(self):
        from trazempo.visemes import VISEMES, apply_visemes

        self.assertEqual(VISEMES, _NAMES)
        for body, profile in _CAST:
            with self.subTest(profile=profile):
                scene, actor = build(body, 2)
                before = scene.to_json()
                self.assertIsNone(apply_visemes(actor, [(0, 'rest'), (2, 'rest')], profile=profile))
                self.assertEqual(scene.to_json(), before)

    def test_shapes_and_stable_one_at_a_time_hold_keys_on_each_profile(self):
        from trazempo.visemes import apply_visemes

        profiles = []
        for body, profile in _CAST:
            scene, actor = build(body, 2)
            keys = [(index / 4, name) for index, name in enumerate(_NAMES)] + [(2, 'rest')]
            apply_visemes(actor, keys, profile=profile)
            nodes = _nodes(scene)
            prefix = f'{actor.root_id}_viseme--'
            for name in _NAMES:
                self.assertEqual(nodes[prefix + name]['motion']['opacity'],
                                 [[seconds / 2, int(name == value), 'hold'] for seconds, value in keys])
            geometries = [nodes[f'{prefix}{name}-mouth']['shape']['geometry'] for name in _NAMES[1:]]
            self.assertEqual(len(set(map(repr, geometries))), 7)
            profiles.append(geometries)
            self.assertIn(f'{prefix}F-teeth', nodes)
            self.assertIn(f'{prefix}L-tongue', nodes)
            self.assertNotIn(f'{prefix}MBP-teeth', nodes)
            self.assertNotIn(f'{prefix}MBP-tongue', nodes)
            before = scene.to_json()
            apply_visemes(actor, keys, profile=profile)
            self.assertEqual(scene.to_json(), before)
            apply_visemes(actor, [(0, 'U')], profile=profile)
            self.assertEqual(set(_nodes(scene)), set(nodes))
            self.assertEqual(_nodes(scene)[prefix + 'U']['motion']['opacity'], [[0, 1, 'hold']])
        self.assertEqual(len(set(map(repr, profiles))), 3)

    def test_expression_sidecar_and_authored_face_channels_are_preserved(self):
        from trazempo.visemes import apply_visemes

        scene, actor = build('short', 2)
        apply_face(actor, mouth=[(0, .8)], eye=[(0, 1), (.75, 0), (1, 1)],
                   gaze=[(0, (0, 0)), (1, (-.6, .2))])
        edits = expression_edits(actor, [(0, 'surprise'), (2, 'sadness')])
        original_edits, before = deepcopy(edits), _nodes(scene)
        apply_visemes(actor, [(0, 'rest'), (.5, 'L'), (1, 'rest')], profile='pip')
        after = _nodes(scene)
        lip, variants, aperture = 'pip--face-lip', 'pip_expr', actor.node_id('face.mouth')
        reparented = {lip: 'pip_viseme--rest', variants: 'pip_viseme--rest', aperture: 'pip_viseme--legacy'}
        self.assertEqual({node: after[node] for node in before},
                         {node: dict(data, parent=reparented[node]) if node in reparented else data
                          for node, data in before.items()})
        self.assertEqual(after['pip_viseme--legacy']['motion']['opacity'], [[0, 0, 'hold']])
        self.assertEqual(edits, original_edits)
        apply_visemes(actor, [(0, 'rest')], profile='pip')
        self.assertEqual(_nodes(scene)['pip_viseme--legacy']['motion']['opacity'], [[0, 1, 'hold']])
        self.assertEqual(_nodes(scene)['pip_viseme--L']['motion']['opacity'], [[0, 0, 'hold']])
        self.assertEqual(edits, original_edits)

    def test_rejects_invalid_scores_without_mutating_the_graph(self):
        from trazempo.visemes import apply_visemes

        scene, actor = build('short', 2)
        before = scene.to_json()
        for keys, profile, message in (
            ([], 'pip', 'visemes require 1 to 256 keys'),
            ([(0, 'A')] * 257, 'pip', 'visemes require 1 to 256 keys'),
            ([(0,)], 'pip', 'viseme keys must be (seconds, name) pairs'),
            ([(0, 'A'), (0, 'O')], 'pip', 'viseme key times must strictly increase within the scene'),
            ([(2.01, 'A')], 'pip', 'viseme key times must strictly increase within the scene'),
            ([(float('nan'), 'A')], 'pip', 'viseme key times must strictly increase within the scene'),
            ([(0, 'a')], 'pip', "unknown viseme: 'a'"),
            ([(0, 'rest')], 'short', "unknown viseme profile: 'short'"),
        ):
            with self.subTest(message=message):
                with self.assertRaises(ValueError) as error:
                    apply_visemes(actor, keys, profile=profile)
                self.assertEqual(str(error.exception), message)
                self.assertEqual(scene.to_json(), before)
        apply_visemes(actor, [(2 * index / 255, 'MBP') for index in range(256)], profile='pip')
        self.assertEqual(len(_nodes(scene)['pip_viseme--MBP']['motion']['opacity']), 256)

    def test_namespace_collision_leaves_existing_art_unchanged(self):
        from trazempo.visemes import apply_visemes

        scene, actor = build('short', 2)
        scene.group('pip_viseme')
        before = scene.to_json()
        with self.assertRaises(ValueError) as error:
            apply_visemes(actor, [(0, 'O')], profile='pip')
        self.assertEqual(str(error.exception), "viseme artwork namespace already in use: 'pip_viseme'")
        self.assertEqual(scene.to_json(), before)
