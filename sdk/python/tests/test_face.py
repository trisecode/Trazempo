"""Public behavior of profile feature painting, keying and motion reuse."""

from functools import partial
import unittest

from trazempo.graph import SceneGraph
from trazempo.rig import profile_character


def nodes(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


def fixture():
    from trazempo.face import paint_profile_features

    def paint(art, roles, _):
        return paint_profile_features(art, roles['face'])

    definition = profile_character(paint=paint)
    scene = SceneGraph(320, 180, duration=2, fps=24)
    return scene, definition, definition.instantiate(scene, 'lead'), definition.instantiate(scene, 'other')


class FaceTests(unittest.TestCase):
    def test_four_controls_key_only_their_tracks_on_one_instance(self):
        from trazempo.face import apply_face

        scene, definition, actor, other = fixture()
        scene.set_keyframes(actor.node_id('torso'), 'rotation', [(0, 0, 'linear'), (2, 24, 'hold')])
        scene.set_keyframes(other.node_id('face.gaze'), 'x', [(0, -2, 'hold')])
        initial = nodes(scene)
        for kwargs, updates in (
            ({'eye': [(0, 1), (.5, 0), (1, 1)]}, {
                'face.eye': {'opacity': [[0, 1, 'linear'], [.25, 0, 'linear'], [.5, 1, 'hold']]},
                'face.lid': {'opacity': [[0, 0, 'linear'], [.25, 1, 'linear'], [.5, 0, 'hold']]},
            }),
            ({'brow': [(0, -1), (2, 1)]}, {
                'face.brow': {'y': [[0, 3, 'linear'], [1, -3, 'hold']],
                              'rotation': [[0, 14, 'linear'], [1, -14, 'hold']]},
            }),
            ({'mouth': [(0, 0), (1, 1)]}, {
                'face.mouth': {'scale': [[0, 0, 'linear'], [.5, 1, 'hold']]},
            }),
            ({'gaze': [(.25, (-1, 1)), (1, (1, -1))]}, {
                'face.gaze': {'x': [[.125, -4, 'linear'], [.5, 4, 'hold']],
                              'y': [[.125, 1, 'linear'], [.5, -1, 'hold']]},
            }),
        ):
            with self.subTest(control=next(iter(kwargs))):
                before = nodes(scene)
                self.assertIsNone(apply_face(actor, **kwargs))
                after = nodes(scene)
                changed = {key for key in before if before[key] != after[key]}
                self.assertEqual(before.keys(), after.keys())
                self.assertEqual(changed, {actor.node_id(role) for role in updates})
                for role, motion in updates.items():
                    node = actor.node_id(role)
                    self.assertEqual(after[node], {**before[node], 'motion': motion})
        pristine = SceneGraph(320, 180, duration=2, fps=24)
        definition.instantiate(pristine, 'lead')
        self.assertEqual(nodes(pristine)[actor.node_id('face.eye')], initial[actor.node_id('face.eye')])
        self.assertEqual(nodes(pristine)[actor.node_id('face.lid')], initial[actor.node_id('face.lid')])
        self.assertEqual(nodes(pristine)[actor.node_id('face.mouth')], initial[actor.node_id('face.mouth')])
        self.assertEqual(nodes(pristine)[actor.node_id('face.gaze')], initial[actor.node_id('face.gaze')])
        self.assertEqual(nodes(pristine)[actor.node_id('face.brow')], initial[actor.node_id('face.brow')])

    def test_rejected_tracks_and_legacy_painter_leave_scene_unchanged(self):
        from character_rigs import paint as legacy_paint
        from trazempo.face import apply_face

        scene, _, actor, _ = fixture()
        legacy = profile_character(paint=legacy_paint).instantiate(scene, 'legacy')
        before = scene.to_json()
        for target, kwargs, message in (
            (actor, {'eye': []}, 'eye requires 1 to 256 keys'),
            (actor, {'eye': [(i/256, 1) for i in range(257)]}, 'eye requires 1 to 256 keys'),
            (actor, {'eye': [(0, True)]}, 'eye values must be in [0, 1]'),
            (actor, {'brow': [(0, -1.01)]}, 'brow values must be in [-1, 1]'),
            (actor, {'mouth': [(0, float('nan'))]}, 'mouth values must be in [0, 1]'),
            (actor, {'eye': [(0, 1)], 'gaze': [(1, (0, 1.01))]}, 'gaze values must be (x, y) in [-1, 1]'),
            (actor, {'gaze': [(1, (0,))]}, 'gaze values must be (x, y) in [-1, 1]'),
            (actor, {'mouth': [(0,)]}, 'mouth keys must be (seconds, value) pairs'),
            (actor, {'eye': [(0, 1), (0, 0)]}, 'eye key times must strictly increase within the scene'),
            (actor, {'brow': [(2.01, .5)]}, 'brow key times must strictly increase within the scene'),
            (legacy, {'brow': [(0, .5)]}, "unknown control: 'face.lid'"),
        ):
            with self.subTest(message=message, keys=next(iter(kwargs))):
                with self.assertRaises(ValueError) as error:
                    apply_face(target, **kwargs)
                self.assertEqual(str(error.exception), message)
                self.assertEqual(scene.to_json(), before)
        self.assertIsNone(apply_face(actor))
        self.assertEqual(scene.to_json(), before)
        apply_face(actor, eye=[(2*i/255, 1) for i in range(256)])
        opacity = nodes(scene)[actor.node_id('face.eye')]['motion']['opacity']
        self.assertEqual((len(opacity), opacity[0], opacity[-1]), (256, [0, 1, 'linear'], [1, 1, 'hold']))

    def test_style_is_owned_by_the_definition_not_the_expression(self):
        from character_face import paint_courier
        from trazempo.face import FaceStyle, apply_face

        scene = SceneGraph(400, 400, duration=2, fps=24)
        iris = [12, 94, 76, 255]
        style = FaceStyle(iris=iris)
        iris[0] = 255
        actor = profile_character(paint=partial(paint_courier, style=style)).instantiate(scene, 'lead')
        other = profile_character(paint=paint_courier).instantiate(scene, 'other')
        apply_face(actor, gaze=[(0, (-1, 0))])
        self.assertEqual(nodes(scene)[actor.node_id('face.gaze')]['shape']['fill'], [12, 94, 76, 255])
        self.assertEqual(nodes(scene)[other.node_id('face.gaze')]['shape']['fill'], list(FaceStyle().iris))
        with self.assertRaisesRegex(ValueError, '^iris must be four RGBA bytes$'):
            FaceStyle(iris=(0, 0, 0, 256))

    def test_demo_changes_only_face_tracks_and_preserves_t6_body(self):
        from character_face import build, paint_courier
        from character_retarget import build as build_retarget
        from character_rigs import paint as legacy_paint

        for body in ('short', 'tall', 'broad'):
            with self.subTest(body=body):
                neutral, result, actor, neighbor = build(body, animated=False)
                moving, animated_result, _, _ = build(body)
                t6, t6_result, t6_actor = build_retarget(body)
                self.assertEqual(result, animated_result)
                self.assertEqual(result, t6_result)
                base, active, legacy = nodes(neutral), nodes(moving), nodes(t6)
                self.assertEqual(base.keys(), active.keys())
                controls = ('eye', 'lid', 'brow', 'mouth', 'gaze')
                changed = {key for key in base if base[key] != active[key]}
                self.assertEqual(changed, {actor.node_id('face.' + name) for name in controls})
                self.assertTrue(neighbor.node_id('face.eye') in base)
                head = t6_actor.node_id('head')
                for node_id, node in legacy.items():
                    parent = node['parent']
                    while parent is not None and parent != head:
                        parent = legacy[parent]['parent']
                    if parent != head:
                        self.assertEqual(active[node_id], node)
                # T3's decorated head is still available, not hidden beneath the new one.
                for painter, name in ((legacy_paint, 'legacy'), (paint_courier, 'expressive')):
                    shot = SceneGraph(400, 400, duration=1, fps=24)
                    figure = profile_character(paint=painter).instantiate(shot, name)
                    eye = figure.node_id('face.eye')
                    shapes = [n for n in nodes(shot).values() if n['parent'] == eye and 'shape' in n]
                    self.assertEqual(len(shapes), 2)
                    self.assertEqual(nodes(shot)[eye]['parent'], figure.node_id('face'))
                face = actor.node_id('face')
                self.assertEqual({n['id'] for n in active.values() if n['parent'] == face},
                                 {actor.node_id('face.' + name) for name in controls if name != 'gaze'}
                                 | {f'{actor.root_id}--face-lip'})


if __name__ == '__main__':
    unittest.main()
