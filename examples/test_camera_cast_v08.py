import unittest

from camera_v08 import choreograph, compose
from cast_v07 import BODIES, build


def nodes(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


class CastCameraTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.takes = {}
        for body in BODIES:
            fixed, result, actor = build(body)
            motion = result.motion
            plan = choreograph(motion, fps=fixed.fps, viewport=(fixed.width, fixed.height))
            before = fixed.to_json()
            directed, effects = compose(fixed, plan)
            cls.takes[body] = (fixed, motion, actor, plan, before, directed, effects)

    def test_shared_cut_and_effect_clock(self):
        for body, (_, motion, _, plan, _, directed, effects) in self.takes.items():
            with self.subTest(body=body):
                focus = nodes(directed)['camera--focus']['motion']
                self.assertEqual([i for i, key in enumerate(focus['x']) if key[2] == 'hold'], [178, 205])
                self.assertEqual((plan.cut, plan.speed.start, plan.speed.frames, plan.dust.start,
                                  plan.dust.frames, plan.shake.start, plan.shake.frames),
                                 (179, 72, 36, 108, 15, 185, 5))
                heel = next(c for c in motion.contacts if (c.action, c.role) == ('brake', 'leg.near.heel'))
                self.assertEqual(plan.dust.origin, heel.point)
                self.assertEqual(plan.shake.origin, motion.fist_target)
                self.assertNotIn('accent--dust', nodes(directed))
                self.assertIn('accent--dust', nodes(effects))

    def test_tall_and_broad_bodies_get_more_world_room_without_changing_the_beats(self):
        lenses = {}
        for body, (_, motion, _, _, _, directed, _) in self.takes.items():
            with self.subTest(body=body):
                graph = nodes(directed)
                focus = graph['camera--focus']['motion']
                zoom = graph['camera--lens']['motion']['scale']
                lenses[body] = [key[1] for key in zoom]
                for frame in (0, 24, 202, 205):
                    self.assertEqual((focus['x'][frame][1], focus['y'][frame][1], zoom[frame][1]), (-960, -540, 1))
                self.assertGreater(zoom[150][1], zoom[127][1] + .18)  # push during squat
                self.assertGreater(zoom[179][1], zoom[178][1] + .18)  # cut tighter
                floor = next(c.point[1] for c in motion.contacts if c.role == 'leg.near.heel')
                for frame in (150, 178, 179, 185):
                    floor_y = 540 + zoom[frame][1] * (floor + focus['y'][frame][1])
                    self.assertLessEqual(floor_y, 1032, (body, frame))
                x, _ = motion.fist_target
                fist_x = 960 + zoom[185][1] * (x + focus['x'][185][1])
                self.assertLess(fist_x, 1460)  # room for glove, shake, and the attack line
        for frame in (103, 150, 178, 179, 185):
            self.assertGreater(lenses['short'][frame], lenses['broad'][frame])
            self.assertGreater(lenses['broad'][frame], lenses['tall'][frame])

    def test_impact_shake_keeps_the_opaque_court_covering_the_view(self):
        for body, (_, _, _, plan, _, _, effects) in self.takes.items():
            graph = nodes(effects)
            focus = graph['camera--focus']['motion']
            lens = graph['camera--lens']['motion']
            for i in range(plan.shake.frames):
                frame = plan.shake.start + i
                with self.subTest(body=body, frame=frame):
                    scale = lens['scale'][frame][1]
                    for axis, span in zip('xy', (1920, 1080)):
                        start = span/2 + lens[axis][i+1][1] + scale * focus[axis][frame][1]
                        self.assertLessEqual(start, 0)
                        self.assertGreaterEqual(start + scale * span, span)

    def test_no_retime_or_motion_edits(self):
        for body, (fixed, _, actor, _, before, directed, effects) in self.takes.items():
            with self.subTest(body=body):
                self.assertEqual(fixed.to_json(), before)
                a, b, c = (nodes(scene) for scene in (fixed, directed, effects))
                root = actor.node_id('hip').split('--')[0]
                self.assertEqual(a[root]['parent'], None)
                self.assertEqual(b[root]['parent'], 'camera--focus')
                for scene in (directed, effects):
                    self.assertEqual((scene.fps, scene.duration), (fixed.fps, fixed.duration))
                for name, original in a.items():
                    self.assertEqual({k: v for k, v in original.items() if k not in ('parent', 'order')},
                                     {k: v for k, v in b[name].items() if k not in ('parent', 'order')}, name)
                    self.assertEqual(b[name], c[name], name)


if __name__ == '__main__':
    unittest.main()
