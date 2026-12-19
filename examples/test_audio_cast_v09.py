"""Author the six local cast projects and check the native, offline mix."""

from hashlib import sha256
import json
import os
from pathlib import Path
from struct import iter_unpack, unpack_from
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.audio import AudioTimeline, PreparedAudio

from audio_cast_v09 import build_cast

REPO = Path(__file__).resolve().parents[1]
EXPORTS = REPO / 'exports/trazempo-v081'
AUDIOS = REPO / 'audios'
TAKE_SAMPLES = 412000
FRAME_SAMPLES = 2000
EVENTS = {
    'touchdown-walk-far-1': 36000, 'touchdown-walk-near-1': 72000,
    'touchdown-walk-far-2': 108000, 'touchdown-run-near-1': 144000,
    'touchdown-run-far-1': 180000, 'brake': 216000, 'touchdown-brake-near-1': 216000,
    'touchdown-brake-far-1': 235000, 'punch': 370000,
}
TAKES = {
    'short': ('zapatilla', 'narrador', 290400),
    'tall': ('bota_cuero', 'mujer', 283200),
    'broad': ('bota_pesada', 'varon_grave', 327840),
}


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


class CastAudioTests(unittest.TestCase):
    def test_requires_existing_empty_scratch(self):
        with TemporaryDirectory() as scratch:
            root = Path(scratch)
            missing = root / 'missing'
            with self.assertRaises(FileNotFoundError):
                build_cast(missing)
            self.assertFalse(missing.exists())
            sentinel = root / 'keep'
            sentinel.write_text('keep', encoding='utf-8')
            with self.assertRaises(ValueError):
                build_cast(root)
            self.assertEqual(list(root.iterdir()), [sentinel])
            self.assertEqual(sentinel.read_text(encoding='utf-8'), 'keep')

    def test_six_editable_projects_and_native_mixes(self):
        graphs = {body: EXPORTS / body / 'effects/project/graph.json' for body in TAKES}
        graph_hashes = {body: digest(path) for body, path in graphs.items()}
        originals = {path.stem: path for path in AUDIOS.glob('*/*.wav')}
        original_hashes = {stem: digest(path) for stem, path in originals.items()}
        mixer = Path(os.environ['TRAZEMPO_GRAPH']).with_name('mix_pcm')

        with TemporaryDirectory() as scratch:
            root = Path(scratch)
            built = build_cast(root)
            self.assertEqual({p.relative_to(root).as_posix() for p in root.glob('*/*/project')},
                             {f'{b}/{v}/project' for b in TAKES for v in ('full', 'effects')})
            self.assertEqual(built, root.resolve())
            for body, (shoe, voice, voice_end) in TAKES.items():
                with self.subTest(body=body):
                    variants = {}
                    for variant in ('full', 'effects'):
                        project = root / body / variant / 'project'
                        variants[variant] = self.check_project(
                            project, body, shoe, voice, voice_end, graph_hashes[body], originals, mixer)
                    full, full_pcm = variants['full']
                    effects, effects_pcm = variants['effects']
                    self.assertEqual([t for t in full['tracks'] if t.get('mute')], [])
                    self.assertEqual(effects, {**full, 'tracks': [
                        {**t, 'mute': True} if t['kind'] in ('music', 'voice') else t
                        for t in full['tracks']
                    ]})
                    self.assertNotEqual(full_pcm, effects_pcm)
        self.assertEqual({body: digest(path) for body, path in graphs.items()}, graph_hashes)
        self.assertTrue(all({p.name for p in graph.parent.iterdir()} == {'graph.json'}
                            for graph in graphs.values()))
        self.assertEqual({stem: digest(path) for stem, path in originals.items()}, original_hashes)

    def check_project(self, project, body, shoe, voice, voice_end, graph_hash, originals, mixer):
        self.assertEqual(digest(project / 'graph.json'), graph_hash)
        graph = json.loads((project / 'graph.json').read_bytes())
        self.assertEqual((graph['canvas'], graph['fps'], graph['duration']),
                         ({'width': 1920, 'height': 1080}, 24, 206 / 24))
        self.assertEqual({p.name for p in project.iterdir()}, {'graph.json', 'audio.json', 'audio-assets'})
        timeline = AudioTimeline.load(project).snapshot()
        self.assertEqual(timeline['sample_rate'], 48000)
        self.assertCountEqual([t['kind'] for t in timeline['tracks']],
                              ['effects', 'ambience', 'music', 'voice'])
        self.assertFalse(any(t.get('solo') for t in timeline['tracks']))

        clips = {c['id']: c for c in timeline['clips']}
        self.assertEqual(set(clips), {'ambience', 'music', 'narration', 'breathing', 'effort'})
        narration = clips['narration']
        self.assertEqual((narration['track_id'], narration['asset_id'], narration['start'],
                          narration['source_start'], narration['source_end']),
                         ('voice', f'narracion_prueba_{voice}', 12000, 0, voice_end))
        for bed in ('ambience', 'music'):
            self.assertEqual((clips[bed]['track_id'], clips[bed]['start'], clips[bed]['source_end']),
                             (bed, 0, TAKE_SAMPLES))
        for cue, prefix in (('breathing', 'respiracion_'), ('effort', 'esfuerzo_')):
            self.assertEqual(clips[cue]['track_id'], 'effects')
            self.assertTrue(clips[cue]['asset_id'].startswith(prefix))

        bindings = timeline['bindings']
        self.assertEqual({b['event_id']: b['start'] for b in bindings}, EVENTS)
        self.assertEqual(len(bindings), len(EVENTS))
        self.assertTrue(all(b['motion_id'] == body and b['track_id'] == 'effects' for b in bindings))
        steps = {b['asset_id'] for b in bindings if b['event_id'].startswith('touchdown-')}
        self.assertEqual(steps, {f'paso_{shoe}_{i:02d}' for i in range(1, 5)})
        hits = {b['event_id']: b['asset_id'] for b in bindings if b['event_id'] in ('brake', 'punch')}
        self.assertTrue(hits['brake'].startswith('frenada_'))
        self.assertTrue(hits['punch'].startswith('impacto_'))

        placements = [*clips.values(), *bindings]
        self.assertEqual({a['id'] for a in timeline['assets']}, {c['asset_id'] for c in placements})
        media = {}
        for row in timeline['assets']:
            asset = PreparedAudio(**row)
            wav = (project / asset.prepared_path).read_bytes()
            self.assertEqual(sha256(wav).hexdigest(), asset.prepared_sha256)
            self.assertEqual(len(wav), 44 + asset.sample_frames * 4)
            self.assertEqual(unpack_from('<4sI4s4sIHHIIHH4sI', wav),
                             (b'RIFF', len(wav) - 8, b'WAVE', b'fmt ', 16, 1, 2, 48000,
                              192000, 4, 16, b'data', len(wav) - 44))
            self.assertEqual(wav[44:], originals[asset.id].read_bytes()[44:], asset.id)
            media[asset.id] = wav
        self.assertEqual({p.name for p in (project / 'audio-assets').iterdir()},
                         {f"{a['prepared_sha256']}.wav" for a in timeline['assets']})
        for clip in placements:
            duration = clip['source_end'] - clip['source_start']
            self.assertGreater(clip['fade_in'], 0)
            self.assertGreater(clip['fade_out'], 0)
            self.assertLessEqual(clip['fade_in'] + clip['fade_out'], duration)
            self.assertLessEqual(clip['start'] + duration, TAKE_SAMPLES)
        gain = next(t['gain'] for t in timeline['tracks'] if t['kind'] == 'effects')
        for binding in bindings:
            # The prepared transient, with the authored fade and gain, must be
            # present within one 24 fps frame of the saved motion event.
            offset = 44 + binding['source_start'] * 4
            window = media[binding['asset_id']][offset:offset + FRAME_SAMPLES * 4]
            onset = next((i for i, stereo in enumerate(iter_unpack('<hh', window))
                          if max(map(abs, stereo)) * gain * min(1, i / binding['fade_in']) >= 256),
                         None)
            self.assertIsNotNone(onset, binding['event_id'])

        run = subprocess.run([mixer, project, str(TAKE_SAMPLES)], capture_output=True)
        self.assertEqual(run.returncode, 0, run.stderr.decode())
        self.assertEqual(len(run.stdout), TAKE_SAMPLES * 4)
        stats = dict(field.split('=') for field in run.stderr.decode().split())
        self.assertEqual(int(stats['duration_frames']), TAKE_SAMPLES)
        self.assertEqual(float(stats['gain']), 1)
        self.assertGreater(float(stats['peak']), 0)
        self.assertLessEqual(float(stats['peak']), 23000)  # at least 3 dB below full scale
        self.assertEqual(run.stdout[:4], bytes(4))
        self.assertEqual(run.stdout[-4:], bytes(4))
        return timeline, run.stdout


if __name__ == '__main__':
    unittest.main()
