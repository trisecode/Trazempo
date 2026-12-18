"""Public v3 graph checks for the two standalone lower-body studies."""

import unittest
from math import acos, cos, degrees, radians, sin
from statistics import median

from trazempo.graph import SceneGraph


def study(name):
    from anatomy_lower import build

    graph = build(name)
    assert isinstance(graph, SceneGraph)
    doc = graph.snapshot()
    return doc, {node['id']: node for node in doc['nodes']}


def at(doc, node, axis, frame):
    keys = node['motion'][axis]
    t = frame / (doc['duration'] * doc['fps'])
    for (a, x, curve), (b, y, _) in zip(keys, keys[1:]):
        if a <= t <= b:
            assert curve == 'linear'
            return x + (y - x) * (t - a) / (b - a)
    return keys[0 if t < keys[0][0] else -1][1]


def sole(doc, nodes, side, frame):
    leg, boot = (nodes[f'actor--{side}_{part}'] for part in ('leg', 'boot'))
    x, y = (at(doc, leg, axis, frame) for axis in 'xy')
    pitch = radians(at(doc, boot, 'rotation', frame))
    return tuple((x + a*cos(pitch) - 24*sin(pitch), y + a*sin(pitch) + 24*cos(pitch))
                 for a in (-22, 47))


def knee_interior(doc, nodes, side, frame):
    """Measure the knee demanded by the public hip and ankle target tracks."""
    leg, hip = (nodes[n] for n in (f'actor--{side}_leg', 'actor--hip'))
    a, b = leg['arm']['lengths']
    dx, dy = (at(doc, leg, axis, frame) - at(doc, hip, axis, frame) - offset
              for axis, offset in zip('xy', leg['arm']['shoulder']))
    return degrees(acos((a*a + b*b - dx*dx - dy*dy)/(2*a*b)))


class LowerTests(unittest.TestCase):
    def test_standalone_profile_graphs_keep_contours_and_joint_limits(self):
        for name, frames in (('walk', 136), ('squat', 120)):
            with self.subTest(name=name):
                doc, nodes = study(name)
                self.assertEqual((doc['canvas'], doc['fps'], doc['duration'] * doc['fps']),
                                 ({'width': 960, 'height': 720}, 24, frames))
                self.assertFalse(any('hammer' in node for node in nodes))
                for side in ('near', 'far'):
                    for kind, limits, bend in (('arm', [30, 175], 'clockwise'),
                                               ('leg', [25, 178], 'counterclockwise')):
                        limb = f'actor--{side}_{kind}'
                        self.assertEqual(nodes[limb]['arm']['joint_limits'], limits)
                        self.assertEqual(nodes[limb]['arm']['bend'], bend)
                        self.assertIn('deform', nodes[f'{limb}-cloth'])
                        self.assertNotIn('max_stretch', nodes[limb])

    def test_walk_stance_roll_and_run_flight(self):
        doc, nodes = study('walk')
        self.assertEqual(nodes['actor']['parent'], 'camera')
        self.assertEqual(nodes['ground-mark-0']['parent'], 'camera')
        for side, frame in (('near', 0), ('far', 21)):
            heel, toe = sole(doc, nodes, side, frame)
            self.assertAlmostEqual(heel[1], 648, delta=0.25)
            self.assertLess(toe[1], heel[1] - 10)
            for t in (frame + 2, frame + 7, frame + 13):
                self.assertAlmostEqual(sole(doc, nodes, side, t)[0][0], heel[0], delta=0.25)
            flat_toe = sole(doc, nodes, side, frame + 13)[1]
            late_heel, late_toe = sole(doc, nodes, side, frame + 23)
            self.assertAlmostEqual(late_toe[0], flat_toe[0], delta=0.25)
            self.assertAlmostEqual(late_toe[1], 648, delta=0.25)
            self.assertLess(late_heel[1], late_toe[1] - 20)
        for frame in range(60):
            self.assertGreaterEqual(max(p[1] for side in ('near', 'far')
                                        for p in sole(doc, nodes, side, frame)), 647.75)
        for frame in (104, 117, 130):
            self.assertLess(max(p[1] for side in ('near', 'far')
                                for p in sole(doc, nodes, side, frame)), 646)

    def test_squat_keeps_both_soles_then_returns_to_stance(self):
        doc, nodes = study('squat')
        hip, torso = (nodes[f'actor--{name}'] for name in ('hip', 'torso'))
        x = lambda f: at(doc, hip, 'x', f)
        y = lambda f: at(doc, hip, 'y', f)
        self.assertLess(x(55), x(0) - 35)
        self.assertGreater(y(55), y(0) + 100)
        self.assertGreater(at(doc, torso, 'rotation', 55), 28)
        self.assertEqual((x(119), y(119)), (x(0), y(0)))
        for side in ('near', 'far'):
            feet = sole(doc, nodes, side, 0)
            self.assertEqual([p[1] for p in feet], [648, 648])
            for frame in range(120):
                self.assertEqual(sole(doc, nodes, side, frame), feet)

    def test_planted_knees_extend_in_walk_and_run_without_locking(self):
        doc, nodes = study('walk')
        for gait, start, end, extension, compression in (('walk', 0, 60, 136, 120),
                                                          ('run', 92, 136, 125, 115)):
            with self.subTest(gait=gait):
                angles = sorted(knee_interior(doc, nodes, side, tick/2)
                                for tick in range(2*start, 2*end) for side in ('near', 'far')
                                if max(y for _, y in sole(doc, nodes, side, tick/2)) >= 647)
                self.assertGreaterEqual(median(angles), extension)
                self.assertGreaterEqual(angles[(len(angles)-1)//10], compression)
                self.assertLess(max(angles), 174)

    def test_squat_centers_torso_over_midfoot_from_rest_through_return(self):
        doc, nodes = study('squat')
        hip, torso = (nodes[f'actor--{name}'] for name in ('hip', 'torso'))
        midfoot = sum(x for side in ('near', 'far') for x, _ in sole(doc, nodes, side, 0))/4
        for f, max_pitch in ((0, 1), (22, 10), (42, 24), (64, 31), (75, 26), (90, 12), (119, 1)):
            with self.subTest(frame=f):
                pitch = at(doc, torso, 'rotation', f)
                pelvis = at(doc, hip, 'x', f)
                self.assertAlmostEqual(pelvis + 76*sin(radians(pitch)), midfoot, delta=4)
                self.assertLessEqual(abs(pitch), max_pitch)
                if f in (0, 119):
                    self.assertAlmostEqual(pelvis, midfoot, delta=3)
                if f == 64:
                    self.assertGreaterEqual(at(doc, hip, 'y', f), 515)

    def test_unknown_study_is_rejected_without_altering_other_builds(self):
        from anatomy_lower import build

        before = build('walk').to_json()
        with self.assertRaisesRegex(ValueError, "^study must be 'walk' or 'squat'$"):
            build('run')
        self.assertEqual(build('walk').to_json(), before)


if __name__ == '__main__':
    unittest.main()
