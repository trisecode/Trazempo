from pathlib import Path
from tempfile import TemporaryDirectory
import os
import unittest

from cast_v07 import build as build_cast
from footwear_v081 import build


class FootwearPilotTests(unittest.TestCase):
    def test_fold_opt_in_retains_t3_lower_art_and_rig(self):
        s3, s4 = build(flex=True), build(folds=True)
        old, new = ({n['id']: n for n in s.snapshot()['nodes']} for s in (s3, s4))
        edited = set()
        for side in ('near', 'far'):
            stem = f'vela--{side}_boot'
            for part in ('shaft', 'shaft-outline', 'shaft-cuff', 'shaft-inlay'):
                art = f'{stem}-{part}'
                edited.add(art)
                self.assertEqual(old[art]['shape'], new[art]['shape'])
                self.assertIn('deform', new[art])
            self.assertIn(f'{stem}-gusset', new)
            self.assertIn(f'{stem}-gusset-crease', new)
            self.assertNotIn(f'{stem}-gusset', old)
        self.assertEqual({k: v for k, v in old.items() if k not in edited},
                         {k: new[k] for k in old if k not in edited})
        with TemporaryDirectory() as root:
            s4.save(Path(root) / 'folded', validator=os.environ['TRAZEMPO_GRAPH'])

    def test_sole_opt_in_changes_only_boot_art_on_both_feet(self):
        s2, s3 = build(), build(flex=True)
        old, new = ({n['id']: n for n in scene.snapshot()['nodes']} for scene in (s2, s3))
        parts = set()
        for side in ('near', 'far'):
            boot = f'vela--{side}_boot'
            for suffix in ('sole', 'welt', 'vela-riding-boot', 'boot-inlay', 'boot-vamp'):
                part = f'{boot}-{suffix}'
                parts.add(part)
                self.assertNotIn('deform', old[part])
                self.assertIn('deform', new[part])
                self.assertEqual(old[part]['order'], new[part]['order'])
        self.assertEqual({n: new[n] for n in old if n not in parts},
                         {n: old[n] for n in old if n not in parts})
        self.assertEqual(new.keys() - old.keys(), {f'vela--{side}_boot-sole-{suffix}'
                         for side in ('near', 'far') for suffix in ('flex', 'driver')})
        with TemporaryDirectory() as root:
            project = s3.save(Path(root) / 'flex', validator=os.environ['TRAZEMPO_GRAPH'])
            self.assertEqual((project / 'graph.json').read_text(), s3.to_json())

    def test_fixed_vela_fit_changes_only_footwear_art(self):
        before = build_cast('tall')[0].snapshot()
        scene = build()
        after = scene.snapshot()
        self.assertEqual({k: v for k, v in after.items() if k != 'nodes'},
                         {k: v for k, v in before.items() if k != 'nodes'})
        old, new = ({n['id']: n for n in g['nodes']} for g in (before, after))
        changed, added = set(), set()
        for side in ('near', 'far'):
            boot = f'vela--{side}_boot'
            leg = f'vela--{side}_leg'
            shaft = f'{boot}-shaft'
            changed.update(f'{boot}-{part}' for part in ('vela-riding-boot', 'boot-inlay', 'boot-vamp'))
            added.update((shaft, f'{shaft}-outline', f'{shaft}-cuff', f'{shaft}-inlay'))
            self.assertIn(shaft, new, side)
            self.assertEqual((new[shaft]['parent'], new[shaft]['socket']), (leg, 'forearm'))
            self.assertEqual(new[f'{boot}-vela-riding-boot']['parent'], boot)
            for part in changed:
                self.assertEqual({k: v for k, v in old[part].items() if k != 'shape'},
                                 {k: v for k, v in new[part].items() if k != 'shape'})
                self.assertNotEqual(new[part]['shape'], old[part]['shape'])
        self.assertEqual(new.keys() - old.keys(), added)
        self.assertEqual({k: v for k, v in new.items() if k not in changed | added},
                         {k: v for k, v in old.items() if k not in changed})
        with TemporaryDirectory() as root:
            project = scene.save(Path(root) / 'fixed', validator=os.environ['TRAZEMPO_GRAPH'])
            self.assertEqual((project / 'graph.json').read_text(), scene.to_json())
