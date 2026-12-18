"""Public build and save contract for the 192-exposure salt duel."""

import errno
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest


ROOT = Path(__file__).resolve().parents[1]
VALIDATOR = ROOT / 'target/debug/examples/validate_graph'


class DuelTest(unittest.TestCase):
    def test_duel_cli_saves_native_graph_without_replacing_a_take(self):
        with TemporaryDirectory(prefix='duel-v061-test-') as directory:
            project = Path(directory) / 'take'
            cli = (sys.executable, '-B', 'examples/duel_v061.py', project, '--validator', VALIDATOR)

            def save():
                return subprocess.run(cli, cwd=ROOT, capture_output=True, text=True, timeout=30)

            result = save()
            self.assertEqual((result.returncode, result.stdout, result.stderr), (0, 'Saved graph.json.\n', ''))
            graph = project / 'graph.json'
            published = graph.read_bytes()
            self.assertLess(len(published), 1024**2)
            take = json.loads(published)
            self.assertEqual(take['version'], 3)
            self.assertEqual(take['canvas'], {'width': 1920, 'height': 1080})
            self.assertEqual((take['fps'], take['duration']), (24, 8))
            nodes = {node['id'] for node in take['nodes']}
            self.assertTrue({'salt-basin', 'courier', 'bearer', 'bearer--hammer'} <= nodes)
            from duel_v061 import build
            self.assertEqual(build().to_json().encode(), published)

            rejected = save()
            error = FileExistsError(errno.EEXIST, os.strerror(errno.EEXIST), str(project))
            self.assertEqual((rejected.returncode, rejected.stdout, rejected.stderr),
                             (1, '', f'error: {error}\n'))
            self.assertEqual(tuple(project.iterdir()), (graph,))
            self.assertEqual(tuple(project.parent.iterdir()), (project,))
            self.assertEqual(graph.read_bytes(), published)
