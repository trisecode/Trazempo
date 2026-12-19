"""Foot plants and split footwear on the v0.11 production scene builders."""

import math
import unittest
from unittest.mock import patch

from trazempo.manipulation import sample_keys
from trazempo.reach import SOLE_HEEL, SOLE_TOE

from . import objects_showcase as showcase
from .objects_feet import fit_feet


def _nodes(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


def _showcase_before_fit():
    timeline = showcase.AudioTimeline()
    for track in ('ambience', 'music', 'effects', 'voice'):
        timeline.add_track(track, track)
    with patch.object(showcase, 'fit_feet', create=True):
        scene, _, _, actors = showcase.build_showcase(showcase.Dialogue(), timeline)
    return scene, actors


def _weight_before_fit(weight):
    # The production weight builder returns its scene, not its character handle.
    build_actor = showcase._actor
    actors = {}

    def capture(*args):
        actors['pip'] = build_actor(*args)
        return actors['pip']

    with (patch.object(showcase, '_actor', capture),
          patch.object(showcase, 'fit_feet', create=True)):
        return showcase.build_weight_scene(weight), actors


def _sample(node, channel, phase, default=0.0):
    keys = node.get('motion', {}).get(channel)
    return sample_keys(keys, phase) if keys else default


class PlantedFootwearTests(unittest.TestCase):
    def assert_plants(self, scene, actors, before):
        fitted = _nodes(scene)
        floor = fitted['floor']['shape']['geometry']['origin'][1]
        table = fitted['work-table-table']
        table_x = _sample(table, 'x', 0.0)
        posts = [fitted[f"{table['id']}-leg-{i}"]['shape']['geometry'] for i in (0, 1)]
        angles = {}
        # Include every rendered exposure, its following half-frame, and the end.
        times = range(round(scene.duration * scene.fps * 2) + 1)
        for who, actor in actors.items():
            root = fitted[actor.root_id]
            hip = fitted[actor.node_id('hip')]
            scale = _sample(root, 'scale', 0.0, 1.0)
            for side in ('near', 'far'):
                role = f'leg.{side}'
                leg = fitted[actor.node_id(f'{role}.target')]
                boot = fitted[actor.node_id(f'{role}.boot')]
                arm = leg['arm']
                thigh, shin = arm['lengths']
                min_knee, max_knee = arm['joint_limits']
                root_x = _sample(root, 'x', 0.0)
                initial_x = root_x + scale * _sample(leg, 'x', 0.0)
                old_x = root_x + scale * _sample(before[leg['id']], 'x', 0.0)
                heel_x, toe_x = (initial_x + scale * mark[0] for mark in (SOLE_HEEL, SOLE_TOE))
                for post in posts:
                    left = table_x + post['origin'][0]
                    right = left + post['size'][0]
                    self.assertTrue(toe_x < left or heel_x > right, (who, side, left, right))
                if (who, side) not in {('pip', 'near'), ('oro', 'far')}:
                    self.assertEqual(initial_x, old_x)
                else:
                    self.assertLess(abs(initial_x - old_x), 30.0)
                support = []
                worst = 0.0
                for i in times:
                    phase = i / (scene.fps * 2 * scene.duration)
                    tx, ty = (_sample(leg, axis, phase) for axis in 'xy')
                    dx = tx - arm['shoulder'][0] - _sample(hip, 'x', phase)
                    dy = ty - arm['shoulder'][1] - _sample(hip, 'y', phase)
                    # Reachability matters: the native IK will clamp an impossible
                    # target and the wrist socket would no longer touch the floor.
                    cos_knee = (thigh**2 + shin**2 - dx**2 - dy**2) / (2 * thigh * shin)
                    angle = math.degrees(math.acos(max(-1.0, min(1.0, cos_knee))))
                    support.append(angle)
                    self.assertLessEqual(min_knee, angle, (who, side, i))
                    self.assertLessEqual(angle, max_knee, (who, side, i))
                    self.assertEqual(_sample(boot, 'rotation', phase), 0.0)
                    for mark, (sx, sy) in (('heel', SOLE_HEEL), ('toe', SOLE_TOE)):
                        landmark = fitted[actor.node_id(f'{role}.{mark}')]
                        self.assertEqual((_sample(landmark, 'x', phase), _sample(landmark, 'y', phase)),
                                         (sx, sy))
                        px = _sample(root, 'x', phase) + scale * (tx + sx)
                        py = _sample(root, 'y', phase) + scale * (ty + sy)
                        worst = max(worst, math.hypot(px - (initial_x + scale * sx), py - floor))
                self.assertLessEqual(worst, 1.0, (who, side, worst))
                angles[who, side] = support
        return angles

    def test_showcase_feet_stay_planted_at_reachable_ankles(self):
        scene, actors = _showcase_before_fit()
        before = _nodes(scene)
        fit_feet(scene, actors)
        angles = self.assert_plants(scene, actors, before)
        for side in ('near', 'far'):
            pip = angles['pip', side]
            self.assertGreater(pip[0] - min(pip), 10.0)

    def test_weight_takes_plant_at_the_same_spot_with_distinct_knee_loads(self):
        angles = {}
        for weight in ('light', 'heavy'):
            with self.subTest(weight=weight):
                scene, actors = _weight_before_fit(weight)
                before = _nodes(scene)
                fit_feet(scene, actors)
                angles[weight] = self.assert_plants(scene, actors, before)
        if len(angles) == 2:
            for side in ('near', 'far'):
                self.assertGreater(min(angles['light']['pip', side]) - min(angles['heavy']['pip', side]),
                                   6.0)

    def test_forearm_cuffs_and_flat_socket_soles_leave_other_nodes_unchanged(self):
        scene, actors = _showcase_before_fit()
        before = _nodes(scene)
        fit_feet(scene, actors)
        fitted = _nodes(scene)
        allowed = set()
        boot_parts = {'pip': 'pip-spring-shoe', 'vela': 'vela-riding-boot', 'oro': 'oro-steel-toe'}
        for who, actor in actors.items():
            for side in ('near', 'far'):
                role = f'leg.{side}'
                boot, leg = (actor.node_id(f'{role}.{part}') for part in ('boot', 'target'))
                allowed.update({boot, leg})
                allowed.update(key for key in fitted if key.startswith(f'{boot}-'))
                self.assertTrue(fitted[leg]['parent_space_target'])
                self.assertEqual(fitted[boot]['socket'], 'wrist')
                for suffix in ('shaft', 'shaft-outline'):
                    cuff = fitted.get(f'{boot}-{suffix}')
                    self.assertIsNotNone(cuff, (who, side, suffix))
                    self.assertEqual((cuff['parent'], cuff['socket']), (leg, 'forearm'))
                lower = f'{boot}-{boot_parts[who]}'
                self.assertNotEqual(fitted[lower]['shape'], before[lower]['shape'])
                self.assertEqual(fitted[lower]['parent'], boot)
                self.assertEqual(fitted[f'{boot}-sole'], before[f'{boot}-sole'])
        self.assertEqual({k: v for k, v in fitted.items() if k not in allowed},
                         {k: v for k, v in before.items() if k not in allowed})
        self.assertTrue(before.keys() <= fitted.keys())
        exact = scene.to_json()
        fit_feet(scene, actors)
        self.assertEqual(scene.to_json(), exact)
        camera, _ = showcase._camera()
        self.assertLess(len(showcase.compose(scene, camera).to_json().encode('utf-8')), 1 << 20)


if __name__ == '__main__':
    unittest.main()
