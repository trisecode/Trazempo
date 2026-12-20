import unittest

from trazempo.character import CharacterDefinition
from trazempo.graph import SceneGraph, Template, rect


class Styles(unittest.TestCase):
    def setUp(self):
        art = Template()
        art.group('body')
        art.shape('patch', rect((0, 0), (10, 10), fill=(44, 22, 88, 255)), parent='body')
        self.cast = CharacterDefinition(art, controls={'coat': 'patch', 'chest': 'body'})
        self.scene = SceneGraph(800, 450, fps=24, duration=2)
        self.actor = self.cast.instantiate(self.scene, 'vela')
        self.actor.turn_to('left', start=.5, duration=1)

    def test_local_preset_reset_is_lossless(self):
        before = self.scene.to_json()
        self.assertNotIn('style', before)
        for preset in ('cartoon', 'anime', 'minimal'):
            self.actor.set_style(preset, texture=True)
            root = next(n for n in self.scene.snapshot()['nodes'] if n['id'] == 'vela')
            self.assertEqual(root['style'], {'preset': preset, 'texture': True})
            self.actor.set_style(None)
            self.assertEqual(self.scene.to_json(), before)

    def test_definition_roles_and_instance_do_not_leak(self):
        styled = self.cast.styled('anime', roles={'coat': 'cloth'})
        actor = styled.variant().instantiate(self.scene, 'oro')
        styled.instantiate(self.scene, 'pip')
        actor.set_style('minimal')
        nodes = {n['id']: n for n in self.scene.snapshot()['nodes']}
        self.assertEqual(nodes['oro']['style'], {'preset': 'minimal'})
        self.assertEqual(nodes['pip']['style'], {'preset': 'anime'})
        self.assertEqual(nodes['oro--patch']['paint_role'], 'cloth')
        self.assertNotIn('paint_role', nodes['vela--patch'])
        self.assertNotIn('style', nodes['vela'])

    def test_invalid_changes_are_atomic(self):
        before = self.scene.to_json()
        for preset, texture in [('photo', False), (True, False), ('anime', 1), (None, True)]:
            with self.assertRaises(ValueError):
                self.actor.set_style(preset, texture=texture)
        for roles in ({'coat': 'glass'}, {'chest': 'skin'}, {'missing': 'detail'}, []):
            with self.assertRaises(ValueError):
                self.cast.styled('anime', roles=roles)
        self.assertEqual(self.scene.to_json(), before)

    def test_non_string_role_cannot_corrupt_scene(self):
        from collections import UserString
        before = self.scene.to_json()
        with self.assertRaisesRegex(ValueError, "invalid paint role for 'coat'"):
            self.cast.styled('anime', roles={'coat': UserString('cloth')}).instantiate(self.scene, 'wrapped')
        self.assertEqual(self.scene.to_json(), before)
