"""Exercise the local exchange command and its reusable v1 handoff."""

import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from trazempo.audio import AudioTimeline
from trazempo.dialogue import Dialogue


class ExchangeTests(unittest.TestCase):
    def run_example(self, path, *args):
        return subprocess.run([sys.executable, '-B', '-m', 'examples.dialogue_exchange',
                               str(path), *args], capture_output=True, text=True, timeout=60)

    def test_editable_shot_and_speech_disabled_controls(self):
        with TemporaryDirectory() as scratch:
            states = {}
            for actor in (None, 'pip', 'vela'):
                project = Path(scratch) / (actor or 'exchange')
                run = self.run_example(project, *(['--without', actor] if actor else []))
                self.assertEqual((run.returncode, run.stdout, run.stderr),
                                 (0, f'Saved {project.resolve()}\n', ''))
                audio = AudioTimeline.load(project)
                score = Dialogue.from_snapshot(json.loads((project / 'dialogue.json').read_text()), audio)
                graph = json.loads((project / 'graph.json').read_text())
                edits = (project / 'graph-edits.json').read_bytes()
                states[actor] = audio.snapshot(), score, graph, edits

            audio, score, graph, edits = states[None]
            self.assertEqual((graph['canvas'], graph['fps'], graph['duration']),
                             ({'width': 1920, 'height': 1080}, 24, 5.5))
            self.assertEqual([(t['id'], t['kind']) for t in audio['tracks']],
                             [('voice-pip', 'voice'), ('voice-vela', 'voice')])
            clips = sorted(audio['clips'], key=lambda c: c['start'])
            self.assertEqual([(c['id'], c['track_id'], c['start'], c['source_start'], c['source_end'])
                              for c in clips], [
                ('pip-start', 'voice-pip', 16000, 0, 60480),
                ('vela-rhythm', 'voice-vela', 102000, 72000, 152640),
                ('pip-shoes', 'voice-pip', 162000, 162240, 230400),
            ])
            lines = {b.clip_id: (b.character_id, b.transcript) for b in score.bindings}
            self.assertEqual(lines, {'pip-start': ('pip', 'La carrera empieza.'),
                                     'vela-rhythm': ('vela', 'Cada pisada marca el ritmo.'),
                                     'pip-shoes': ('pip', 'Zapatillas ligeras.')})
            self.assertTrue(all(any(m.viseme != 'rest' for m in b.marks) for b in score.bindings))
            nodes = {n['id']: n for n in graph['nodes']}
            self.assertGreater(nodes['pip--face-iris']['shape']['geometry']['origin'][0], 0)
            self.assertLess(nodes['vela--face-iris']['shape']['geometry']['origin'][0], 0)
            for actor in ('pip', 'vela'):
                control_audio, control_score, control_graph, control_edits = states[actor]
                self.assertEqual(control_audio, dict(audio, tracks=[
                    dict(t, mute=True) if t['id'] == f'voice-{actor}' else t for t in audio['tracks']]))
                self.assertEqual(control_score.bindings, tuple(b for b in score.bindings if b.character_id != actor))
                self.assertEqual(control_edits, edits)
                other = {n['id']: n for n in control_graph['nodes']}
                self.assertEqual(other.keys(), nodes.keys())
                changed = {id_ for id_ in nodes if nodes[id_] != other[id_]}
                self.assertIn(f'{actor}_viseme--rest', changed)
                for id_ in changed:
                    self.assertTrue(id_.startswith(f'{actor}_viseme--'), id_)
                    self.assertEqual(dict(nodes[id_], motion=other[id_]['motion']), other[id_])
                    self.assertEqual(nodes[id_]['motion'].keys(), {'opacity'})

    def test_refuses_existing_destination(self):
        with TemporaryDirectory() as scratch:
            path = Path(scratch) / 'existing'
            path.mkdir()
            (path / 'keep').write_text('unchanged')
            run = self.run_example(path)
            self.assertEqual((run.returncode, run.stdout, run.stderr),
                             (1, '', f'error: output already exists: {path.resolve()}\n'))
            self.assertEqual(list(path.iterdir()), [path / 'keep'])
            self.assertEqual((path / 'keep').read_text(), 'unchanged')


if __name__ == '__main__':
    unittest.main()
