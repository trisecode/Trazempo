"""Prove that contact-bound audio follows the cast score, not the camera cuts."""

from hashlib import sha256
import json
from math import ceil
import os
from pathlib import Path
from struct import pack
from tempfile import TemporaryDirectory
import unittest

from trazempo.audio import AudioTimeline, PreparedAudio, write_audio_project
from trazempo.audio_events import motion_audio_events

from audio_reference import take_cues
from camera_v08 import choreograph
from cast_v07 import BODIES, build as build_cast
from character_retarget import build as build_retargeted


class CastAudioEventTests(unittest.TestCase):
    def test_t1_cues_and_recompiled_run_all_bodies(self):
        validator = os.environ['TRAZEMPO_GRAPH']
        baseline = [36000, 72000, 108000, 144000, 180000, 216000, 216000, 235000, 370000]
        retimed = [36000, 72000, 108000, 144000, 192000, 240000, 240000, 259000, 394000]
        # Canonical synthetic media keeps the test offline and independent of the importer.
        pcm = (pack('<4sI4s4sIHHIIHH4sI', b'RIFF', 52, b'WAVE', b'fmt ', 16, 1, 2,
                    48000, 192000, 4, 16, b'data', 16) + pack('<hh', 1, -1) * 4)
        asset = PreparedAudio('transient', sha256(pcm).hexdigest(), 4)
        with TemporaryDirectory() as scratch:
            root = Path(scratch)
            wav = root / asset.prepared_path
            wav.parent.mkdir()
            wav.write_bytes(pcm)
            for body in BODIES:
                with self.subTest(body=body):
                    scene, result, _ = build_cast(body)
                    motion = result.motion
                    events = motion_audio_events(motion)
                    t1 = take_cues(motion, fps=scene.fps)
                    self.assertEqual([(c['frame'], c['kind']) for c in t1], [
                        (18, 'touchdown'), (36, 'touchdown'), (54, 'touchdown'), (72, 'touchdown'),
                        (90, 'touchdown'), (108, 'brake'), (108, 'touchdown'), (118, 'touchdown'),
                        (185, 'punch'),
                    ])
                    self.assertEqual([(ceil(round(e.seconds * scene.fps, 9)), e.kind, e.role) for e in events], [
                        (c['frame'], c['kind'], c['role'].rsplit('.', 1)[0]
                         if c['kind'] == 'touchdown' else c['role']) for c in t1
                    ])
                    self.assertEqual([e.seconds for e in events], [c['seconds'] for c in t1])
                    camera = choreograph(motion, fps=scene.fps, viewport=(scene.width, scene.height))
                    self.assertEqual((camera.dust.start, camera.cut, camera.shake.start), (108, 179, 185))
                    base = scene.save(root / f'{body}-base', validator=validator)

                    audio = AudioTimeline()
                    audio.add_track('effects', 'effects')
                    audio.add_track('ambient', 'ambience')
                    audio.add_asset(asset)
                    audio.add_clip('room', 'ambient', asset.id, seconds=5.5)
                    for event in events:
                        audio.add_binding(f'sfx-{event.id}', 'effects', asset.id, motion_id=body, event=event,
                                          source_start=1, source_end=3)
                    original = write_audio_project(base, root / f'{body}-audio', timeline=audio,
                                                   prepared_from={asset.id: root})
                    original_manifest = (original / 'audio.json').read_bytes()
                    self.assertEqual((original / 'graph.json').read_bytes(), (base / 'graph.json').read_bytes())
                    self.assertFalse((base / 'audio.json').exists())
                    carried = write_audio_project(original, root / f'{body}-copy')
                    self.assertEqual((carried / 'audio.json').read_bytes(), original_manifest)
                    reopened = AudioTimeline.load(carried)
                    before = reopened.snapshot()
                    self.assertEqual(before, json.loads(original_manifest))
                    self.assertEqual(before, audio.snapshot())
                    starts = {f'sfx-{e.id}': t for e, t in zip(events, baseline)}
                    self.assertEqual({row['id']: row['start'] for row in before['bindings']}, starts)

                    score = motion.score.retime('run', 48 / 24)
                    changed_scene, changed_result, _ = build_retargeted(body, score)
                    changed = changed_result.motion
                    self.assertEqual(changed.score, score)
                    self.assertNotEqual(changed.tracks, motion.tracks)
                    self.assertEqual([e.id for e in motion_audio_events(changed)], [e.id for e in events])
                    cut = choreograph(changed, fps=24, viewport=(changed_scene.width, changed_scene.height))
                    self.assertEqual((cut.dust.start, cut.cut, cut.shake.start), (120, 191, 197))
                    reopened.resolve_motion(body, changed)
                    project = write_audio_project(original, root / f'{body}-retimed', timeline=reopened,
                                                  scene=changed_scene, validator=validator)
                    self.assertEqual((project / 'graph.json').read_text(), changed_scene.to_json())
                    self.assertEqual(round(scene.duration * scene.fps), 206)
                    self.assertEqual(round(changed_scene.duration * changed_scene.fps), 218)
                    self.assertEqual((project / asset.prepared_path).read_bytes(), pcm)
                    after = AudioTimeline.load(project).snapshot()
                    new_starts = {f'sfx-{e.id}': t for e, t in zip(events, retimed)}
                    self.assertEqual(after, {**before, 'bindings': [
                        {**row, 'start': new_starts[row['id']]} for row in before['bindings']
                    ]})
                    self.assertEqual(after['clips'][0]['start'], 264000)
                    self.assertEqual((original / 'audio.json').read_bytes(), original_manifest)
