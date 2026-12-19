import json
import os
from pathlib import Path
from struct import unpack
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from audio_reference import take_cues, write_fixture
from cast_v07 import BODIES, build


class AudioReferenceTests(unittest.TestCase):
    def test_contact_onsets_not_new_landmarks_or_held_support(self):
        for body in BODIES:
            with self.subTest(body=body):
                scene, result, _ = build(body)
                cues = take_cues(result.motion, fps=scene.fps)
                self.assertEqual([(c['frame'], c['kind'], c['role']) for c in cues], [
                    (18, 'touchdown', 'leg.far.heel'), (36, 'touchdown', 'leg.near.heel'),
                    (54, 'touchdown', 'leg.far.heel'), (72, 'touchdown', 'leg.near.heel'),
                    (90, 'touchdown', 'leg.far.heel'), (108, 'brake', 'leg.near.heel'),
                    (108, 'touchdown', 'leg.near.heel'),
                    (118, 'touchdown', 'leg.far.heel+toe'), (185, 'punch', 'arm.near.hand'),
                ])
                for cue in cues:
                    scored_frame = 117.5 if cue['frame'] == 118 else cue['frame']
                    self.assertAlmostEqual(scored_frame / 24, cue['seconds'])

    def test_fixture_graph_and_stereo_samples_share_three_frames(self):
        with TemporaryDirectory() as scratch:
            root = Path(scratch)
            fixture = write_fixture(root, validator=os.environ['TRAZEMPO_GRAPH'])
            self.assertEqual([c['frame'] for c in fixture['markers']], [0, 2160, 4319])
            offsets = (0, 4_320_000, 8_638_000)
            self.assertEqual([c['sample'] for c in fixture['markers']], list(offsets))
            graph = json.loads((root / 'flash-project/graph.json').read_text())
            size = graph['canvas']['width'] * graph['canvas']['height'] * 4
            self.assertEqual((graph['fps'], graph['duration']), (24, 180))
            with subprocess.Popen([os.environ['TRAZEMPO_GRAPH_FRAMES'], root / 'flash-project'],
                                  stdout=subprocess.PIPE) as render:
                for frame in range(4320):
                    pixel = b'\xff\xff\xff\xff' if frame in (0, 2160, 4319) else b'\0\0\0\xff'
                    self.assertEqual(render.stdout.read(size), pixel * (size // 4), f'frame {frame}')
                self.assertEqual(render.stdout.read(), b'')
                self.assertEqual(render.wait(), 0)
            with (root / 'clicks.wav').open('rb') as audio:
                self.assertEqual(unpack('<4sI4s4sIHHIIHH4sI', audio.read(44)),
                                 (b'RIFF', 34_560_036, b'WAVE', b'fmt ', 16, 1, 2, 48000, 192000,
                                  4, 16, b'data', 34_560_000))
                for start in (*offsets, 8_640_000):
                    gap = 4 * start + 44 - audio.tell()
                    self.assertEqual(audio.read(gap), bytes(gap))
                    if start == 8_640_000:
                        break
                    audio_bytes = audio.read(240 * 4)
                    self.assertEqual(len(audio_bytes), 960)
                    for i in range(0, 960, 4):
                        left, right = audio_bytes[i:i+2], audio_bytes[i+2:i+4]
                        self.assertEqual(left, right)
                        self.assertLessEqual(abs(int.from_bytes(left, 'little', signed=True)), 1024)
                        self.assertNotEqual(left, b'\0\0')
                self.assertEqual(audio.read(1), b'')

    def test_existing_output_is_rejected_without_touching_files(self):
        with TemporaryDirectory() as scratch:
            output = Path(scratch).resolve()
            original = output / 'keep'
            original.write_bytes(b'original')
            run = subprocess.run([sys.executable, '-B', Path(__file__).with_name('audio_reference.py'), output],
                                 capture_output=True, text=True, check=False)
            self.assertEqual((run.returncode, run.stdout, run.stderr),
                             (1, '', f'error: output directory already exists: {output}\n'))
            self.assertEqual(list(output.iterdir()), [original])
            self.assertEqual(original.read_bytes(), b'original')
