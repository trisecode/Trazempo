import json
import unittest
from dataclasses import replace

from trazempo.audio import AudioTimeline, PreparedAudio
from trazempo.audio_events import MotionAudioEvent
from trazempo.dialogue import Dialogue, DialogueBinding, ResolvedMark, VisemeMark


class DialogueTests(unittest.TestCase):
    def setUp(self):
        self.audio = AudioTimeline()
        self.audio.add_asset(PreparedAudio("sample", "0" * 64, 1001))
        for track, kind in (("cast", "voice"), ("score", "music"), ("foley", "effects")):
            self.audio.add_track(track, kind)
        self.audio.set_track_mix("cast", gain=0.7, mute=False)
        self.audio.add_clip("line", "cast", "sample", frame=1, fps=24,
                            source_start=100, source_end=900)
        self.audio.add_clip("reply", "cast", "sample", frame=1, fps=24)
        self.audio.add_clip("bed", "score", "sample", seconds=0)
        self.audio.add_clip("tap", "foley", "sample", seconds=0)
        self.audio.set_clip_fades("line", fade_in=10, fade_out=20)
        self.audio.set_clip_fades("bed", fade_in=0, fade_out=5)
        event = MotionAudioEvent("onset", "step", "near", 0.25)
        for id, track in (("line", "foley"), ("event-voice", "cast")):
            self.audio.add_binding(id, track, "sample", motion_id="run", event=event)
            self.audio.set_binding_fades(id, fade_out=9)
        self.line = DialogueBinding("pip", "line", "¿Qué pasa?", [
            VisemeMark("tail", 900, "rest"), VisemeMark("before", 80, "A"),
            VisemeMark("first", 100, "MBP"), VisemeMark("vowel", 500, "A"),
        ])
        self.reply = DialogueBinding("vela", "reply", "¡Hola!", [VisemeMark("first", 0, "O")])
        self.dialogue = Dialogue([self.reply, self.line])
        self.audio_before = self.audio.snapshot()
        self.dialogue_before = self.dialogue.snapshot()

    def assert_inputs_unchanged(self):
        self.assertEqual(self.audio.snapshot(), self.audio_before)
        self.assertEqual(self.dialogue.snapshot(), self.dialogue_before)

    def expected_audio(self, **change):
        expected = self.audio.snapshot()
        next(row for row in expected["clips"] if row["id"] == "line").update(change)
        return expected

    def test_move_preserves_other_rows_and_maps_exact_samples_per_speaker(self):
        moved, marks = self.dialogue.move(self.audio, "pip", "line", start=12003)
        self.assertIs(type(moved), AudioTimeline)
        self.assertEqual(moved.snapshot(), self.expected_audio(start=12003))
        self.assertEqual(marks, (
            ResolvedMark("pip", "line", "first", 100, "MBP", 12003),
            ResolvedMark("pip", "line", "vowel", 500, "A", 12403),
        ))
        self.assertEqual(self.dialogue.resolve(moved, "pip"), marks)
        self.assertEqual(self.dialogue.resolve(moved, "vela"), (
            ResolvedMark("vela", "reply", "first", 0, "O", 2000),
        ))
        self.assertEqual(self.dialogue.resolve(moved, "oro"), ())
        moved.set_track_mix("cast", mute=True)
        moved.set_binding_fades("line", fade_out=99)
        self.assert_inputs_unchanged()

    def test_trim_excludes_end_and_untrim_restores_hidden_source_marks(self):
        trimmed, marks = self.dialogue.trim(self.audio, "pip", "line", source_start=100, source_end=500)
        self.assertEqual(trimmed.snapshot(), self.expected_audio(source_end=500))
        self.assertEqual(marks, (ResolvedMark("pip", "line", "first", 100, "MBP", 2000),))
        # Reopening against trimmed audio keeps out-of-range marks for a later untrim.
        reopened = Dialogue.from_snapshot(json.loads(json.dumps(self.dialogue.snapshot())), trimmed)
        expanded, marks = reopened.trim(trimmed, "pip", "line", source_start=80, source_end=901)
        self.assertEqual(expanded.snapshot(), self.expected_audio(source_start=80, source_end=901))
        self.assertEqual(marks, (
            ResolvedMark("pip", "line", "before", 80, "A", 2000),
            ResolvedMark("pip", "line", "first", 100, "MBP", 2020),
            ResolvedMark("pip", "line", "vowel", 500, "A", 2420),
            ResolvedMark("pip", "line", "tail", 900, "rest", 2820),
        ))
        self.assertEqual(trimmed.snapshot(), self.expected_audio(source_end=500))
        self.assertEqual(reopened.snapshot(), self.dialogue_before)
        self.assert_inputs_unchanged()

    def test_rejects_wrong_owner_or_invalid_placement_without_changes(self):
        for action, error in (
            (lambda: self.dialogue.move(self.audio, "vela", "line", start=0), "does not belong"),
            (lambda: self.dialogue.trim(self.audio, "pip", "reply", source_start=0, source_end=30),
             "does not belong"),
            (lambda: self.dialogue.move(self.audio, "pip", "event-voice", start=0), "no dialogue binding"),
            (lambda: self.dialogue.move(self.audio, "pip", "line", start=True), "position is out of range"),
            (lambda: self.dialogue.move(self.audio, "pip", "line", start=-1), "position is out of range"),
            (lambda: self.dialogue.move(self.audio, "pip", "line", start=2**64 - 799),
             "position is out of range"),
            (lambda: self.dialogue.trim(self.audio, "pip", "line", source_start=100, source_end=129),
             "fades must fit"),
            (lambda: self.dialogue.trim(self.audio, "pip", "line", source_start=100, source_end=100),
             "source range must be nonempty"),
            (lambda: self.dialogue.trim(self.audio, "pip", "line", source_start=100, source_end=1002),
             "source range must be nonempty"),
        ):
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                action()
            self.assert_inputs_unchanged()

    def test_rejects_invalid_bindings_and_source_marks(self):
        for clip in ("missing", "bed", "tap", "event-voice"):
            binding = replace(self.line, clip_id=clip)
            with self.subTest(clip=clip), self.assertRaisesRegex(ValueError, "independent voice clip"):
                Dialogue([binding]).validate(self.audio)
        with self.assertRaisesRegex(ValueError, "duplicate dialogue clip ID"):
            Dialogue([self.line, replace(self.line, character_id="vela")])
        for change in ({"clip_id": "bad/id"}, {"character_id": ""}, {"transcript": "\t "},
                       {"marks": [VisemeMark("first", 0, "A"), VisemeMark("first", 1, "EI")]},
                       {"marks": [VisemeMark("a", 0, "A"), VisemeMark("b", 0, "EI")]}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                replace(self.line, **change)
        for args in (("bad/id", 0, "A"), ("x", -1, "A"), ("x", True, "A"), ("x", 0, "a")):
            with self.subTest(args=args), self.assertRaises(ValueError):
                VisemeMark(*args)
        invalid = replace(self.line, marks=[VisemeMark("outside", 1001, "rest")])
        with self.assertRaisesRegex(ValueError, "outside the source asset"):
            Dialogue([invalid]).resolve(self.audio, "pip")
        self.assert_inputs_unchanged()

    def test_companion_schema_is_detached_and_strict(self):
        document = self.dialogue.snapshot()
        self.assertEqual(document, {
            "version": 1, "sample_rate": 48000, "bindings": [
                {"character_id": "pip", "clip_id": "line", "transcript": "¿Qué pasa?", "marks": [
                    {"id": "before", "source_sample": 80, "viseme": "A"},
                    {"id": "first", "source_sample": 100, "viseme": "MBP"},
                    {"id": "vowel", "source_sample": 500, "viseme": "A"},
                    {"id": "tail", "source_sample": 900, "viseme": "rest"},
                ]},
                {"character_id": "vela", "clip_id": "reply", "transcript": "¡Hola!", "marks": [
                    {"id": "first", "source_sample": 0, "viseme": "O"},
                ]},
            ],
        })
        for overrides in ({"version": 2}, {"version": True}, {"sample_rate": 44100},
                          {"bindings": {}}, {"extra": True}):
            with self.subTest(overrides=overrides), self.assertRaises(ValueError):
                Dialogue.from_snapshot(dict(document, **overrides), self.audio)
        document["bindings"][0]["marks"][0]["extra"] = True
        with self.assertRaises(ValueError):
            Dialogue.from_snapshot(document, self.audio)
        self.assert_inputs_unchanged()

    def test_resolves_multiple_clips_for_one_character_in_timeline_order(self):
        dialogue = Dialogue([replace(self.reply, character_id="pip"), self.line])
        self.assertEqual(dialogue.resolve(self.audio, "pip"), (
            ResolvedMark("pip", "line", "first", 100, "MBP", 2000),
            ResolvedMark("pip", "reply", "first", 0, "O", 2000),
            ResolvedMark("pip", "line", "vowel", 500, "A", 2400),
        ))
        self.assertEqual(dialogue.resolve(self.audio, "vela"), ())
        self.assert_inputs_unchanged()
