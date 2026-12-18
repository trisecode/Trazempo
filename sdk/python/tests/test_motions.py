"""Public score and scene-authoring contracts (native geometry is proved separately)."""

import unittest

from trazempo.graph import SceneGraph
from trazempo.motions import ACTIONS, MotionScore, compile_motion
from trazempo.rig import ProfileProportions, profile_character


class MotionTests(unittest.TestCase):
    def test_named_beats_retime_without_changing_cycle_counts(self):
        score = MotionScore()
        self.assertEqual(ACTIONS, ('walk', 'run', 'brake', 'squat', 'rise', 'punch', 'recover'))
        variant = score.retime('run', 1.75).repeat('walk', 2)
        self.assertEqual(tuple(b.action for b in variant.beats), ACTIONS)
        self.assertEqual(variant.beats[0].cycles, 2)
        self.assertEqual(variant.beats[1].cycles, 1)
        self.assertAlmostEqual(variant.span('run')[1] - variant.span('run')[0], 1.75)
        self.assertEqual(score.beats[0].cycles, 1)
        self.assertNotEqual(variant.duration, score.duration)
        spans = [variant.span(name) for name in ACTIONS]
        self.assertEqual([end for _, end in spans[:-1]], [start for start, _ in spans[1:]])
        self.assertEqual((spans[0][0], spans[-1][1]), (0, variant.duration))

    def test_contacts_flight_and_repeating_walk(self):
        p = ProfileProportions()
        score = MotionScore()
        base = compile_motion(score, p, origin_x=100, floor_y=625)
        variant = compile_motion(score.repeat('walk', 2).repeat('run', 2), p,
                                 origin_x=100, floor_y=625)
        for action in ('walk', 'run'):
            self.assertEqual(sum(c.action == action for c in variant.contacts),
                             2 * sum(c.action == action for c in base.contacts))
        self.assertEqual(len(base.flights), 2)
        self.assertEqual(len(variant.flights), 4)
        for motion in (base, variant):
            for start, end in motion.flights:
                self.assertLess(start, end)
                self.assertFalse(any(c.start < end and start < c.end for c in motion.contacts))
            self.assertTrue(all(c.start < c.end for c in motion.contacts))
            for action in ('squat', 'rise'):
                a, b = motion.score.span(action)
                planted = {c.role for c in motion.contacts if c.action == action and (c.start, c.end) == (a, b)}
                self.assertEqual(planted, {f'leg.{side}.{point}' for side in ('near', 'far') for point in ('heel', 'toe')})
            a, b = motion.score.span('punch')
            hit, = [c for c in motion.contacts if c.role == 'arm.near.hand']
            self.assertEqual(hit.point, motion.fist_target)
            self.assertLess(a, hit.start)
            self.assertEqual(hit.end, b)

    def test_apply_is_namespaced_and_keeps_face_tracks_and_definition(self):
        def face(template, roles, _):
            return {'face.eye': template.group('eye', parent=roles['face'])}

        score, p = MotionScore(), ProfileProportions()
        scene = SceneGraph(1400, 700, duration=score.duration + 1, fps=24)
        definition = profile_character(p, paint=face)
        actor = definition.instantiate(scene, 'actor')
        neighbor = definition.instantiate(scene, 'neighbor')
        scene.set_keyframes(actor.node_id('face.eye'), 'rotation', [(0, 13, 'hold')])
        before = {node['id']: node for node in scene.snapshot()['nodes']}
        compile_motion(score, p, origin_x=100, floor_y=625).apply(actor, start=1)
        after = {node['id']: node for node in scene.snapshot()['nodes']}
        self.assertEqual(after[actor.node_id('face.eye')], before[actor.node_id('face.eye')])
        self.assertEqual(after[neighbor.node_id('hip')], before[neighbor.node_id('hip')])
        motion = after[actor.node_id('hip')]['motion']['x']
        self.assertGreater(len(motion), 10)
        self.assertEqual(motion[0][0], 1 / scene.duration)
        self.assertEqual(motion[-1][0], 1)
        fresh = definition.instantiate(scene, 'fresh')
        copied = next(node for node in scene.snapshot()['nodes'] if node['id'] == fresh.node_id('hip'))
        self.assertNotIn('motion', copied)
        self.assertLess(len(scene.to_json().encode()), 1024 * 1024)

    def test_mismatched_shoulder_frame_preserves_scene(self):
        score = MotionScore()
        scene = SceneGraph(1400, 700, duration=score.duration, fps=24)
        actor = profile_character(ProfileProportions(torso_width=112)).instantiate(scene, 'wide')
        before = scene.to_json()
        with self.assertRaisesRegex(ValueError, 'proportions do not match'):
            compile_motion(score, ProfileProportions()).apply(actor)
        self.assertEqual(scene.to_json(), before)

    def test_bad_inputs_do_not_modify_scene(self):
        score, p = MotionScore(), ProfileProportions()
        for update, message in ((lambda: score.retime('run', float('nan')), 'duration'),
                                (lambda: score.repeat('punch', 2), 'walk and run'),
                                (lambda: score.repeat('run', True), 'positive integer'),
                                (lambda: score.span('jump'), 'unknown motion action')):
            with self.assertRaisesRegex(ValueError, message):
                update()
        motion = compile_motion(score, p)
        scene = SceneGraph(1400, 700, duration=score.duration, fps=24)
        actor = profile_character().instantiate(scene, 'actor')
        wrong = profile_character(ProfileProportions(leg_lengths=(96, 92))).instantiate(scene, 'wrong')
        before = scene.to_json()
        with self.assertRaisesRegex(ValueError, 'outside the scene'):
            motion.apply(actor, start=1)
        self.assertEqual(scene.to_json(), before)
        with self.assertRaisesRegex(ValueError, 'proportions do not match'):
            motion.apply(wrong)
        self.assertEqual(scene.to_json(), before)
        with self.assertRaisesRegex(ValueError, '256 keys'):
            compile_motion(score.repeat('walk', 60), p)
        self.assertEqual(scene.to_json(), before)


if __name__ == '__main__':
    unittest.main()
