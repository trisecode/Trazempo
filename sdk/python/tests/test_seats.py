"""Seat contact, planted feet and joint limits for sit-and-stand (v0.11 T6)."""

import math
import unittest

from trazempo.graph import SceneGraph
from trazempo.manipulation import sample_keys
from trazempo.props import PropDefinition
from trazempo.reach import SOLE_HEEL
from trazempo.rig import ProfileProportions, profile_character
from trazempo.seats import ELBOW_LIMITS, KNEE_LIMITS, sit_and_stand, stand_x_for

DURATION = 3.2
# The reference bench: seat surface 220 px above the 980 floor.
SEAT = (760.0, 760.0)
FLOOR = SEAT[1] + 220.0
TIMES = {'start': 0.6, 'seated': 1.4, 'rise': 2.2, 'end': 3.0}
BODIES = (
    (ProfileProportions(111, 78, (76, 71), (96, 92)), 2.0),
    (ProfileProportions(176, 73, (115, 107), (155, 146)), 1.6),
    (ProfileProportions(144, 119, (100, 99), (119, 115)), 1.8),
)


def _root_at(proportions, scale):
    a, b = proportions.leg_lengths
    return (stand_x_for(SEAT, proportions, scale), FLOOR - scale * (a + b))


def _stage(proportions, scale):
    scene = SceneGraph(1920, 1080, duration=DURATION, fps=24)
    actor = profile_character(proportions).instantiate(scene, 'pip')
    bench = PropDefinition('bench', width=280, height=220).instantiate(scene, 'bench', at=(SEAT[0], FLOOR))
    return scene, actor, bench


def _tracks(scene, node):
    motion = next(n for n in scene.snapshot()['nodes'] if n['id'] == node)['motion']
    # snapshot normalizes key times by duration; restore seconds for sampling.
    return {channel: [(t * scene.duration, v, c) for t, v, c in keys]
            for channel, keys in motion.items()}


def _knee_angle(lengths, dx, dy):
    """Independent two-link interior knee angle from hip joint to target."""
    a, b = lengths
    r = math.hypot(dx, dy)
    cos_k = (a * a + b * b - r * r) / (2 * a * b)
    return math.degrees(math.acos(max(-1.0, min(1.0, cos_k))))


def _knee_point(hip, ankle, thigh, shin):
    """Independent two-link knee vertex, forward of the hip-ankle line."""
    dx, dy = ankle[0] - hip[0], ankle[1] - hip[1]
    d = math.hypot(dx, dy)
    ux, uy = dx / d, dy / d
    along = (thigh * thigh - shin * shin + d * d) / (2 * d)
    h = math.sqrt(max(thigh * thigh - along * along, 0.0))
    return (hip[0] + along * ux + h * uy, hip[1] + along * uy - h * ux)


class Seats(unittest.TestCase):
    def test_seated_hip_rests_on_the_chosen_seat_offset(self):
        for proportions, scale in BODIES:
            with self.subTest(scale=scale):
                scene, actor, bench = _stage(proportions, scale)
                root_at = _root_at(proportions, scale)
                result = sit_and_stand(scene, actor, bench, proportions, TIMES, root_at, scale)
                thigh = proportions.leg_lengths[0]
                offset = 0.5 * scale * thigh
                self.assertAlmostEqual(result['seat_offset'], offset, places=9)
                root_x, root_y = _tracks(scene, actor.root_id)['x'], _tracks(scene, actor.root_id)['y']
                for t in (TIMES['seated'], TIMES['rise']):
                    self.assertAlmostEqual(sample_keys(root_y, t), SEAT[1] - offset, places=6)
                seated = (sample_keys(root_x, TIMES['seated']), sample_keys(root_y, TIMES['seated']))
                self.assertAlmostEqual(seated[0], result['seated_root'][0], places=6)
                self.assertAlmostEqual(seated[1], result['seated_root'][1], places=6)
                # Hips park on the seat centre chosen through stand_x_for.
                self.assertAlmostEqual(seated[0], SEAT[0], places=6)
                # The root holds its standing pose and scale before the descent.
                for t in (0.0, 0.3):
                    self.assertAlmostEqual(sample_keys(root_x, t), root_at[0], places=6)
                    self.assertAlmostEqual(sample_keys(root_y, t), root_at[1], places=6)
                scale_track = _tracks(scene, actor.root_id)['scale']
                self.assertEqual(scale_track, [(0.0, scale, 'hold')])

    def test_feet_stay_planted_with_heels_on_the_floor(self):
        for proportions, scale in BODIES:
            with self.subTest(scale=scale):
                scene, actor, bench = _stage(proportions, scale)
                root_at = _root_at(proportions, scale)
                sit_and_stand(scene, actor, bench, proportions, TIMES, root_at, scale)
                floor = root_at[1] + scale * sum(proportions.leg_lengths)
                root = _tracks(scene, actor.root_id)
                for side in ('near', 'far'):
                    target = _tracks(scene, actor.node_id(f'leg.{side}.target'))
                    first = (sample_keys(root['x'], 0.2) + scale * sample_keys(target['x'], 0.2),
                             sample_keys(root['y'], 0.2) + scale * sample_keys(target['y'], 0.2))
                    for t in (0.0, 0.6, 0.9, 1.0, 1.4, 1.8, 2.2, 2.6, 3.0, 3.15):
                        world = (sample_keys(root['x'], t) + scale * sample_keys(target['x'], t),
                                 sample_keys(root['y'], t) + scale * sample_keys(target['y'], t))
                        self.assertAlmostEqual(world[0], first[0], places=6)
                        self.assertAlmostEqual(world[1], first[1], places=6)
                    # The flat heel landmark rests exactly on the derived floor.
                    self.assertAlmostEqual(first[1] + scale * SOLE_HEEL[1], floor, places=6)

    def test_knee_angles_stay_within_joint_limits_from_targets(self):
        for proportions, scale in BODIES:
            with self.subTest(scale=scale):
                scene, actor, bench = _stage(proportions, scale)
                root_at = _root_at(proportions, scale)
                result = sit_and_stand(scene, actor, tuple(SEAT), proportions, TIMES, root_at, scale)
                a, b = proportions.leg_lengths
                root = _tracks(scene, actor.root_id)
                for phase, t in (('standing', 0.3), ('seated', 1.8)):
                    for side in ('near', 'far'):
                        target = _tracks(scene, actor.node_id(f'leg.{side}.target'))
                        # Targets are instance-local; the hip joint sits at (hip_x, 0).
                        tx, ty = sample_keys(target['x'], t), sample_keys(target['y'], t)
                        hip_x = (0.14 if side == 'near' else -0.16) * proportions.torso_width
                        angle = _knee_angle((a, b), tx - hip_x, ty)
                        self.assertGreaterEqual(angle, KNEE_LIMITS[0])
                        self.assertLessEqual(angle, KNEE_LIMITS[1])
                        self.assertAlmostEqual(angle, result['knees'][phase][side], places=6)
                # The descent cannot swing a knee past the limits either.
                for t in (0.9, 1.0, 1.2, 2.4, 2.6):
                    for side in ('near', 'far'):
                        target = _tracks(scene, actor.node_id(f'leg.{side}.target'))
                        tx, ty = sample_keys(target['x'], t), sample_keys(target['y'], t)
                        hip_x = (0.14 if side == 'near' else -0.16) * proportions.torso_width
                        angle = _knee_angle((a, b), tx - hip_x, ty)
                        self.assertGreaterEqual(angle, KNEE_LIMITS[0])
                        self.assertLessEqual(angle, KNEE_LIMITS[1])

    def test_motion_is_continuous_at_boundaries_and_reversible(self):
        scene, actor, bench = _stage(*BODIES[0])
        root_at = _root_at(*BODIES[0])
        sit_and_stand(scene, actor, bench, BODIES[0][0], TIMES, root_at, BODIES[0][1], arms='knees')
        nodes = [actor.root_id, actor.node_id('leg.near.target'), actor.node_id('leg.far.target'),
                 actor.node_id('arm.near.target'), actor.node_id('arm.far.target')]
        for node in nodes:
            tracks = _tracks(scene, node)
            for t in TIMES.values():
                for axis in ('x', 'y'):
                    keys = tracks[axis]
                    before, after = sample_keys(keys, t - 1e-4), sample_keys(keys, t + 1e-4)
                    self.assertLess(abs(before - after), 0.01, f'{node} {axis} at {t}')
        # Reverse seeks read the same state in any order.
        tracks = _tracks(scene, actor.root_id)
        order = [2.6, 0.2, 1.8, 0.9, 3.1, 1.0]
        self.assertEqual([(t, sample_keys(tracks['x'], t), sample_keys(tracks['y'], t)) for t in order],
                         [(t, sample_keys(tracks['x'], t), sample_keys(tracks['y'], t)) for t in order])
        # Symmetric phase lengths make the stand-up retrace the sit-down.
        for u in (0.1, 0.3, 0.6):
            for node in (actor.root_id, actor.node_id('leg.near.target')):
                tracks = _tracks(scene, node)
                for axis in ('x', 'y'):
                    down = sample_keys(tracks[axis], TIMES['seated'] - u)
                    up = sample_keys(tracks[axis], TIMES['rise'] + u)
                    self.assertAlmostEqual(down, up, places=6)

    def test_arms_rest_on_the_thighs_toward_the_knees(self):
        proportions, scale = BODIES[0]
        scene, actor, bench = _stage(proportions, scale)
        root_at = _root_at(proportions, scale)
        sit_and_stand(scene, actor, bench, proportions, TIMES, root_at, scale, arms='knees')
        thigh, shin = proportions.leg_lengths
        root = _tracks(scene, actor.root_id)
        for side in ('near', 'far'):
            target = _tracks(scene, actor.node_id(f'arm.{side}.target'))
            sh_x = (0.08 if side == 'near' else 0.26) * proportions.torso_width
            sh_y = -0.86 * proportions.torso_length
            seated = (sh_x + sample_keys(target['x'], 1.8), sh_y + sample_keys(target['y'], 1.8))
            leg = _tracks(scene, actor.node_id(f'leg.{side}.target'))
            hip_x = (0.14 if side == 'near' else -0.16) * proportions.torso_width
            hip = (hip_x, 0.0)
            # Leg targets are instance-local; the knee vertex follows directly.
            ankle = (sample_keys(leg['x'], 1.8), sample_keys(leg['y'], 1.8))
            knee = _knee_point(hip, ankle, thigh, shin)
            lap = (hip[0] + 0.5 * (knee[0] - hip[0]), hip[1] + 0.5 * (knee[1] - hip[1]))
            self.assertAlmostEqual(seated[0], lap[0], places=6)
            self.assertAlmostEqual(seated[1], lap[1], places=6)
            # The wrist rest and the standing neutral both solve inside elbow limits.
            arm_a, arm_b = proportions.arm_lengths
            for t, point in ((0.3, (sh_x + sample_keys(target['x'], 0.3), sh_y + sample_keys(target['y'], 0.3))),
                             (1.8, seated)):
                d = math.hypot(point[0] - sh_x, point[1] - sh_y)
                cos_e = (arm_a * arm_a + arm_b * arm_b - d * d) / (2 * arm_a * arm_b)
                angle = math.degrees(math.acos(max(-1.0, min(1.0, cos_e))))
                self.assertGreaterEqual(angle, ELBOW_LIMITS[0])
                self.assertLessEqual(angle, ELBOW_LIMITS[1])
        # arms=None leaves every arm target track untouched.
        quiet, actor_q, bench_q = _stage(proportions, scale)
        sit_and_stand(quiet, actor_q, bench_q, proportions, TIMES, root_at, scale, arms=None)
        plain, actor_p, _ = _stage(proportions, scale)
        for side in ('near', 'far'):
            self.assertEqual(_tracks(quiet, actor_q.node_id(f'arm.{side}.target')),
                             _tracks(plain, actor_p.node_id(f'arm.{side}.target')))

    def test_rejects_impossible_or_malformed_plans(self):
        proportions, scale = BODIES[0]
        scene, actor, bench = _stage(proportions, scale)
        root_at = _root_at(proportions, scale)
        bad_times = dict(TIMES, seated=0.2)
        with self.assertRaises(ValueError):
            sit_and_stand(scene, actor, bench, proportions, bad_times, root_at, scale)
        with self.assertRaises(ValueError):
            sit_and_stand(scene, actor, bench, proportions, dict(TIMES, hold=2.6), root_at, scale)
        with self.assertRaises(ValueError):
            sit_and_stand(scene, actor, bench, proportions, dict(TIMES, start=0.0), root_at, scale)
        with self.assertRaises(ValueError):
            sit_and_stand(scene, actor, bench, proportions, dict(TIMES, end=3.4), root_at, scale)
        with self.assertRaises(ValueError):
            sit_and_stand(scene, actor, bench, proportions, TIMES, root_at, scale, arms='feet')
        with self.assertRaises(ValueError):
            sit_and_stand(scene, actor, bench, proportions, TIMES, root_at, 0)
        with self.assertRaises(ValueError):
            sit_and_stand(scene, actor, bench, proportions, TIMES, root_at, -1.0)
        with self.assertRaises(ValueError):
            sit_and_stand(scene, actor, bench, proportions, TIMES, (root_at[0],), scale)
        with self.assertRaises(ValueError):
            sit_and_stand(scene, actor, (1.0, 2.0, 3.0), proportions, TIMES, root_at, scale)
        # A seat too high for these legs has no admissible knee angle.
        tiny = ProfileProportions(40, 40, (30, 30), (30, 30))
        scene_t, actor_t, bench_t = _stage(tiny, 1.0)
        root_t = (stand_x_for(SEAT, tiny, 1.0), FLOOR - 80.0)
        with self.assertRaises(ValueError):
            sit_and_stand(scene_t, actor_t, bench_t, tiny, TIMES, root_t, 1.0)
        # A box has no seat support and a point must be two numbers.
        box = PropDefinition('box').instantiate(scene, 'box', at=(100.0, FLOOR))
        with self.assertRaises(ValueError):
            sit_and_stand(scene, actor, box, proportions, TIMES, root_at, scale)
        with self.assertRaises(ValueError):
            sit_and_stand(scene, actor, (1.0, 2.0, 3.0), proportions, TIMES, root_at, scale)


if __name__ == '__main__':
    unittest.main()
