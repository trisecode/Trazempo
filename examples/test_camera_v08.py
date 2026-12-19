import unittest

from cast_v07 import build
from camera_v08 import choreograph, compose


def nodes(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


class PipCameraTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.plate, result, _ = build('short')
        cls.motion = result.motion
        cls.plan = choreograph(cls.motion, fps=24, viewport=(1920, 1080))
        cls.directed, cls.effects = compose(cls.plate, cls.plan)
        cls.a, cls.b, cls.c = map(nodes, (cls.plate, cls.directed, cls.effects))

    def test_follow_push_cut_and_recovery_leave_playing_room(self):
        focus = self.b['camera--focus']['motion']
        scales = self.b['camera--lens']['motion']['scale']
        xs, ys = focus['x'], focus['y']
        self.assertEqual(len(xs), 206)
        for i, (x, y, zoom) in enumerate(zip(xs, ys, scales)):
            self.assertAlmostEqual(x[0], i / 206)
            self.assertEqual(x[0], y[0])
            self.assertEqual(x[0], zoom[0])
            self.assertEqual(x[2], y[2])
            self.assertEqual(x[2], zoom[2])
            self.assertGreaterEqual(-x[1] - 960/zoom[1], -1e-9)
            self.assertLessEqual(-x[1] + 960/zoom[1], 1920 + 1e-9)
            self.assertGreaterEqual(-y[1] - 540/zoom[1], -1e-9)
            self.assertLessEqual(-y[1] + 540/zoom[1], 1080 + 1e-9)
        for i in (0, 24, 202, 205):
            self.assertEqual((xs[i][1], ys[i][1], scales[i][1]), (-960, -540, 1))
        self.assertGreater(xs[72][1] - xs[108][1], 130)
        self.assertLess(xs[117][1], xs[108][1])  # coast past the brake onset
        self.assertGreater(xs[130][1], xs[117][1])
        self.assertGreater(scales[150][1] - scales[127][1], .25)
        self.assertGreater(ys[172][1] - ys[150][1], 60)  # lift on the rise
        self.assertEqual(self.plan.cut, 179)
        self.assertEqual([i for i, entry in enumerate(xs) if entry[2] == 'hold'], [178, 205])
        self.assertGreater(scales[179][1] - scales[178][1], .2)
        self.assertGreater(xs[178][1] - xs[179][1], 65)
        self.assertEqual([entry[1] for entry in xs[179:188]], [xs[179][1]] * 9)
        hit_x, _ = self.motion.fist_target
        self.assertLess(960 + scales[185][1] * (hit_x + xs[185][1]), 1320)

    def test_parallax_preserves_plate_and_ground(self):
        self.assertEqual(self.plate.to_json(), build('short')[0].to_json())
        self.assertEqual(self.b['pip']['parent'], 'camera--focus')
        self.assertEqual(self.b['solstice-court']['parent'], 'camera--focus')
        self.assertEqual(self.b['court-floor']['parent'], 'solstice-court')
        self.assertEqual(self.b['heliograph-sky']['parent'], 'solstice-court')
        self.assertEqual(self.b['sun-disc']['parent'], 'court-distance')
        self.assertEqual(self.b['court-distance']['parent'], 'solstice-court')
        focus = self.b['camera--focus']['motion']
        layer = self.b['court-distance']['motion']
        for axis, center in zip('xy', (960, 540)):
            for (t, value, curve), (lt, offset, lc) in zip(focus[axis], layer[axis]):
                self.assertEqual((t, curve), (lt, lc))
                self.assertAlmostEqual(offset, (.55 - 1) * (value + center))
        def without_placement(node):
            return {k: v for k, v in node.items() if k not in ('parent', 'order')}

        for node_id, original in self.a.items():
            self.assertEqual(without_placement(self.b[node_id]), without_placement(original), node_id)
            self.assertEqual(self.c[node_id], self.b[node_id], node_id)

    def test_effects_use_the_planted_heel_and_actual_contact(self):
        self.assertEqual((self.plan.speed.start, self.plan.speed.frames), (72, 36))
        self.assertEqual((self.plan.dust.start, self.plan.dust.frames), (108, 15))
        heel = next(c for c in self.motion.contacts if (c.action, c.role) == ('brake', 'leg.near.heel'))
        self.assertEqual(self.plan.dust.origin, heel.point)
        self.assertEqual((self.plan.shake.start, self.plan.shake.frames), (185, 5))
        self.assertAlmostEqual(self.plan.shake.start/24,
                               next(c.start for c in self.motion.contacts if c.role == 'arm.near.hand'))
        self.assertEqual(set(self.b['camera--lens']['motion']), {'scale'})
        for axis in 'xy':
            keys = self.c['camera--lens']['motion'][axis]
            self.assertEqual(keys[0], [0, 0, 'hold'])
            self.assertAlmostEqual(keys[1][0], 185/206)
            self.assertNotEqual(keys[1][1], 0)
            self.assertAlmostEqual(keys[-1][0], 190/206)
            self.assertEqual(keys[-1][1:], [0, 'hold'])
        for cue, name in ((self.plan.speed, 'speed'), (self.plan.dust, 'dust')):
            group = self.c['accent--' + name]
            self.assertEqual(group['parent'], 'camera--focus')
            opacity = group['motion']['opacity']
            self.assertAlmostEqual(opacity[1][0], cue.start/206)
            self.assertGreater(opacity[1][1], 0)
            self.assertAlmostEqual(opacity[-1][0], (cue.start + cue.frames)/206)
            self.assertEqual(opacity[-1][1:], [0, 'hold'])
        for axis, origin in zip('xy', heel.point):
            self.assertEqual(self.c['accent--dust-0']['motion'][axis][1][1], origin)


if __name__ == '__main__':
    unittest.main()
