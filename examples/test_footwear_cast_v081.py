import unittest

from camera_v08 import choreograph, compose
from cast_v07 import BODIES, CAST, build as build_cast
from footwear_cast_v081 import build
from footwear_v081 import build as build_vela


def nodes(scene):
    return {n['id']: n for n in scene.snapshot()['nodes']}


class FootwearCastTests(unittest.TestCase):
    def test_all_profiles_retain_controls_and_exact_effects_camera(self):
        for body in BODIES:
            with self.subTest(body=body):
                fixed, result, _ = build_cast(body)
                plan = choreograph(result.motion, fps=fixed.fps, viewport=(fixed.width, fixed.height))
                _, effects = compose(fixed, plan)
                cast = build(body)
                self.assertEqual(set(cast), {'fixed', 'effects'})
                name = CAST[body].name.lower()
                stems = [f'{name}--{side}_boot' for side in ('near', 'far')]
                for take, original in (('fixed', fixed), ('effects', effects)):
                    old, new = nodes(original), nodes(cast[take])
                    untouched = {key: value for key, value in old.items()
                                 if not any(key.startswith(stem+'-') for stem in stems)}
                    self.assertEqual(untouched, {key: new[key] for key in untouched})
                    for stem in stems:
                        self.assertIn('deform', new[stem+'-shaft'])
                        self.assertIn('deform', new[stem+'-sole'])
                        self.assertIn('deform', new[stem+'-gusset'])
                        if body == 'short':
                            for part in ('speed-flash', 'ankle-wrap'):
                                self.assertEqual(old[f'{stem}-{part}']['shape']['fill'],
                                                 new[f'{stem}-{part}']['shape']['fill'])
                        if body == 'broad':
                            self.assertEqual(old[stem+'-toe-plate']['shape'], new[stem+'-toe-plate']['shape'])
                            self.assertNotIn('deform', new[stem+'-toe-plate'])
                            for i in range(3):
                                part = f'{stem}-boot-hardware-{i}'
                                self.assertEqual(old[part]['shape']['stroke'], new[part]['shape']['stroke'])
        self.assertEqual(build('tall')['fixed'].to_json(), build_vela(folds=True).to_json())
