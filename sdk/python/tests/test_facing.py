import json
import unittest

from trazempo.character import CharacterDefinition
from trazempo.graph import SceneGraph, Template


class Facing(unittest.TestCase):
    def setUp(self):
        self.scene = SceneGraph(800, 450, fps=24, duration=3)
        art = Template()
        art.group('torso')
        art.group('iris', parent='torso')
        cast = CharacterDefinition(art, controls={'gaze': 'iris'})
        self.actor = cast.instantiate(self.scene, 'pip')
        self.other = cast.instantiate(self.scene, 'vela')
        self.scene.set_keyframes('pip', 'x', [(0, 300, 'linear'), (3, 650, 'hold')])
        self.scene.set_keyframes(self.actor.node_id('gaze'), 'x', [(0, -2, 'hold')])

    def test_default_and_explicit_direction_are_instance_local(self):
        original = self.scene.to_json()
        self.assertEqual(self.actor.facing, 'right')
        self.assertNotIn('facing', original)
        self.actor.face('left')
        self.assertEqual(self.actor.facing, 'left')
        self.assertEqual(self.other.facing, 'right')
        doc = json.loads(self.scene.to_json())
        root = next(n for n in doc['nodes'] if n['id'] == 'pip')
        self.assertEqual(root.pop('facing'), {'initial': 'left', 'turns': []})
        self.assertEqual(doc, json.loads(original))
        self.actor.face('right')
        self.assertEqual(self.scene.to_json(), original)

    def test_two_turns_use_absolute_seconds_and_explicit_support(self):
        self.actor.turn_to('left', start=.5, duration=.625, support='near')
        self.actor.turn_to('right', start=1.125, duration=.5, support='far')
        node = next(n for n in self.scene.snapshot()['nodes'] if n['id'] == 'pip')
        self.assertEqual(node['facing'], {'initial': 'right', 'turns': [
            {'start': .5, 'duration': .625, 'support': 'near'},
            {'start': 1.125, 'duration': .5, 'support': 'far'}]})
        self.assertEqual(self.actor.facing, 'right')
        self.assertEqual(self.actor.facing_at(.49), 'right')
        self.assertEqual(self.actor.facing_at(1.125), 'left')
        self.assertEqual(self.actor.facing_at(1.625), 'right')

    def test_rejected_edits_leave_the_whole_scene_intact(self):
        self.actor.turn_to('left', duration=.6)
        before = self.scene.to_json()
        for change in [lambda: self.actor.face('up'), lambda: self.actor.face('left'),
                       lambda: self.actor.turn_to('left', start=1, duration=.5),
                       lambda: self.actor.turn_to('right', start=.5, duration=.5),
                       lambda: self.actor.turn_to('right', start=1, duration=.5, support='both')]:
            with self.assertRaises(ValueError):
                change()
            self.assertEqual(self.scene.to_json(), before)
        for duration in [0, -.1, True, float('nan'), float('inf'), 2.01]:
            with self.assertRaises(ValueError):
                self.actor.turn_to('right', start=1, duration=duration)
            self.assertEqual(self.scene.to_json(), before)
