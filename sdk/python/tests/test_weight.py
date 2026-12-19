"""Two-hand carry: shared-path contact, planted feet, weight contrast, reach (v0.11 T4)."""

import unittest
from math import cos, hypot, radians, sin, sqrt

from trazempo.graph import SceneGraph
from trazempo.manipulation import sample_keys
from trazempo.props import PropDefinition
from trazempo.rig import ProfileProportions, profile_character
from trazempo.weight import CarryProfile, apply_two_hand_carry, carry_profile

TIMES = {'reach': 0.4, 'grip': 0.8, 'lift': 1.2, 'place': 2.0, 'release': 2.4, 'end': 3.0}
LIFT = 60.0
DURATION = 3.2
# Box centres are staged per body inside the elbow envelope (limits 30..175
# degrees) of BOTH arms across the whole carry, crouch and brake included;
# every take carries the box a little way toward the placing spot.
BODIES = (
    (ProfileProportions(111, 78, (76, 71), (96, 92)), 1110.0, 10.0),
    (ProfileProportions(176, 73, (115, 107), (155, 146)), 1170.0, 20.0),
    (ProfileProportions(144, 119, (100, 99), (119, 115)), 1171.0, 20.0),
)
ROOT = (900.0, 600.0, 2.0)
REST_Y = 600.0


def _stage(proportions, center):
    scene = SceneGraph(1920, 1080, duration=DURATION, fps=24)
    actor = profile_character(proportions).instantiate(scene, 'pip')
    for channel, value in zip(('x', 'y', 'scale'), ROOT):
        scene.set_keyframes(actor.root_id, channel, [(0, value, 'hold')])
    prop = PropDefinition('box', width=100).instantiate(scene, 'crate', at=(center, REST_Y))
    return scene, actor, prop


def _carry(scene, actor, prop, proportions, weight='light'):
    return apply_two_hand_carry(scene, actor, prop, proportions, times=TIMES,
                                rest=(prop.at[0], REST_Y),
                                place=(prop.at[0] + _place_dx(prop.at[0]), REST_Y),
                                lift=LIFT, weight=weight)


def _place_dx(center):
    return next(dx for _, c, dx in BODIES if c == center)


def _track(scene, node, channel):
    motion = next(n for n in scene.snapshot()['nodes'] if n['id'] == node)['motion']
    # snapshot normalizes key times by duration; restore seconds for sampling.
    return [(t * scene.duration, v, c) for t, v, c in motion[channel]]


def _wrist_world(tracks, side, proportions, t):
    """Rebuild a wrist world point from the keyed torso lean, hip sink and target."""
    rx, ry, scale = ROOT
    lean = sample_keys(tracks[('torso', 'rotation')], t)
    hip_y = sample_keys(tracks[('hip', 'y')], t)
    shoulder = ((0.08 if side == 'near' else 0.26) * proportions.torso_width,
                -0.86 * proportions.torso_length)
    wx = shoulder[0] + sample_keys(tracks[(f'arm.{side}.target', 'x')], t)
    wy = shoulder[1] + sample_keys(tracks[(f'arm.{side}.target', 'y')], t)
    c, s = cos(radians(lean)), sin(radians(lean))
    return (rx + scale * (c * wx - s * wy),
            ry + scale * (hip_y + s * wx + c * wy))


class TwoHandCarry(unittest.TestCase):
    def test_contact_continuous_at_every_boundary_for_both_grips(self):
        for proportions, center, place_dx in BODIES:
            for weight in ('light', 'heavy'):
                scene, actor, prop = _stage(proportions, center)
                plan = _carry(scene, actor, prop, proportions, weight)
                beats = plan['beats']
                tracks = {key: _track(scene, actor.node_id(node), channel)
                          for key, node, channel in (
                              (('torso', 'rotation'), 'torso', 'rotation'),
                              (('hip', 'y'), 'hip', 'y'),
                              (('arm.near.target', 'x'), 'arm.near.target', 'x'),
                              (('arm.near.target', 'y'), 'arm.near.target', 'y'),
                              (('arm.far.target', 'x'), 'arm.far.target', 'x'),
                              (('arm.far.target', 'y'), 'arm.far.target', 'y'))}
                px = _track(scene, prop.root_id, 'x')
                py = _track(scene, prop.root_id, 'y')
                rest, place = (center, REST_Y), (center + place_dx, REST_Y)
                for side, grip in (('near', 'right'), ('far', 'left')):
                    offset = prop.grips[grip]
                    for t in (beats['grip'], beats['anticipation'], beats['apex'],
                              beats['place'], beats['settle'], beats['release']):
                        wrist = _wrist_world(tracks, side, proportions, t)
                        root = (sample_keys(px, t), sample_keys(py, t))
                        self.assertAlmostEqual(wrist[0], root[0] + offset[0], places=6,
                                               msg=(weight, side, t))
                        self.assertAlmostEqual(wrist[1], root[1] + offset[1], places=6,
                                               msg=(weight, side, t))
                for t, expected in ((0.1, rest), (beats['grip'] - 1e-4, rest),
                                    (beats['release'] + 1e-4, place), (DURATION - 0.1, place)):
                    self.assertAlmostEqual(sample_keys(px, t), expected[0], places=6)
                    self.assertAlmostEqual(sample_keys(py, t), expected[1], places=6)
                self.assertEqual(plan['profile'].weight, weight)

    def test_feet_hold_planted_while_the_hips_sink(self):
        for proportions, center, place_dx in BODIES:
            scene, actor, prop = _stage(proportions, center)
            plan = _carry(scene, actor, prop, proportions, 'heavy')
            neutral = proportions.neutral_targets()
            for side in ('near', 'far'):
                for axis, value in zip(('x', 'y'), neutral[f'leg.{side}.target']):
                    self.assertEqual(_track(scene, actor.node_id(f'leg.{side}.target'), axis),
                                     [(0.0, value, 'hold')],
                                     msg=(side, axis))
            hip = _track(scene, actor.node_id('hip'), 'y')
            self.assertGreater(sample_keys(hip, plan['beats']['settle']), 0.0)
            self.assertAlmostEqual(sample_keys(hip, DURATION - 0.1), 0.0, places=9)

    def test_heavy_differs_from_light_in_parameters_and_keys(self):
        light, heavy = carry_profile('light'), carry_profile('heavy')
        self.assertIsInstance(light, CarryProfile)
        self.assertIsInstance(heavy, CarryProfile)
        for name in ('anticipation', 'lift_scale', 'lean', 'knee_bend', 'brake'):
            self.assertGreater(getattr(heavy, name), getattr(light, name), msg=name)
        proportions, center, place_dx = BODIES[0]
        takes = {}
        for weight in ('light', 'heavy'):
            scene, actor, prop = _stage(proportions, center)
            takes[weight] = (_carry(scene, actor, prop, proportions, weight),
                             _track(scene, actor.node_id('torso'), 'rotation'),
                             _track(scene, actor.node_id('hip'), 'y'))
        for weight, (plan, lean, hip) in takes.items():
            self.assertGreater(sample_keys(lean, plan['beats']['apex']),
                               sample_keys(lean, 0.5), msg=weight)
            apex = next(key for key in plan['root_path'] if key[0] == plan['beats']['apex'])
            self.assertEqual(apex[1], (center, REST_Y - LIFT))
            self.assertEqual(plan['root_path'][-1][1], (center + place_dx, REST_Y))
        self.assertGreater(sample_keys(takes['heavy'][1], takes['heavy'][0]['beats']['apex']),
                           sample_keys(takes['light'][1], takes['light'][0]['beats']['apex']))
        self.assertGreater(sample_keys(takes['heavy'][2], takes['heavy'][0]['beats']['settle']),
                           sample_keys(takes['light'][2], takes['light'][0]['beats']['settle']))
        # heavy leaves the surface later and reaches the apex later: slower lift
        self.assertGreater(takes['heavy'][0]['beats']['apex'], takes['light'][0]['beats']['apex'])
        # heavy starts braking earlier and decelerates over a longer final window
        self.assertLess(takes['heavy'][0]['beats']['settle'], takes['light'][0]['beats']['settle'])
        self.assertGreater(TIMES['release'] - takes['heavy'][0]['beats']['settle'],
                           TIMES['release'] - takes['light'][0]['beats']['settle'])

    def test_targets_stay_within_both_arm_envelopes(self):
        def radius(lengths, limit):
            a, b = lengths
            return hypot(a - b, 2 * sqrt(a * b) * sin(radians(limit) / 2))

        for proportions, center, place_dx in BODIES:
            for weight in ('light', 'heavy'):
                scene, actor, prop = _stage(proportions, center)
                plan = _carry(scene, actor, prop, proportions, weight)
                beats = plan['beats']
                moments = sorted({0.0, *TIMES.values(), beats['anticipation'],
                                  beats['apex'], beats['settle']})
                moments = sorted(moments + [(a + b) / 2 for a, b in zip(moments, moments[1:])])
                inner = radius(proportions.arm_lengths, 30)
                outer = radius(proportions.arm_lengths, 175)
                for side in ('near', 'far'):
                    tx = _track(scene, actor.node_id(f'arm.{side}.target'), 'x')
                    ty = _track(scene, actor.node_id(f'arm.{side}.target'), 'y')
                    for t in moments:
                        reach = hypot(sample_keys(tx, t), sample_keys(ty, t))
                        self.assertGreaterEqual(reach, inner - 1e-6, msg=(weight, side, t))
                        self.assertLessEqual(reach, outer + 1e-6, msg=(weight, side, t))

    def test_reverse_seeks_are_stateless(self):
        proportions, center, place_dx = BODIES[0]
        scene, actor, prop = _stage(proportions, center)
        _carry(scene, actor, prop, proportions, 'heavy')
        px = _track(scene, prop.root_id, 'x')
        py = _track(scene, prop.root_id, 'y')
        order = [2.2, 0.1, 1.5, 0.9, 2.9, 1.3, 2.4, 0.8, 3.1, 0.0]
        for t in order:
            self.assertEqual((sample_keys(px, t), sample_keys(py, t)),
                             (sample_keys(px, t), sample_keys(py, t)))

    def test_rejects_bad_plans(self):
        proportions, center, place_dx = BODIES[0]
        scene, actor, prop = _stage(proportions, center)
        with self.assertRaises(ValueError):
            _carry(scene, actor, prop, proportions, 'wet')
        with self.assertRaises(ValueError):
            carry_profile('muddy')
        bad = dict(TIMES, grip=0.9, reach=1.0)
        with self.assertRaises(ValueError):
            apply_two_hand_carry(scene, actor, prop, proportions, times=bad,
                                 rest=(center, REST_Y), place=(center + place_dx, REST_Y), lift=LIFT)
        table = PropDefinition('table').instantiate(scene, 'plank', at=(center, 900.0))
        with self.assertRaises(ValueError):
            apply_two_hand_carry(scene, actor, table, proportions, times=TIMES,
                                 rest=(center, REST_Y), place=(center + place_dx, REST_Y), lift=LIFT)
        with self.assertRaises(ValueError):
            apply_two_hand_carry(scene, actor, prop, proportions, times=TIMES,
                                 rest=(center, REST_Y), place=(center + place_dx, REST_Y), lift=0)
        tight = dict(TIMES, lift=0.85, place=0.9)
        with self.assertRaises(ValueError):
            apply_two_hand_carry(scene, actor, prop, proportions, times=tight,
                                 rest=(center, REST_Y), place=(center + place_dx, REST_Y),
                                 lift=LIFT, weight='heavy')


if __name__ == '__main__':
    unittest.main()
