"""Black-box checks for both authoring commands (no private or existing film inputs)."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
import wave


class FilmCLI(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.dest = Path(scratch.name) / 'film'

    def call(self, module, *args, expected):
        result = subprocess.run([sys.executable, '-B', '-m', f'examples.v015_film.{module}',
                                 *map(str, args), self.dest], capture_output=True, text=True, timeout=60)
        self.assertEqual((result.returncode, result.stdout, result.stderr), expected)

    def test_animatic_timings_and_existing_output(self):
        self.call('animatic', expected=(0, '240 s; 16 panels\n', ''))
        first = self.dest.read_bytes()
        doc = first.decode()
        slots = json.loads(doc.split('<script id="board" type="application/json">')[1].split('</script>')[0])
        self.assertEqual([(r['start'], r['end']) for r in slots], list(zip(
            [0, 12, 27, 40, 57, 71, 87, 100, 117, 131, 147, 161, 179, 192, 207, 223],
            [12, 27, 40, 57, 71, 87, 100, 117, 131, 147, 161, 179, 192, 207, 223, 240])))
        self.assertEqual(len({r['drawing'] for r in slots}), 16)
        self.call('animatic', expected=(1, '', 'error: output already exists\n'))
        self.assertEqual(self.dest.read_bytes(), first)

    def test_project_clock_cues_and_existing_output(self):
        args = ('--validator', os.environ['TRAZEMPO_GRAPH'])
        self.call('generate', *args, expected=(0, '5760 frames; 16 shots; 15 cuts; 39 cues\n', ''))
        before = {p.relative_to(self.dest).as_posix(): sha256(p.read_bytes()).hexdigest()
                  for p in self.dest.rglob('*') if p.is_file()}
        lock = json.loads((self.dest/'freeze.json').read_text())
        sequence = json.loads((self.dest/'sequence.json').read_text())
        self.assertEqual((sequence['canvas'], sequence['fps']), ({'width': 1920, 'height': 1080}, 24))
        shots = sequence['shots']
        self.assertEqual(sum(s['out_frame']-s['in_frame'] for s in shots), 5760)
        self.assertEqual([s['project'] for s in shots], [s['id'] for s in shots])
        self.assertEqual(lock['cuts'], [r['start'] for r in lock['shots'][1:]])
        self.assertEqual(len(lock['shots']), 16)
        self.assertEqual(lock['files'], {k: v for k,v in before.items() if k != 'freeze.json'})
        graphs = [json.loads((self.dest/s['id']/'graph.json').read_text()) for s in shots]
        self.assertEqual(len({tuple(n['id'] for n in g['nodes']) for g in graphs}), 16)
        self.assertTrue(all(any(len(k) > 2 and len({p[1] for p in k}) > 1 for n in g['nodes']
                                for k in n.get('motion', {}).values()) for g in graphs))
        audio = json.loads((self.dest/'audio.json').read_text())
        self.assertEqual(len(lock['cues']), 39)
        clips = {clip['id']: clip for clip in audio['clips']}
        self.assertEqual(set(clips), {cue['id'] for cue in lock['cues']})
        for cue in lock['cues']:
            clip = clips[cue['id']]
            shot = next(s for s in lock['shots'] if s['id'] == cue['shot'])
            self.assertEqual((clip['id'], clip['start']), (cue['id'], (shot['start']+cue['frame'])*2000))
            self.assertEqual((cue['sample'], cue['samples']), (clip['start'], clip['source_end']))
            with wave.open(str(self.dest/cue['wav']), 'rb') as wav:
                self.assertEqual((wav.getframerate(), wav.getnchannels(), wav.getsampwidth(), wav.getnframes()),
                                 (48000, 2, 2, cue['samples']))
                self.assertTrue(any(wav.readframes(cue['samples'])))
        self.call('generate', *args, expected=(1, '', 'error: output already exists\n'))
        self.assertEqual({p.relative_to(self.dest).as_posix(): sha256(p.read_bytes()).hexdigest()
                          for p in self.dest.rglob('*') if p.is_file()}, before)

    def test_missing_validator_does_not_publish(self):
        self.call('generate', '--validator', self.dest.with_suffix('.missing'),
                  expected=(1, '', 'error: validator is not executable\n'))
        self.assertFalse(self.dest.exists())
        self.assertEqual(list(self.dest.parent.iterdir()), [])
