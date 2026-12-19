from dataclasses import replace
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from trazempo.audio import AudioTimeline, PreparedAudio
from trazempo.audio_events import motion_audio_events
from trazempo.motions import Contact, MotionScore, compile_motion
from trazempo.rig import ProfileProportions


def compiled(score=None):
    return compile_motion(score or MotionScore(), ProfileProportions())


def timeline():
    audio = AudioTimeline()
    audio.add_track('fx', 'effects')
    audio.add_asset(PreparedAudio('sound', '0' * 64, 10))
    return audio


class MotionAudioTests(unittest.TestCase):
    def test_touchdowns_are_gaps_in_same_foot_support_not_landmark_edges(self):
        motion = compiled()
        hit = next(c for c in motion.contacts if c.role == 'arm.near.hand')
        contacts = [
            ('walk', 'near.heel', 0, 1),              # initial support is not a step
            ('walk', 'far.heel', 0, .25),
            ('walk', 'far.toe', .5, .75),
            ('walk', 'far.heel', .5, .875),          # simultaneous marks count once
            ('walk', 'far.toe', .625, .7),           # contained mark must not shorten support
            ('walk', 'far.toe', .75, 1),
            ('walk', 'far.heel', 1, 1.125),          # abutting marks are continuous
            ('walk', 'near.toe', .75, 1.5),          # overlapping marks are continuous
            ('run', 'near.heel', 1.5, 1.75),         # action boundary is not a new step
            ('run', 'far.heel', 1.875, 2.125),
            ('run', 'near.heel', 1.875, 2.25),        # simultaneous steps on different feet
        ]
        contacts = tuple(Contact(action, 'leg.' + role, (0, 0), start, end)
                         for action, role, start, end in contacts) + (hit,)
        events = motion_audio_events(replace(motion, contacts=contacts[::-1]))
        self.assertEqual(events, motion_audio_events(replace(motion, contacts=contacts)))
        self.assertEqual([(e.id, e.kind, e.role, e.seconds) for e in events], [
            ('touchdown-walk-far-1', 'touchdown', 'leg.far', .5),
            ('touchdown-run-far-1', 'touchdown', 'leg.far', 1.875),
            ('touchdown-run-near-1', 'touchdown', 'leg.near', 1.875),
            ('brake', 'brake', 'leg.near.heel', motion.score.span('brake')[0]),
            ('punch', 'punch', hit.role, hit.start),
        ])
        self.assertGreater(hit.start, motion.score.span('punch')[0])

    def test_bindings_use_exact_sample_offsets_and_reject_partial_updates(self):
        motion = compiled()
        events = {event.id: event for event in motion_audio_events(motion)}
        retimed = compiled(motion.score.retime('run', 1.75))
        audio = timeline()
        audio.add_clip('brake', 'fx', 'sound', frame=1, fps=29, source_end=1)
        for identifier, scope, event_id in (('brake', 'take', 'brake'), ('hit', 'take', 'punch'),
                                            ('other-brake', 'other', 'brake')):
            audio.add_binding(identifier, 'fx', 'sound', motion_id=scope, event=events[event_id], source_start=1)
        before = audio.snapshot()
        self.assertEqual(before['bindings'], [
            dict(id=identifier, track_id='fx', asset_id='sound', motion_id=scope, event_id=event_id,
                 start=round(events[event_id].seconds * 48000), source_start=1, source_end=10)
            for identifier, scope, event_id in (('brake', 'take', 'brake'), ('hit', 'take', 'punch'),
                                                ('other-brake', 'other', 'brake'))
        ])
        detached = audio.snapshot()
        detached['bindings'][0]['start'] = 0
        without_hit = replace(retimed, contacts=tuple(c for c in retimed.contacts if c.role != 'arm.near.hand'))
        with self.assertRaisesRegex(ValueError, "audio motion 'take' has no event 'punch'"):
            audio.resolve_motion('take', without_hit)
        self.assertEqual(audio.snapshot(), before)
        audio.resolve_motion('take', retimed)
        after = audio.snapshot()
        expected = {event.id: round(event.seconds * 48000) for event in motion_audio_events(retimed)}
        self.assertEqual(after, {**before, 'bindings': [
            {**row, 'start': expected[row['event_id']]} if row['motion_id'] == 'take' else row
            for row in before['bindings']
        ]})
        self.assertEqual(after['clips'], [dict(id='brake', track_id='fx', asset_id='sound', start=1655,
                                              source_start=0, source_end=1)])
        audio.resolve_motion('take', retimed)
        self.assertEqual(audio.snapshot(), after)

    def test_invalid_bindings_preserve_timeline_and_invalid_manifests_fail_load(self):
        event = next(e for e in motion_audio_events(compiled()) if e.id == 'brake')
        audio = timeline()
        audio.add_binding('bound', 'fx', 'sound', motion_id='take', event=event)
        before = audio.snapshot()
        for identifier, track, asset, kwargs, message in (
            ('bound', 'fx', 'sound', {}, "duplicate audio ID 'bound'"),
            ('more', 'missing', 'sound', {}, "unknown audio track 'missing'"),
            ('more', 'fx', 'missing', {}, "unknown audio asset 'missing'"),
            ('more', 'fx', 'sound', {'motion_id': '../take'}, 'invalid audio motion ID'),
            ('more', 'fx', 'sound', {'source_end': 11}, 'audio clip source range'),
            ('more', 'fx', 'sound', {'event': replace(event, seconds=10**18)}, 'audio clip position is out of range'),
        ):
            with self.subTest(message=message), self.assertRaisesRegex(ValueError, message):
                audio.add_binding(identifier, track, asset, **({'motion_id': 'take', 'event': event} | kwargs))
        self.assertEqual(audio.snapshot(), before)

        row, = before['bindings']
        with TemporaryDirectory() as scratch:
            path = Path(scratch) / 'audio.json'
            for bindings, message in (
                ({}, 'audio manifest bindings must be an array'),
                ([row, row], "duplicate audio ID 'bound'"),
                ([{**row, 'event_id': 'bad event'}], 'invalid audio event ID'),
                ([{**row, 'start': 1.5}], 'audio clip position is out of range'),
                ([{**row, 'start': (1 << 64) - 1}], 'audio clip position is out of range'),
                ([{**row, 'seconds': 1}], 'expected audio fields:'),
            ):
                with self.subTest(bindings=bindings):
                    source = json.dumps({**before, 'bindings': bindings})
                    path.write_text(source)
                    with self.assertRaisesRegex(ValueError, message):
                        AudioTimeline.load(scratch)
                    self.assertEqual(path.read_text(), source)

    def test_unbound_v1_and_absent_sidecars_still_load_without_new_fields(self):
        audio = timeline()
        audio.add_clip('solo', 'fx', 'sound', seconds=.125)
        legacy = audio.snapshot()
        with self.assertRaisesRegex(ValueError, '^audio placement seconds must be finite$'):
            audio.add_clip('bad', 'fx', 'sound', seconds=float('inf'))
        self.assertEqual(audio.snapshot(), legacy)
        self.assertEqual(set(legacy), {'version', 'sample_rate', 'clips', 'assets', 'tracks'})
        with TemporaryDirectory() as scratch:
            self.assertIsNone(AudioTimeline.load(scratch))
            path = Path(scratch) / 'audio.json'
            path.write_text(json.dumps(legacy))
            self.assertEqual(AudioTimeline.load(scratch).snapshot(), legacy)
