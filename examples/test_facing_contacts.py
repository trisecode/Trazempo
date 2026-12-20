"""Production interaction checks, with an offline native probe.

    umask 077; PYTHONPATH=sdk/python:. python3 -B -m unittest -v examples.test_facing_contacts
"""

from copy import deepcopy
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from . import objects_showcase as showcase
from .facing_contacts import orient_interaction


class FacingContacts(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        timeline = showcase.AudioTimeline()
        for track in ('ambience', 'music', 'effects', 'voice'):
            timeline.add_track(track, track)
        cls.scene, _, _, cls.actors = showcase.build_showcase(showcase.Dialogue(), timeline)

    def test_detached_actor_edit_keeps_the_stage_and_other_rigs_unchanged(self):
        before = self.scene.to_json()
        left = deepcopy(self.scene)
        orient_interaction(left, 'pip')
        self.assertEqual(self.scene.to_json(), before)
        right_nodes = {n['id']: n for n in self.scene.snapshot()['nodes']}
        left_nodes = {n['id']: n for n in left.snapshot()['nodes']}
        self.assertEqual(right_nodes.keys(), left_nodes.keys())
        self.assertEqual(left_nodes['pip']['facing'], {'initial': 'left', 'turns': []})
        for node_id, node in right_nodes.items():
            if node_id != 'pip' and not node_id.startswith(('pip--', 'front-pip--')):
                self.assertEqual(left_nodes[node_id], node, node_id)

    def test_native_production_carry_door_and_handover_at_96_hz(self):
        right, left = deepcopy(self.scene), deepcopy(self.scene)
        for who in ('pip', 'vela', 'oro'):
            orient_interaction(left, who)
        windows = []
        for name, who, side, prop, grip, start, end, _, _ in showcase._contact_windows(
                showcase._seconds_tracks(right), self.actors):
            if name == 'table-grip':
                continue
            # Include the held approaches/departures as well as the shared interval.
            if name == 'handoff-giver':
                start = showcase._H_TIMES['grip']
            elif name == 'handoff-receiver':
                end = showcase._H_TIMES['rest']
            windows.append(dict(label=name, actor=who, side=side,
                                grip=prop.node_id('handle' if grip == 'handle' else f'handle-{grip}'),
                                start=start, end=end))
        # Both copies, as well as all compiler output, live outside the worktree.
        with TemporaryDirectory(prefix='trazempo-facing-contacts-') as scratch:
            scratch = Path(scratch)
            right_path, left_path, windows_path = (scratch / name for name in
                                                   ('right.json', 'left.json', 'windows.json'))
            right_path.write_text(right.to_json(), encoding='utf-8')
            left_path.write_text(left.to_json(), encoding='utf-8')
            windows_path.write_text(json.dumps(windows), encoding='utf-8')
            run = subprocess.run(
                ['cargo', 'run', '--offline', '--locked', '--quiet', '-p', 'trazempo-pose',
                 '--example', 'facing_contacts', '--', right_path, left_path, windows_path],
                cwd=Path(__file__).resolve().parents[1], capture_output=True, text=True,
                env={**os.environ, 'CARGO_TARGET_DIR': str(scratch / 'build'), 'TMPDIR': str(scratch)},
                timeout=120,
            )
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(run.stderr, '')
        report = json.loads(run.stdout)
        self.assertEqual(report['wrist_pairs'], 14_406)
        self.assertLessEqual(report['take_wrist_drift_px'], 1.0)
        rows = report['windows']
        self.assertEqual([(row['label'], row['samples']) for row in rows], [
            ('carry-grip', 568), ('carry-grip-far', 568), ('door-handle', 136),
            ('handoff-giver', 156), ('handoff-receiver', 232),
        ])
        for row in rows:
            self.assertEqual(row['joint_samples'], row['samples'] * 8, row)
            self.assertEqual(row['unreachable'], 0, row)
            for field in ('right_grip_px', 'left_grip_px', 'wrist_drift_px', 'plant_px'):
                self.assertLessEqual(row[field], 1.0, row)
        print(run.stdout, end='')  # retain the native audit counts and maxima in the test log


if __name__ == '__main__':
    unittest.main()
