"""Offline integration checks for the six-shot parcel soundtrack.

Run with PYTHONPATH=sdk/python:. python3 -B -m unittest examples.test_parcel_sound.
"""
from array import array
from hashlib import sha256
import json
import math
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
import wave

from trazempo.audio import AudioTimeline, PreparedAudio
from trazempo.sequence import Sequence
from trazempo.sequence_audio import local_audio_spans

from examples.parcel_sound import write_sound


DURATIONS = (8, 10, 10, 12, 10, 10)
LINES = (
    (2, 'vela', 4., '¡Pip! Pasá, te estábamos esperando.'),
    (3, 'pip', 2., 'Traje el paquete para Oro.'),
    (3, 'vela', 6., 'Por acá, está en el taller.'),
    (4, 'oro', 4., 'A ver esa pieza nueva.'),
    (5, 'oro', 2., '¿Un pato? ¡Pedí un engranaje!'),
    (5, 'pip', 6., '¡Me equivoqué de paquete!'),
    (6, 'pip', 1., '¡Ya vuelvo!'),
)


def pcm(root, record):
    asset = PreparedAudio(**record)
    path = root / asset.prepared_path
    data = path.read_bytes()
    assert sha256(data).hexdigest() == asset.prepared_sha256
    assert len(data) == 44 + asset.sample_frames * 4
    with wave.open(str(path), 'rb') as wav:
        assert (wav.getnchannels(), wav.getsampwidth(), wav.getframerate(), wav.getnframes()) == (
            2, 2, 48000, asset.sample_frames)
        samples = array('h', wav.readframes(asset.sample_frames))
    if sys.byteorder != 'little':
        samples.byteswap()
    return samples


class ParcelSoundTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.sequence = Sequence(1920, 1080, 24)
        for shot, duration in enumerate(DURATIONS, 1):
            name = f'shot{shot:02}'
            (self.root / name).mkdir()
            # The audio example runs after graph generation; the parent's export exercises real graphs.
            (self.root / name / 'graph.json').write_text('{}\n')
            self.sequence.add_shot(name, name, 0, duration * 24)
        (self.root / 'sequence.json').write_text(json.dumps(self.sequence.snapshot()) + '\n')

    def test_offline_soundtrack_and_sample_aligned_mouth_envelopes(self):
        saved = {p: p.read_bytes() for p in self.root.rglob('*.json')}
        lines = write_sound(self.root)
        self.assertEqual([(r['shot'], r['actor'], r['start'], r['text']) for r in lines], list(LINES))
        global_audio = AudioTimeline.load(self.root).snapshot()
        self.assertEqual([t['kind'] for t in global_audio['tracks']], ['music'])
        bed, = global_audio['clips']
        self.assertEqual((bed['start'], bed['source_start'], bed['source_end']), (0, 0, 2_880_000))
        spans = local_audio_spans(self.sequence)
        self.assertEqual(spans[-1].end_sample, 2_880_000)
        music = pcm(self.root, global_audio['assets'][0])
        self.assertNotEqual(music[::2], music[1::2])
        for span in spans[1:]:
            cut = 2 * span.start_sample
            self.assertTrue(any(music[cut - 1000:cut]))
            self.assertTrue(any(music[cut:cut + 1000]))

        for shot, duration in enumerate(DURATIONS, 1):
            with self.subTest(shot=shot):
                project = self.root / f'shot{shot:02}'
                audio = AudioTimeline.load(project).snapshot()
                by_id = {asset['id']: pcm(project, asset) for asset in audio['assets']}
                kind = {t['id']: t['kind'] for t in audio['tracks']}
                kinds = {c['id']: kind[c['track_id']] for c in audio['clips']}
                self.assertIn('effects', kinds.values())
                self.assertTrue(all(any(data) for data in by_id.values()))
                voices = sorted((c for c in audio['clips'] if kinds[c['id']] == 'voice'),
                                key=lambda c: c['start'])
                rows = [r for r in lines if r['shot'] == shot]
                self.assertEqual(len(voices), len(rows))
                for clip in audio['clips']:
                    limit = clip['start'] + clip['source_end'] - clip['source_start']
                    self.assertLessEqual(limit, duration * 48000)
                for row, clip in zip(rows, voices):
                    self.assertEqual(set(row), {'shot', 'actor', 'text', 'start', 'end', 'envelope'})
                    start = clip['start']
                    self.assertEqual(row['start'], start / 48000)
                    source = by_id[clip['asset_id']][2 * clip['source_start']:2 * clip['source_end']]
                    self.assertAlmostEqual(row['end'], (start + len(source) / 2) / 48000)
                    self.assertGreater(row['end'] - row['start'], .25)
                    self.assertEqual(len(row['envelope']), duration * 24)
                    power = [0.] * (duration * 24)
                    for i, sample in enumerate(source):
                        power[(start + i // 2) // 2000] += sample ** 2
                    peak = max(power)
                    self.assertGreater(peak, 0.)
                    for actual, expected in zip(row['envelope'], power):
                        self.assertAlmostEqual(actual, math.sqrt(expected / peak), places=6)
                starts = {c['id']: c['start'] for c in audio['clips']}
                if shot in (1, 3):
                    gait = {1: (.25, .98, 1.79, 2.61, 3.51, 4.47, 5.55),
                            3: (.15, .67, .98, 1.58, 1.76, 2.53)}[shot]
                    prefix = 'walk-' if shot == 1 else 'threshold-'
                    self.assertEqual(sorted(t for id, t in starts.items() if id.startswith(prefix)),
                                     [round(t * 24) * 2000 for t in gait])
                if shot == 2:
                    self.assertEqual([starts[c] for c in ('latch', 'opening-hinge', 'door-stop')],
                                     [frame * 2000 for frame in (39, 44, 80)])
                if shot == 4:
                    # Handoff, bench, lid and duck each have an authored picture frame.
                    self.assertEqual([starts[c] for c in ('handoff-receive', 'box-on-bench',
                                                          'flap-peel', 'duck-1', 'duck-2', 'duck-3')],
                                     [frame * 2000 for frame in (82, 157, 203, 240, 248, 259)])
                if shot == 6:
                    steps = [c for c in audio['clips'] if c['id'].startswith('run')]
                    # The canal shot retimes two heel strikes per 1.2 s run cycle.
                    self.assertEqual(sorted(c['start'] for c in steps),
                                     [round((2.5 + i * .6) * 48000) for i in range(10)])
                    self.assertGreater(min(c['start'] for c in steps), rows[0]['end'] * 48000)
        self.assertEqual({p: p.read_bytes() for p in saved}, saved)

    def test_existing_shot_audio_is_not_replaced_or_partially_extended(self):
        existing = self.root / 'shot05' / 'audio.json'
        existing.write_text('sentinel\n')
        before = {p: p.read_bytes() for p in self.root.rglob('*') if p.is_file()}
        with self.assertRaises(FileExistsError):
            write_sound(self.root)
        self.assertEqual({p: p.read_bytes() for p in self.root.rglob('*') if p.is_file()}, before)
