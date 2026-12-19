"""Exercise profile expression keys at the public SDK boundary."""

from copy import deepcopy
from itertools import combinations
import unittest

from dialogue_reference import build
from trazempo.face import apply_face


class ExpressionTests(unittest.TestCase):
    def test_neutral_leaves_each_reference_identical(self):
        from trazempo.expressions import expression_edits

        for body in ('short', 'tall', 'broad'):
            with self.subTest(body=body):
                scene, actor = build(body, 2)
                before = scene.to_json()
                self.assertEqual(expression_edits(actor, [(0, 'neutral'), (2, 'neutral')]), [])
                self.assertEqual(scene.to_json(), before)

    def test_six_distinct_poses_on_face_only_and_eased_in_seconds(self):
        from trazempo.expressions import EXPRESSIONS, expression_edits

        names = ('neutral', 'joy', 'sadness', 'anger', 'surprise', 'effort')
        self.assertEqual(EXPRESSIONS, names)
        for body in ('short', 'tall', 'broad'):
            with self.subTest(body=body):
                scene, actor = build(body, 2)
                before = {node['id']: node for node in scene.snapshot()['nodes']}
                score = list(zip((0, .25, .5, 1, 1.5, 2), names))
                edits = {entry['id']: entry['deltas'] for entry in expression_edits(actor, score)}
                roles = {role: actor.node_id('face.' + role) for role in ('brow', 'eye', 'lid')}
                lips = {f'{actor.root_id}--face-lip'} | {f'{actor.root_id}_expr--{name}' for name in names[2:]}
                self.assertEqual(set(edits), set(roles.values()) | lips)
                for node, tracks in edits.items():
                    self.assertEqual('opacity' in tracks, node in lips)
                    for track in tracks.values():
                        self.assertEqual([key[0] for key in track], [0, .125, .25, .5, .75, 1])
                        self.assertEqual([key[2] for key in track], ['ease_in_out'] * 5 + ['hold'])
                        self.assertEqual(track[0][1], 0)
                poses = zip(*(tuple(key[1] for key in track)
                              for tracks in edits.values() for track in tracks.values()))
                self.assertTrue(all(a != b for a, b in combinations(poses, 2)))
                self.assertEqual(edits[roles['eye']], edits[roles['lid']])
                after = {node['id']: node for node in scene.snapshot()['nodes']}
                self.assertEqual({key: after[key] for key in before}, before)
                self.assertEqual(set(after) - set(before), (lips - set(before)) | {f'{actor.root_id}_expr'})
                self.assertEqual({entry['id']: entry['deltas'] for entry in expression_edits(actor, score)}, edits)
                self.assertEqual({node['id']: node for node in scene.snapshot()['nodes']}, after)

    def test_refined_lips_and_effort_eye_have_distinct_readable_geometry(self):
        from trazempo.expressions import expression_edits

        scene, actor = build('short', 2)
        names = ('sadness', 'anger', 'surprise', 'effort')
        score = list(zip((0, .5, 1, 2), names))
        edits = {entry['id']: entry['deltas'] for entry in expression_edits(actor, score)}
        graph = {node['id']: node for node in scene.snapshot()['nodes']}
        base = f'{actor.root_id}--face-lip'
        self.assertIn('opacity', edits[base], 'a transformed smile is not a replacement lip')
        self.assertEqual([key[1] for key in edits[base]['opacity']], [-1] * 4)
        shapes = {}
        for index, name in enumerate(names):
            node = f'{actor.root_id}_expr--{name}'
            self.assertEqual([key[1] for key in edits[node]['opacity']], [int(i == index) for i in range(4)])
            self.assertEqual(graph[node]['shape']['stroke']['color'], graph[base]['shape']['stroke']['color'])
            shapes[name] = graph[node]['shape']['geometry']
        start, end = shapes['sadness']['commands']
        self.assertGreaterEqual(start['to'][1] - end['to'][1], 2.5)
        self.assertGreaterEqual(start['to'][1] - end['control1'][1], 3)
        start, end = shapes['anger']['commands']
        ys = [start['to'][1], *(end[key][1] for key in ('control1', 'control2', 'to'))]
        self.assertLessEqual(max(ys) - min(ys), .7)
        self.assertEqual(shapes['surprise']['kind'], 'ellipse')
        self.assertGreaterEqual(min(shapes['surprise']['size']), 5)
        eye, brow = (edits[actor.node_id('face.' + role)] for role in ('eye', 'brow'))
        self.assertGreaterEqual(1 + eye['scale'][-1][1], .9)
        self.assertGreaterEqual(brow['y'][-1][1], 2.5)
        self.assertGreaterEqual(abs(brow['rotation'][-1][1]), 12)

    def test_composes_with_authored_speech_blink_gaze_brow_and_manual_edits(self):
        from trazempo.expressions import expression_edits

        scene, actor = build('short', 2)
        apply_face(actor, eye=[(0, 1), (.5, 0), (1, 1)], brow=[(0, -.5), (1, .5)],
                   gaze=[(0, (-.5, .5)), (1, (.5, -.5))], mouth=[(0, .3), (.5, .8), (1, .6)])
        eye, brow, mouth = (actor.node_id('face.' + role) for role in ('eye', 'brow', 'mouth'))
        manual = [{'id': mouth, 'deltas': {'scale': [[0, .05, 'hold']]}},
                  {'id': eye, 'deltas': {'opacity': [[0, -.1, 'hold']]}}]
        before, original_edits = scene.snapshot()['nodes'], deepcopy(manual)
        edits = expression_edits(actor, [(0, 'effort')], edits=manual)
        after = scene.to_json()
        self.assertEqual([node for node in scene.snapshot()['nodes'] if not node['id'].startswith('pip_expr')], before)
        self.assertEqual(edits[0], manual[0])
        self.assertEqual(edits[1]['deltas']['opacity'], manual[1]['deltas']['opacity'])
        self.assertEqual(sum(entry['id'] == eye for entry in edits), 1)
        self.assertEqual(expression_edits(actor, [(0, 'neutral')], edits=manual), manual)
        edits[0]['deltas']['scale'][0][1] = .2
        self.assertEqual(manual, original_edits)
        conflict = [{'id': brow, 'deltas': {'rotation': [[0, 2, 'hold']]}}]
        with self.assertRaisesRegex(ValueError, rf'^expression would overwrite {brow}\.rotation$'):
            expression_edits(actor, [(0, 'joy')], edits=conflict)
        self.assertEqual(conflict, [{'id': brow, 'deltas': {'rotation': [[0, 2, 'hold']]}}])
        self.assertEqual(scene.to_json(), after)

    def test_invalid_scores_leave_graph_and_edits_intact(self):
        from trazempo.expressions import expression_edits

        scene, actor = build('short', 2)
        before = scene.to_json()
        manual = [{'id': actor.root_id, 'deltas': {'x': [[0, 1, 'hold']]}}]
        for keys, message in (
            ([], 'expression requires 1 to 256 keys'),
            ([(i / 256, 'neutral') for i in range(257)], 'expression requires 1 to 256 keys'),
            ([(0,)], 'expression keys must be (seconds, name) pairs'),
            ([(0, 'joy'), (0, 'neutral')], 'expression key times must strictly increase within the scene'),
            ([(2.01, 'joy')], 'expression key times must strictly increase within the scene'),
            ([(float('nan'), 'joy')], 'expression key times must strictly increase within the scene'),
            ([(0, 'calm')], "unknown expression: 'calm'"),
        ):
            with self.subTest(message=message):
                original = deepcopy(manual)
                with self.assertRaises(ValueError) as error:
                    expression_edits(actor, keys, edits=manual)
                self.assertEqual(str(error.exception), message)
                self.assertEqual(scene.to_json(), before)
                self.assertEqual(manual, original)
        self.assertEqual(expression_edits(actor, [(2 * i / 255, 'neutral') for i in range(256)]), [])
