from pathlib import Path
from tempfile import TemporaryDirectory
import os
import unittest

from cast_v07 import build as build_cast
from footwear_v081 import build


class FootwearPilotTests(unittest.TestCase):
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
