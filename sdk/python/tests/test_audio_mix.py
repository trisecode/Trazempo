from dataclasses import replace
import hashlib
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from trazempo.audio import AudioTimeline, PreparedAudio, write_audio_project
from trazempo.audio_events import motion_audio_events
from trazempo.graph import SceneGraph
from trazempo.motions import MotionScore, compile_motion
from trazempo.rig import ProfileProportions


class AudioMixTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.motion = compile_motion(MotionScore(), ProfileProportions())
        cls.events = {event.id: event for event in motion_audio_events(cls.motion)}

    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.pcm = (b"RIFFL\x00\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x02\x00"
                    b"\x80\xbb\x00\x00\x00\xee\x02\x00\x04\x00\x10\x00data(\x00\x00\x00"
                    + b"\x01\x00\xff\xff" * 10)
        self.asset = PreparedAudio("step", hashlib.sha256(self.pcm).hexdigest(), 10)
        self.audio = AudioTimeline()
        self.audio.add_asset(self.asset)
        self.audio.add_track("fx", "effects")
        self.audio.add_track("voice", "voice")
        self.audio.add_clip("brake", "fx", "step", seconds=.125, source_start=2, source_end=9)
        for id, scope, event in (("brake", "take", "brake"), ("hit", "take", "punch"),
                                 ("other", "other-take", "brake")):
            self.audio.add_binding(id, "fx", "step", motion_id=scope, event=self.events[event],
                                   source_start=2, source_end=9)

    def test_track_mix_updates_only_named_fields(self):
        before = self.audio.snapshot()
        self.audio.set_track_mix("fx", gain=0, mute=True, solo=True)
        self.audio.set_track_mix("voice", gain=4)
        self.audio.set_track_mix("fx", gain=.625)
        expected = {**before, "tracks": [
            {**before["tracks"][0], "gain": .625, "mute": True, "solo": True},
            {**before["tracks"][1], "gain": 4},
        ]}
        detached = self.audio.snapshot()
        self.assertEqual(detached, expected)
        detached["tracks"][0]["gain"] = 0
        self.assertEqual(self.audio.snapshot(), expected)
        self.audio.set_track_mix("fx", gain=1, mute=False, solo=False)
        self.assertEqual(self.audio.snapshot()["tracks"][0],
                         {"id": "fx", "kind": "effects", "gain": 1, "mute": False, "solo": False})

    def test_invalid_track_mix_is_atomic(self):
        self.audio.set_track_mix("fx", gain=.5, mute=True)
        before = self.audio.snapshot()
        for id, changes, message in (
            *(("fx", {"solo": True, "gain": value}, "audio track gain must be a finite number from 0 to 4")
              for value in (-.01, 4.01, True, "1", None, float("inf"), float("-inf"), float("nan"))),
            ("fx", {"gain": 4, "mute": 1}, "audio track mute must be a bool"),
            ("fx", {"mute": False, "solo": 0}, "audio track solo must be a bool"),
            ("missing", {"gain": 4}, "unknown audio track 'missing'"),
        ):
            with self.subTest(id=id, changes=changes):
                with self.assertRaises(ValueError) as raised:
                    self.audio.set_track_mix(id, **changes)
                self.assertEqual(str(raised.exception), message)
                self.assertEqual(self.audio.snapshot(), before)

    def test_fades_use_trimmed_length_and_are_atomic_for_both_placement_kinds(self):
        expected = self.audio.snapshot()
        for key, setter_name in (("clips", "set_clip_fades"), ("bindings", "set_binding_fades")):
            setter = getattr(self.audio, setter_name)
            setter("brake", fade_in=3, fade_out=4)  # exactly the seven-frame trim
            expected[key][0].update(fade_in=3, fade_out=4)
            self.assertEqual(self.audio.snapshot(), expected)
            for id, changes, message in (
                ("brake", {"fade_in": 4}, "audio fades must fit within the source range"),
                ("brake", {"fade_in": 8, "fade_out": 0}, "audio fades must fit within the source range"),
                ("brake", {"fade_in": -1, "fade_out": 0}, "audio fade_in must be a nonnegative integer"),
                ("brake", {"fade_in": 0, "fade_out": 1.0}, "audio fade_out must be a nonnegative integer"),
                ("brake", {"fade_in": True}, "audio fade_in must be a nonnegative integer"),
                ("brake", {"fade_out": None}, "audio fade_out must be a nonnegative integer"),
                ("missing", {"fade_out": 0}, f"unknown audio {key[:-1]} 'missing'"),
            ):
                with self.subTest(key=key, id=id, changes=changes):
                    with self.assertRaises(ValueError) as raised:
                        setter(id, **changes)
                    self.assertEqual(str(raised.exception), message)
                    self.assertEqual(self.audio.snapshot(), expected)
            setter("brake", fade_in=0)
            expected[key][0]["fade_in"] = 0
            self.assertEqual(self.audio.snapshot(), expected)

    def test_load_copy_and_regenerate_keep_legacy_shape_and_optional_fields(self):
        validator = os.environ["TRAZEMPO_GRAPH"]
        scene = SceneGraph(32, 32, duration=1, fps=24)
        scene.group("actor")
        base = scene.save(self.root / "base", validator=validator)
        manifest = base / "audio.json"
        legacy = self.audio.snapshot()
        self.assertEqual(legacy["tracks"], [{"id": "fx", "kind": "effects"}, {"id": "voice", "kind": "voice"}])
        for row in legacy["clips"] + legacy["bindings"]:
            self.assertTrue({"fade_in", "fade_out"}.isdisjoint(row))
        manifest.write_text(json.dumps(legacy))
        self.assertEqual(AudioTimeline.load(base).snapshot(), legacy)

        mixed = self.audio.snapshot()
        mixed["tracks"][0].update(gain=0, mute=True, solo=True)
        mixed["tracks"][1].update(gain=1, solo=False)
        mixed["clips"][0]["fade_in"] = 7
        mixed["bindings"][0]["fade_out"] = 7
        mixed["bindings"][1]["fade_out"] = 0
        source_text = json.dumps(mixed)
        manifest.write_text(source_text)
        prepared = base / self.asset.prepared_path
        prepared.parent.mkdir()
        prepared.write_bytes(self.pcm)
        self.assertEqual(AudioTimeline.load(base).snapshot(), mixed)
        copy = write_audio_project(base, self.root / "copy")
        regenerated = write_audio_project(copy, self.root / "regenerated", scene=scene, validator=validator)
        for project in (copy, regenerated):
            self.assertEqual(AudioTimeline.load(project).snapshot(), mixed)
            self.assertEqual((project / self.asset.prepared_path).read_bytes(), self.pcm)
        self.assertEqual((copy / "audio.json").read_bytes(), (regenerated / "audio.json").read_bytes())
        self.assertEqual(manifest.read_text(), source_text)
        self.assertEqual(prepared.read_bytes(), self.pcm)

    def test_manifest_load_rejects_bad_controls_and_remains_strict_about_fields(self):
        manifest = self.root / "audio.json"
        for key, fields, message in (
            ("tracks", {"gain": float("nan")}, "audio track gain must be a finite number from 0 to 4"),
            ("tracks", {"mute": 1}, "audio track mute must be a bool"),
            ("tracks", {"solo": None}, "audio track solo must be a bool"),
            ("tracks", {"fade_in": 0}, "expected audio fields: id kind"),
            ("clips", {"fade_in": 1.0}, "audio fade_in must be a nonnegative integer"),
            ("clips", {"gain": 1}, "expected audio fields: id track_id asset_id start source_start source_end"),
            ("bindings", {"fade_out": True}, "audio fade_out must be a nonnegative integer"),
            ("bindings", {"fade_in": 3, "fade_out": 5}, "audio fades must fit within the source range"),
        ):
            with self.subTest(key=key, fields=fields):
                document = self.audio.snapshot()
                document[key][0].update(fields)
                payload = json.dumps(document)
                manifest.write_text(payload)
                with self.assertRaises(ValueError) as raised:
                    AudioTimeline.load(self.root)
                self.assertEqual(str(raised.exception), message)
                self.assertEqual(manifest.read_text(), payload)

    def test_retime_keeps_mix_and_does_not_move_independent_clips(self):
        self.audio.set_track_mix("fx", solo=True)
        self.audio.set_clip_fades("brake", fade_out=7)
        self.audio.set_binding_fades("brake", fade_in=4, fade_out=3)
        self.audio.set_binding_fades("hit", fade_in=5)
        self.audio.set_binding_fades("other", fade_out=6)
        before = self.audio.snapshot()
        retimed = compile_motion(self.motion.score.retime("run", 1.75), ProfileProportions())
        no_hit = replace(retimed, contacts=tuple(c for c in retimed.contacts if c.role != "arm.near.hand"))
        with self.assertRaisesRegex(ValueError, "^audio motion 'take' has no event 'punch'$"):
            self.audio.resolve_motion("take", no_hit)
        self.assertEqual(self.audio.snapshot(), before)
        self.audio.resolve_motion("take", retimed)
        starts = {event.id: round(event.seconds * 48000) for event in motion_audio_events(retimed)}
        self.assertNotEqual(starts["brake"], before["bindings"][0]["start"])
        self.assertEqual(self.audio.snapshot(), {**before, "bindings": [
            {**row, "start": starts[row["event_id"]]} if row["motion_id"] == "take" else row
            for row in before["bindings"]
        ]})
