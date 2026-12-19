"""Arc exactness, continuity, reach and clearance for door opening (v0.11 T5)."""

import unittest
from math import cos, hypot, radians, sin, sqrt

from trazempo.doors import actor_bbox, leaf_margin, open_door
from trazempo.graph import SceneGraph
from trazempo.manipulation import sample_keys
from trazempo.props import PropDefinition
from trazempo.rig import ProfileProportions, profile_character

TIMES = {'reach': 0.4, 'contact': 0.8, 'open': 1.0, 'release': 2.2, 'end': 2.8}
OPEN_ANGLE = -20.0
BODIES = (ProfileProportions(111, 78, (76, 71), (96, 92)),
          ProfileProportions(176, 73, (115, 107), (155, 146)),
          ProfileProportions(144, 119, (100, 99), (119, 115)))
HINGE = (600.0, 800.0)


def _stage(proportions):
    scene = SceneGraph(1920, 1080, duration=3.2, fps=24)
    actor = profile_character(proportions).instantiate(scene, 'pip')
    scale = 2.0
    # Park the shoulder at the handle rest height, 120 px to its right, so the
    # whole away-swing arc stays inside every body's reach.
    x = HINGE[0] + 130.0 + 120.0 - scale * 0.08 * proportions.torso_width
    y = HINGE[1] - 420.0 + scale * 0.86 * proportions.torso_length
    for channel, value in (('x', x), ('y', y), ('scale', scale)):
        scene.set_keyframes(actor.root_id, channel, [(0, value, 'hold')])
    door = PropDefinition('door', width=150, height=780, handle_radius=130,
                          handle_height=420).instantiate(scene, 'entry', at=HINGE)
    return scene, actor, door


def _tracks(scene, node):
    motion = next(n for n in scene.snapshot()['nodes'] if n['id'] == node)['motion']
    # snapshot normalizes key times by duration; restore seconds for sampling.
    return {channel: [(t * scene.duration, v, c) for t, v, c in keys]
            for channel, keys in motion.items()}


def _root(scene, actor):
    motion = _tracks(scene, actor.root_id)
    return (sample_keys(motion['x'], 0.0), sample_keys(motion['y'], 0.0),
            sample_keys(motion['scale'], 0.0))


def _wrist_world(scene, actor, proportions, t):
    x, y, scale = _root(scene, actor)
    target = _tracks(scene, actor.node_id('arm.near.target'))
    return (x + scale * (0.08 * proportions.torso_width + sample_keys(target['x'], t)),
            y + scale * (-0.86 * proportions.torso_length + sample_keys(target['y'], t)))


def _arc(hinge, grip, degrees):
    c, s = cos(radians(degrees)), sin(radians(degrees))
    return (hinge[0] + grip[0] * c - grip[1] * s, hinge[1] + grip[0] * s + grip[1] * c)


def _fold_radius(lengths, interior):
    a, b = lengths
    return hypot(a - b, 2 * sqrt(a * b) * sin(radians(interior) / 2))


class Doors(unittest.TestCase):
    def test_handle_arc_is_exact_at_every_sampled_frame(self):
        for angle in (OPEN_ANGLE, 25.0):
            scene, actor, door = _stage(BODIES[0])
            plan = open_door(scene, actor, door, BODIES[0], TIMES, angle)
            grip = door.grips['handle']
            rot = _tracks(scene, door.root_id)['rotation']
            self.assertEqual([(t, v, c) for t, v, c in rot], plan['door'])
            for t, world, _ in plan['wrist']:
                if TIMES['open'] - 1e-9 <= t <= TIMES['release'] + 1e-9:
                    expected = _arc(HINGE, grip, sample_keys(rot, t))
                    self.assertAlmostEqual(world[0], expected[0], places=9)
                    self.assertAlmostEqual(world[1], expected[1], places=9)
            x, y, scale = _root(scene, actor)
            target = _tracks(scene, actor.node_id('arm.near.target'))
            for t, (wx, wy), _ in plan['wrist']:
                self.assertAlmostEqual(sample_keys(target['x'], t),
                                       (wx - x) / scale - 0.08 * BODIES[0].torso_width, places=6)
                self.assertAlmostEqual(sample_keys(target['y'], t),
                                       (wy - y) / scale + 0.86 * BODIES[0].torso_length, places=6)

    def test_contact_is_exact_and_boundaries_are_continuous(self):
        scene, actor, door = _stage(BODIES[1])
        open_door(scene, actor, door, BODIES[1], TIMES, OPEN_ANGLE)
        rot = _tracks(scene, door.root_id)['rotation']
        grip = door.grips['handle']
        wrist = _wrist_world(scene, actor, BODIES[1], TIMES['contact'])
        self.assertAlmostEqual(wrist[0], HINGE[0] + grip[0], places=6)
        self.assertAlmostEqual(wrist[1], HINGE[1] + grip[1], places=6)
        for t in TIMES.values():
            for eps in (1e-5, -1e-5):
                a = _wrist_world(scene, actor, BODIES[1], t + eps)
                b = _wrist_world(scene, actor, BODIES[1], t - eps)
                self.assertLess(hypot(a[0] - b[0], a[1] - b[1]), 1.0)
                self.assertLess(abs(sample_keys(rot, t + eps) - sample_keys(rot, t - eps)), 0.5)

    def test_release_leaves_door_at_final_angle(self):
        scene, actor, door = _stage(BODIES[0])
        open_door(scene, actor, door, BODIES[0], TIMES, OPEN_ANGLE)
        motion = _tracks(scene, door.root_id)
        self.assertEqual([(t, v, c) for t, v, c in motion['rotation']],
                         [(0.0, 0.0, 'hold'), (TIMES['open'], 0.0, 'linear'),
                          (TIMES['release'], OPEN_ANGLE, 'hold')])
        self.assertEqual([(t, v, c) for t, v, c in motion['x']], [(0.0, HINGE[0], 'hold')])
        self.assertEqual([(t, v, c) for t, v, c in motion['y']], [(0.0, HINGE[1], 'hold')])
        for t in (TIMES['release'] + 1e-3, 3.1):
            self.assertAlmostEqual(sample_keys(motion['rotation'], t), OPEN_ANGLE, places=9)
        hand = _tracks(scene, actor.node_id('arm.near.hand'))['rotation']
        self.assertEqual([(round(t, 6), v, c) for t, v, c in hand],
                         [(0.0, 0.0, 'hold'), (TIMES['contact'], -18.0, 'hold'),
                          (TIMES['release'], 8.0, 'hold')])
        x, y, scale = _root(scene, actor)
        neutral = BODIES[0].neutral_targets()['arm.near.target']
        end = _wrist_world(scene, actor, BODIES[0], TIMES['end'])
        self.assertAlmostEqual(end[0], x + scale * (0.08 * 78 + neutral[0]), places=6)
        self.assertAlmostEqual(end[1], y + scale * (-0.86 * 111 + neutral[1]), places=6)

    def test_targets_stay_within_reach_for_three_bodies(self):
        for proportions in BODIES:
            scene, actor, door = _stage(proportions)
            plan = open_door(scene, actor, door, proportions, TIMES, OPEN_ANGLE)
            x, y, scale = _root(scene, actor)
            sx, sy = x + scale * 0.08 * proportions.torso_width, y - scale * 0.86 * proportions.torso_length
            reach = sum(proportions.arm_lengths)
            distances = [hypot(wx - sx, wy - sy) / scale for _, (wx, wy), _ in plan['wrist']]
            self.assertLessEqual(max(distances), reach)
            self.assertGreaterEqual(min(distances), _fold_radius(proportions.arm_lengths, 30))
            rot = _tracks(scene, door.root_id)['rotation']
            self.assertEqual(sample_keys(rot, TIMES['contact']), 0.0)

    def test_reverse_seeks_are_stateless(self):
        scene, actor, door = _stage(BODIES[0])
        open_door(scene, actor, door, BODIES[0], TIMES, OPEN_ANGLE)
        target = _tracks(scene, actor.node_id('arm.near.target'))
        rot = _tracks(scene, door.root_id)['rotation']
        order = [2.0, 0.1, 2.2, 0.8, 1.6, 0.0, 2.9]
        def state():
            return [(sample_keys(target['x'], t), sample_keys(target['y'], t),
                     sample_keys(rot, t)) for t in order]
        self.assertEqual(state(), state())

    def test_actor_bbox_covers_the_standing_silhouette(self):
        scene, actor, door = _stage(BODIES[2])
        box = actor_bbox(scene, actor, BODIES[2])
        x, y, scale = _root(scene, actor)
        self.assertAlmostEqual(box[2] - box[0], 2 * 0.58 * 119 * scale, places=9)
        self.assertLess(box[0], x)
        self.assertLess(x, box[2])
        self.assertLess(box[1], y)
        self.assertLess(y, box[3])

    def test_leaf_margin_reports_clearance_and_overlap(self):
        scene, actor, door = _stage(BODIES[1])
        open_door(scene, actor, door, BODIES[1], TIMES, OPEN_ANGLE)
        box = actor_bbox(scene, actor, BODIES[1])
        margin = leaf_margin(door, OPEN_ANGLE, box)
        self.assertGreater(margin, 0.0)
        self.assertAlmostEqual(margin, box[0] - (HINGE[0] + 150.0 * cos(radians(-OPEN_ANGLE))),
                               places=6)
        self.assertLess(leaf_margin(door, OPEN_ANGLE, (700.0, 740.0, 738.0, 980.0)), 0.0)
        self.assertGreater(leaf_margin(door, OPEN_ANGLE, box, steps=4), 0.0)

    def test_rejects_bad_plans(self):
        scene, actor, door = _stage(BODIES[0])
        with self.assertRaises(ValueError):
            open_door(scene, actor, door, BODIES[0], dict(TIMES, contact=1.5), OPEN_ANGLE)
        with self.assertRaises(ValueError):
            open_door(scene, actor, door, BODIES[0],
                      {'contact': 0.8, 'open': 1.0, 'release': 2.2, 'end': 2.8}, OPEN_ANGLE)
        with self.assertRaises(ValueError):
            open_door(scene, actor, door, BODIES[0], dict(TIMES, end=4.0), OPEN_ANGLE)
        with self.assertRaises(ValueError):
            open_door(scene, actor, door, BODIES[0], TIMES, 0.0)
        with self.assertRaises(ValueError):
            open_door(scene, actor, door, BODIES[0], TIMES, 190.0)
        with self.assertRaises(ValueError):
            open_door(scene, actor, door, BODIES[0], TIMES, OPEN_ANGLE, side='middle')
        box = PropDefinition('box').instantiate(scene, 'crate', at=(1200.0, 800.0))
        with self.assertRaises(ValueError):
            open_door(scene, actor, box, BODIES[0], TIMES, OPEN_ANGLE)


if __name__ == '__main__':
    unittest.main()
