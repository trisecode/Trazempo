"""The half-turn drawings attach to the cast without replacing profile art."""
import unittest

from examples.cast_v07 import build
from examples.turn_art import install_turn_art


def index(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


class TurnArtwork(unittest.TestCase):
    def test_each_cast_member_has_two_independent_fitted_drawings(self):
        identities = (
            ('short', 'swept-quiff', 'ear-stud', 'freckle'),
            ('tall', 'braided-crown', 'pendant', 'plait'),
            ('broad', 'brush-cut', 'brass-earplug', 'beard'),
        )
        crowns = []
        for body, hair, jewelry, detail in identities:
            with self.subTest(body=body):
                scene, _, actor = build(body)
                before = index(scene)
                head = actor.node_id('head')
                install_turn_art(scene, actor, body)
                after = index(scene)
                self.assertEqual({name: after[name] for name in before}, before)
                variants = []
                for view in ('q', 'f'):
                    variant = f'{head}-{view}'
                    self.assertEqual(after[variant]['parent'], head)
                    shapes = {name.removeprefix(variant + '-'): node['shape']
                              for name, node in after.items() if node['parent'] == variant}
                    self.assertTrue({'neck', 'face', hair, jewelry, detail, 'ear-near', 'ear-far',
                                     'eye-near', 'eye-far', 'nose', 'mouth'} <= shapes.keys())
                    self.assertGreaterEqual(len(shapes), 18)
                    variants.append(shapes)
                for piece in ('neck', 'face', hair, 'eye-far', 'nose', 'mouth'):
                    self.assertNotEqual(variants[0][piece], variants[1][piece])
                crowns.append(variants[1][hair])
        self.assertEqual(len({repr(crown) for crown in crowns}), 3)

    def test_wrong_body_and_duplicate_install_do_not_mutate_the_scene(self):
        scene, _, actor = build('short')
        before = scene.to_json()
        with self.assertRaisesRegex(ValueError, '^unknown cast body: solid$'):
            install_turn_art(scene, actor, 'solid')
        self.assertEqual(scene.to_json(), before)
        install_turn_art(scene, actor, 'short')
        before = scene.to_json()
        with self.assertRaisesRegex(ValueError, "^duplicate node id 'pip--head-q'$"):
            install_turn_art(scene, actor, 'short')
        self.assertEqual(scene.to_json(), before)
