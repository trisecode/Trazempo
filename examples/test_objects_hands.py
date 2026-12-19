"""Sample the v0.11 hands at the projected motion and prop contacts."""

import math
import unittest
from unittest.mock import patch

from . import objects_showcase as showcase
from .objects_hands import fit_hands


def _showcase():
    audio = showcase.AudioTimeline()
    for name in ('ambience', 'music', 'effects', 'voice'):
        audio.add_track(name, name)
        audio.set_track_mix(name, gain=showcase._GAINS[name])
    with patch.object(showcase, 'fit_hands', create=True):
        return showcase.build_showcase(showcase.Dialogue(), audio)


def _weight(weight):
    actors = {}
    original = showcase._actor

    def capture(*args):
        actors['pip'] = original(*args)
        return actors['pip']

    with patch.object(showcase, 'fit_hands', create=True), patch.object(showcase, '_actor', capture):
        return showcase.build_weight_scene(weight), actors


def _nodes(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


def _sample(node, channel, p, default=0.0):
    track = node.get('motion', {}).get(channel, ())
    if not track:
        return default
    start, a, curve = next((key for key in reversed(track) if key[0] <= p), track[0])
    if curve == 'hold' or not start < p < track[-1][0]:
        return a
    end, b, _ = next(key for key in track if p < key[0])
    u = (p - start) / (end - start)
    if curve == 'ease_out':
        u = 1 - (1 - u) ** 2
    elif curve == 'ease_in_out':
        u = u * u * (3 - 2 * u)
    elif curve != 'linear':
        raise AssertionError(f'unexpected curve {curve!r}')
    return a + (b - a) * u


def _pose(arm, p):
    """Circle intersection in shoulder space, using the authored elbow limit."""
    x, y = (_sample(arm, axis, p) for axis in 'xy')
    a, b = arm['arm']['lengths']
    lo, hi = (math.sqrt(a*a + b*b - 2*a*b*math.cos(math.radians(d)))
              for d in arm['arm']['joint_limits'])
    distance = math.hypot(x, y)
    u, v = (x / distance, y / distance) if distance else (1., 0.)
    r = max(lo, min(hi, distance))
    projection = (r*r + a*a - b*b) / (2*r)
    altitude = math.sqrt(a*a - projection*projection)
    if arm['arm']['bend'] == 'counterclockwise':
        altitude = -altitude
    elbow = (projection*u - altitude*v, projection*v + altitude*u)
    return elbow, (r*u, r*v)


def _map(node, p, xy):
    tilt = math.radians(_sample(node, 'rotation', p))
    scale = _sample(node, 'scale', p, 1.0)
    x, y = xy
    c, s = math.cos(tilt) * scale, math.sin(tilt) * scale
    return (_sample(node, 'x', p) + c*x - s*y, _sample(node, 'y', p) + s*x + c*y)


def _world(nodes, node_id, p, point):
    while node_id is not None:
        node = nodes[node_id]
        point = _map(node, p, point)
        node_id = node['parent']
    return point


class HandFit(unittest.TestCase):
    def test_wrist_aligns_without_flips_and_oro_keeps_elbow_below_shoulder(self):
        scene, _, _, actors = _showcase()
        fit_hands(scene, actors)
        nodes = _nodes(scene)
        for who, actor in actors.items():
            for side in ('near', 'far'):
                arm = nodes[actor.node_id(f'arm.{side}.target')]
                hand = nodes[actor.node_id(f'arm.{side}.hand')]
                worst = step = 0.0
                previous = None
                for i in range(2 * showcase.FRAMES + 1):
                    p = i / (2 * showcase.FRAMES)
                    (ex, ey), (wx, wy) = _pose(arm, p)
                    tangent = math.degrees(math.atan2(wy - ey, wx - ex))
                    tilt = _sample(hand, 'rotation', p)
                    worst = max(worst, abs(math.remainder(tilt - tangent, 360)))
                    if previous is not None:
                        step = max(step, abs(tilt - previous))
                    previous = tilt
                with self.subTest(who=who, side=side):
                    self.assertLessEqual(worst, 20, 'wrist pitch from the solved forearm')
                    self.assertLessEqual(step, 20, 'unexpected half-frame angular jump')
        oro = nodes[actors['oro'].node_id('arm.near.target')]
        for frame in (360, 480):
            with self.subTest(oro_elbow_frame=frame):
                elbow, _ = _pose(oro, frame / showcase.FRAMES)
                self.assertGreater(elbow[1], 10, 'backward reach should bend low, not above shoulder')

    def test_showcase_grasp_covers_handle_and_keeps_original_motion_paths(self):
        scene, _, _, actors = _showcase()
        before = _nodes(scene)
        tracks = showcase._seconds_tracks(scene)
        windows = showcase._contact_windows(tracks, actors)
        fit_hands(scene, actors)
        after = _nodes(scene)
        rerouted = {actors['pip'].node_id('arm.near.target'), 'parcel-box'}
        start, end = (showcase._H_TIMES[key] / scene.duration for key in ('grip', 'share0'))
        for name, node in before.items():
            if name in rerouted:
                for axis in 'xy':
                    # Only the giver's lift into the exchange is rerouted.
                    def outside(item):
                        return [(p, value, curve) for p, value, curve in item['motion'][axis]
                                if p < start or p >= end]

                    self.assertEqual(outside(after[name]), outside(node))
            elif '_hand' not in name and '_palm' not in name:
                self.assertEqual(after[name].get('motion'), node.get('motion'), name)
        self.assertLess(len(scene.to_json().encode()), 1024 * 1024)
        for name, who, side, prop, grip, start, end, _, _ in windows:
            handle = prop.node_id('handle' if grip == 'handle' else f'handle-{grip}')
            with self.subTest(window=name):
                self._assert_grasp(scene, after, actors[who], side, handle, start, end)

    def test_pip_lifts_around_the_fold_limit_without_slipping_off_parcel(self):
        scene, _, _, actors = _showcase()
        fit_hands(scene, actors)
        nodes = _nodes(scene)
        start, end = (showcase._H_TIMES[key] for key in ('grip', 'share0'))
        arm = nodes[actors['pip'].node_id('arm.near.target')]
        worst = 0.0
        for i in range(121):
            p = (start + (end - start) * i / 120) / scene.duration
            _, wrist = _pose(arm, p)
            self.assertGreaterEqual(math.hypot(*wrist), 60., 'keep the parcel clear of the shoulder')
            box = nodes['parcel-box']
            if _sample(box, 'x', p) + showcase.BOX_WIDTH / 2 > showcase.TABLE_AT[0] - 180:
                self.assertLessEqual(_sample(box, 'y', p), 600.001, 'clear the table edge')
            worst = max(worst, math.dist(wrist, tuple(_sample(arm, axis, p) for axis in 'xy')))
        self.assertLessEqual(worst, 1e-6, 'Pip wrist would clamp inside the elbow envelope')
        self._assert_grasp(scene, nodes, actors['pip'], 'near', 'parcel-box-handle-left', start, end)

    def test_weight_comparison_keeps_both_grasps_on_the_real_handles(self):
        for weight in ('light', 'heavy'):
            scene, actors = _weight(weight)
            before = _nodes(scene)
            fit_hands(scene, actors)
            nodes = _nodes(scene)
            for side, grip in (('near', 'right'), ('far', 'left')):
                with self.subTest(weight=weight, side=side):
                    arm = actors['pip'].node_id(f'arm.{side}.target')
                    self.assertEqual(nodes[arm], before[arm])
                    self._assert_grasp(scene, nodes, actors['pip'], side, f'parcel-box-handle-{grip}',
                                       showcase.WEIGHT_PHASES['grip'], showcase.WEIGHT_PHASES['release'])
            self.assertEqual(nodes['parcel-box'], before['parcel-box'])

    def _assert_grasp(self, scene, nodes, actor, side, handle, start, end):
        arm = nodes[actor.node_id(f'arm.{side}.target')]
        hand_id = actor.node_id(f'arm.{side}.hand')
        hand = nodes[hand_id]
        palm = nodes[actor.node_id(f'arm.{side}.palm')]
        fist = nodes[f'{hand_id}-fist']
        geom = nodes[handle]['shape']['geometry']
        center = tuple(a + b/2 for a, b in zip(geom['origin'], geom['size']))
        worst_wrist = worst_palm = worst_art = 0.0
        for seconds in [start, end, *(f / scene.fps for f in range(math.ceil(start * scene.fps),
                                                                math.floor(end * scene.fps) + 1))]:
            p = seconds / scene.duration
            _, wrist = _pose(arm, p)
            target = _world(nodes, handle, p, center)
            wrist_world = _world(nodes, arm['parent'], p, wrist)
            worst_wrist = max(worst_wrist, math.dist(wrist_world, target))
            for landmark, source in ((palm, (0, 0)), (fist, (27, 0))):
                x, y = _map(hand, p, _map(landmark, p, source))
                gap = math.dist(_world(nodes, arm['parent'], p, (wrist[0] + x, wrist[1] + y)), target)
                if landmark is palm:
                    worst_palm = max(worst_palm, gap)
                else:
                    worst_art = max(worst_art, gap)
        self.assertLessEqual(worst_wrist, 1.0, 'solved wrist-to-handle gap')
        self.assertLessEqual(worst_palm, 1.0, 'palm landmark-to-handle gap')
        self.assertLessEqual(worst_art, 1.0, 'painted palm-to-handle gap')
