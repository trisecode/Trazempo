import unittest

from examples.turn_study import build


class TurnStudy(unittest.TestCase):
    def test_round_trip_profiles_in_shared_world(self):
        scene = build()
        nodes = {n['id']: n for n in scene.snapshot()['nodes']}
        self.assertEqual((scene.width, scene.height, scene.fps, scene.duration), (1920, 1080, 24, 4))
        for i, name in enumerate(('pip', 'vela', 'oro')):
            with self.subTest(name=name):
                self.assertEqual(nodes[name]['facing'], {
                    'initial': 'left' if i == 1 else 'right', 'turns': [
                        {'start': .5, 'duration': 1, 'support': 'near'},
                        {'start': 2.5, 'duration': 1, 'support': 'far'}]})
                self.assertEqual(nodes[name]['motion']['x'][0][1], 360 + i * 600)
                self.assertEqual(nodes[name+'--hip']['motion']['x'][0][1], 0)
                for side in ('near', 'far'):
                    self.assertEqual(nodes[f'{name}--{side}_leg']['motion']['y'][0][1], 819)
        self.assertLess(len(scene.to_json().encode()), 1024**2)
