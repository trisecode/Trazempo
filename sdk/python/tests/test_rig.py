import math
import unittest

from trazempo.graph import SceneGraph, ellipse


def nodes(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


def position(node):
    return tuple(node['motion'][axis][0][1] for axis in 'xy')


class ProfileRigTests(unittest.TestCase):
    def test_named_controls_and_art_follow_each_definition(self):
        from trazempo.rig import ProfileProportions, profile_character

        def paint(art, roles, dimensions):
            eye = art.shape('eye', ellipse((0, 0), (4, 4), fill=(10, 20, 30, 255)),
                            parent=roles['face'])
            return {'face.eye': eye}

        scene = SceneGraph(960, 720, duration=2, fps=24)
        default = ProfileProportions()
        self.assertEqual((default.torso_length, default.torso_width, default.arm_lengths,
                          default.leg_lengths), (152, 84, (104, 96), (139, 132)))
        original = profile_character(default, paint=paint)
        broad = ProfileProportions(135, 120, (83, 99), (123, 111))
        changed = profile_character(broad, paint=paint)
        a = original.instantiate(scene, 'original')
        b = changed.instantiate(scene, 'broad')
        c = original.instantiate(scene, 'copy')
        graph = nodes(scene)
        for actor, p in ((a, default), (b, broad), (c, default)):
            def role(name):
                return graph[actor.node_id(name)]

            self.assertEqual(role('face')['parent'], actor.node_id('head'))
            self.assertEqual(role('face.eye')['parent'], actor.node_id('face'))
            self.assertEqual(role('head')['parent'], actor.node_id('torso'))
            self.assertEqual(position(role('head'))[1], -p.torso_length)
            for side, sign in (('near', 1), ('far', -1)):
                arm, leg = f'arm.{side}', f'leg.{side}'
                wrist, ankle = role(arm+'.target'), role(leg+'.target')
                shoulder = role(arm+'.shoulder')
                self.assertEqual(position(shoulder), ((.08 if sign > 0 else .26)*p.torso_width,
                                                      -.86*p.torso_length))
                self.assertEqual(wrist['parent'], shoulder['id'])
                self.assertNotIn('parent_space_target', wrist)
                self.assertEqual(ankle['parent'], actor.node_id('hip'))
                self.assertTrue(ankle['parent_space_target'])
                for target, lengths, limits, kind in ((wrist, p.arm_lengths, [30, 175], arm),
                                                      (ankle, p.leg_lengths, [25, 178], leg)):
                    self.assertEqual(target['arm']['lengths'], list(lengths))
                    self.assertEqual(target['arm']['joint_limits'], limits)
                    a_len, b_len = lengths
                    reach = math.dist(position(target), target['arm']['shoulder'])
                    angle = math.degrees(math.acos((a_len*a_len + b_len*b_len - reach*reach)/(2*a_len*b_len)))
                    self.assertLess(limits[0], angle)
                    self.assertLess(angle, limits[1])
                for target, name, socket in ((wrist, arm+'.elbow', 'forearm'),
                                              (wrist, arm+'.hand', 'wrist'),
                                              (ankle, leg+'.knee', 'forearm'),
                                              (ankle, leg+'.boot', 'wrist')):
                    self.assertEqual((role(name)['parent'], role(name)['socket']), (target['id'], socket))
                self.assertEqual(role(arm+'.palm')['parent'], actor.node_id(arm+'.hand'))
                for contact in ('heel', 'toe'):
                    sole = role(leg+'.'+contact)
                    self.assertEqual(sole['parent'], actor.node_id(leg+'.boot'))
                    self.assertAlmostEqual(position(ankle)[1] + position(sole)[1], p.neutral_floor_y)
        b.override(colors={'face.eye': (50, 60, 70, 255)}, pose={'head': -10})
        after = nodes(scene)
        self.assertEqual(after[b.node_id('face.eye')]['shape']['fill'], [50, 60, 70, 255])
        self.assertEqual(after[b.node_id('head')]['motion']['rotation'], [[0, -10, 'hold']])
        self.assertTrue(all(after[key] == value for key, value in graph.items()
                            if key not in {b.node_id('face.eye'), b.node_id('head')}))

    def test_elastic_is_explicit_and_does_not_change_knees(self):
        from trazempo.rig import ProfileProportions, profile_character

        scene = SceneGraph(960, 720, duration=2, fps=24)
        elastic = profile_character(arm_stretch=1.25).instantiate(scene, 'elastic')
        human = profile_character().instantiate(scene, 'human')
        graph = nodes(scene)
        for side in ('near', 'far'):
            arm = f'arm.{side}.target'
            leg = f'leg.{side}.target'
            self.assertEqual(graph[elastic.node_id(arm)]['max_stretch'], 1.25)
            self.assertNotIn('joint_limits', graph[elastic.node_id(arm)]['arm'])
            self.assertNotIn('max_stretch', graph[human.node_id(arm)])
            self.assertEqual(graph[elastic.node_id(leg)]['arm'], graph[human.node_id(leg)]['arm'])
            self.assertNotIn('max_stretch', graph[elastic.node_id(leg)])

        before = scene.to_json()
        for operation, message in (
            (lambda: ProfileProportions(torso_length=0), 'torso_length must be in [1, 10000] px'),
            (lambda: ProfileProportions(torso_width=float('inf')), 'torso_width must be in [1, 10000] px'),
            (lambda: ProfileProportions(arm_lengths=(104,)), 'arm_lengths must be two lengths in [0.001, 10000] px'),
            (lambda: ProfileProportions(leg_lengths=(0, 132)), 'leg_lengths must be two lengths in [0.001, 10000] px'),
            (lambda: profile_character(arm_stretch=1), 'arm_stretch must be in (1, 8]'),
            (lambda: profile_character(arm_stretch=9), 'arm_stretch must be in (1, 8]'),
            (lambda: profile_character(paint=lambda art, roles, p: {'hip': roles['face']}),
             "paint cannot replace rig role 'hip'"),
        ):
            with self.subTest(message=message):
                with self.assertRaises(ValueError) as error:
                    operation()
                self.assertEqual(str(error.exception), message)
                self.assertEqual(scene.to_json(), before)
