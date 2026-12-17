"""Full-size integration check; build pose and scout-frames first."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


def borders(path):
    renderer = ROOT / 'apps/viewer/target/debug/scout-frames'
    rows = []
    with subprocess.Popen([renderer, path], stdout=subprocess.PIPE) as proc:
        for _ in range(96):
            frame = proc.stdout.read(1920 * 1080 * 4)
            if len(frame) != 1920 * 1080 * 4:
                raise AssertionError('incomplete frame')
            margin = 1920 * 4 * 8
            rows.append((frame[:margin], frame[-margin:]))
        if proc.stdout.read(1) or proc.wait():
            raise AssertionError('unexpected renderer output')
    return rows


class JumpFraming(unittest.TestCase):
    def test_spin_keeps_fingers_inside_frame(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / 'jump'
            result = subprocess.run(
                [sys.executable, '-B', ROOT / 'examples/jump.py',
                 '--pose', ROOT / 'target/debug/pose', out],
                env=dict(os.environ, PYTHONPATH=str(ROOT / 'sdk/python')),
                capture_output=True,
            )
            self.assertEqual((result.returncode, result.stdout, result.stderr), (0, b'', b''))
            project = out / 'jump-4s'
            edits = json.loads((project / 'edits.json').read_text())
            self.assertEqual(len(edits), 2)
            self.assertEqual(edits, json.loads((out / 'jump-8s/edits.json').read_text()))
            scene = json.loads((project / 'scene.json').read_text())
            background = out / 'background'
            background.mkdir()
            scene['motion']['opacity'] = [[0, 0, 'hold']]
            (background / 'scene.json').write_text(json.dumps(scene))
            self.assertEqual([i for i, pair in enumerate(zip(borders(project), borders(background)))
                              if pair[0] != pair[1]], [])
