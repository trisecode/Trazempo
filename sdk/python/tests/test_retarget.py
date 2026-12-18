"""Public retarget authoring behavior; native contact geometry has its own proof."""

from dataclasses import replace
import unittest

from trazempo.graph import SceneGraph
from trazempo.motions import ACTIONS, MotionScore, compile_motion
from trazempo.retarget import retarget_motion
from trazempo.rig import ProfileProportions, profile_character


BODIES = (
    ProfileProportions(111, 78, (76, 71), (96, 92)),
    ProfileProportions(176, 73, (115, 107), (155, 146)),
    ProfileProportions(144, 119, (100, 99), (119, 115)),
)


def tracks(motion):
    return {(role, channel): dict(keys) for role, channel, keys in motion.tracks}


class RetargetTests(unittest.TestCase):
    def test_one_edited_score_keeps_contact_and_flight_timing(self):
        score = MotionScore().repeat('walk', 2).retime('run', 36/24)
        results = [retarget_motion(score, p) for p in BODIES]
        base = results[0].motion
        time_signature = [(c.action, c.role, c.start, c.end) for c in base.contacts]
        strides, depths, reaches = set(), set(), set()
        for p, result in zip(BODIES, results):
            with self.subTest(proportions=p):
                m = result.motion
                self.assertIs(m.score, score)
                self.assertEqual(result.reused_actions, ACTIONS)
                self.assertEqual(result.overrides, ())
                self.assertEqual(result.issues, ())
                self.assertEqual(m, compile_motion(score, p))
                self.assertEqual([(c.action, c.role, c.start, c.end) for c in m.contacts], time_signature)
                self.assertEqual(m.flights, base.flights)
                baked = tracks(m)
                a, b = score.span('walk')
                x = baked['hip', 'x']
                strides.add(x[b] - x[a])
                a, b = score.span('squat')
                y = baked['hip', 'y']
                self.assertGreater(y[b], y[a])
                depths.add(y[b] - y[a])
                hit, = (c for c in m.contacts if c.role == 'arm.near.hand')
                reaches.add(baked['arm.near.target', 'x'][hit.start])
        self.assertEqual((len(strides), len(depths), len(reaches)), (3, 3, 3))

    def test_nearby_fixed_target_updates_only_wrist_channels_and_contact(self):
        score, p = MotionScore(), BODIES[0]
        default = retarget_motion(score, p).motion
        x, y = default.fist_target
        target = (x - 3, y + 5)
        result = retarget_motion(score, p, fist_target=target)
        m = result.motion
        self.assertEqual(result.issues, ())
        self.assertEqual(result.reused_actions, ACTIONS)
        self.assertEqual(result.overrides, tuple((action, 'arm.near.target', axis)
                         for action in ('punch', 'recover') for axis in 'xy'))
        self.assertEqual(m.fist_target, target)
        self.assertEqual(m.contacts, tuple(replace(c, point=target) if c.role == 'arm.near.hand'
                                          else c for c in default.contacts))
        self.assertEqual(m.flights, default.flights)
        before, after = tracks(default), tracks(m)
        self.assertEqual(before.keys(), after.keys())
        hit, = (c for c in m.contacts if c.role == 'arm.near.hand')
        punch_start = score.span('punch')[0]
        for role, axis in before:
            a, b = before[role, axis], after[role, axis]
            self.assertEqual(a.keys(), b.keys())
            if role == 'arm.near.target':
                self.assertNotEqual(a[hit.start], b[hit.start])
                self.assertEqual(b[hit.start], b[hit.end])
                self.assertEqual({t: b[t] for t in b if t <= punch_start or t == score.duration},
                                 {t: a[t] for t in a if t <= punch_start or t == score.duration})
            else:
                self.assertEqual(a, b)
        self.assertEqual(retarget_motion(score, p, fist_target=default.fist_target).overrides, ())

    def test_impossible_targets_report_problem_without_applying_or_falling_back(self):
        score, p = MotionScore(), BODIES[0]
        scene = SceneGraph(1440, 720, duration=score.duration, fps=24)
        actor = profile_character(p).instantiate(scene, 'lead')
        before = scene.to_json()
        target = (1400, 40)
        impossible = retarget_motion(score, p, fist_target=target)
        self.assertEqual(impossible.motion.fist_target, target)
        self.assertTrue(any(i.role == 'arm.near.target' and i.distance > i.limits[1]
                            for i in impossible.issues))
        with self.assertRaisesRegex(ValueError, '^retarget requires a pose adjustment: arm.near.target at '):
            impossible.apply(actor)
        self.assertEqual(scene.to_json(), before)

        # A disproportionate hip socket can make the original foot guides unreachable too.
        wide = replace(p, torso_width=8000)
        wide_actor = profile_character(wide).instantiate(scene, 'wide')
        before = scene.to_json()
        bad_stance = retarget_motion(score, wide)
        self.assertTrue(any(i.role.startswith('leg.') for i in bad_stance.issues))
        with self.assertRaisesRegex(ValueError, '^retarget requires a pose adjustment: leg\\.'):
            bad_stance.apply(wide_actor)
        self.assertEqual(scene.to_json(), before)
        for malformed in ((float('nan'), 0), (0,), '00'):
            with self.subTest(target=malformed), self.assertRaisesRegex(
                    ValueError, '^fist_target must be a finite \\(x, y\\) point$'):
                retarget_motion(score, p, fist_target=malformed)
        self.assertEqual(scene.to_json(), before)

    def test_apply_keeps_painter_roles_and_other_instances(self):
        def paint(template, roles, _):
            return {'face.eye': template.group('eye', parent=roles['face'])}

        p = BODIES[2]
        score = MotionScore()
        scene = SceneGraph(1440, 720, duration=1 + score.duration, fps=24)
        definition = profile_character(p, paint=paint)
        actor = definition.instantiate(scene, 'lead')
        neighbor = definition.instantiate(scene, 'neighbor')
        eye = actor.node_id('face.eye')
        scene.set_keyframes(eye, 'rotation', [(0, 17, 'hold')])
        before = {node['id']: node for node in scene.snapshot()['nodes']}
        result = retarget_motion(score, p)
        result.apply(actor, start=1)
        after = {node['id']: node for node in scene.snapshot()['nodes']}
        self.assertEqual(after[eye], before[eye])
        self.assertEqual(after[neighbor.node_id('hip')], before[neighbor.node_id('hip')])
        self.assertEqual(after[actor.node_id('hip')]['motion']['x'][0][0], 1/scene.duration)
        fresh = definition.instantiate(scene, 'fresh')
        node = next(node for node in scene.snapshot()['nodes'] if node['id'] == fresh.node_id('hip'))
        self.assertNotIn('motion', node)
        before_error = scene.to_json()
        with self.assertRaisesRegex(ValueError, '^motion outside the scene$'):
            result.apply(actor, start=2)
        self.assertEqual(scene.to_json(), before_error)
        with self.assertRaisesRegex(ValueError, '^proportions do not match: shoulder frame$'):
            retarget_motion(score, BODIES[0]).apply(actor)
        self.assertEqual(scene.to_json(), before_error)


if __name__ == '__main__':
    unittest.main()
