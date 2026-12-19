import hashlib
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from trazempo.audio import AudioTimeline, PreparedAudio, write_audio_project
from trazempo.graph import SceneGraph


class AudioTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.validator = os.environ["TRAZEMPO_GRAPH"]
        self.bundle = self.root / "bundle"
        media = self.bundle / "audio-assets"
        media.mkdir(parents=True)
        self.pcm = (b"RIFFD\x00\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x02\x00"
                    b"\x80\xbb\x00\x00\x00\xee\x02\x00\x04\x00\x10\x00data \x00\x00\x00"
                    + b"\x01\x00\xff\xff" * 8)
        self.asset = PreparedAudio("step", hashlib.sha256(self.pcm).hexdigest(), 8)
        self.wav = self.bundle / self.asset.prepared_path
        self.wav.write_bytes(self.pcm)

    def timeline(self):
        audio = AudioTimeline()
        for kind in ("ambience", "music", "effects", "voice"):
            audio.add_track(kind, kind)
        audio.add_asset(self.asset)
        audio.add_clip("step-a", "effects", "step", frame=108, fps=24, source_start=1, source_end=8)
        audio.add_clip("step-b", "voice", "step", seconds=0.125)
        return audio

    def project(self, *, duration=1, name="base"):
        scene = SceneGraph(32, 32, duration=duration, fps=24)
        scene.group("actor")
        if name is None:
            return scene
        return scene.save(self.root / name, validator=self.validator)

    def test_detached_tracks_exact_placement_and_half_open_trim(self):
        audio = self.timeline()
        expected = {
            "version": 1, "sample_rate": 48000,
            "assets": [{"id": "step", "prepared_sha256": self.asset.prepared_sha256, "sample_frames": 8}],
            "tracks": [{"id": kind, "kind": kind} for kind in ("ambience", "effects", "music", "voice")],
            "clips": [{"id": "step-a", "track_id": "effects", "asset_id": "step", "start": 216000,
                       "source_start": 1, "source_end": 8},
                      {"id": "step-b", "track_id": "voice", "asset_id": "step", "start": 6000,
                       "source_start": 0, "source_end": 8}],
        }
        result = audio.snapshot()
        self.assertEqual(result, expected)
        result["clips"][0]["start"] = 0
        self.assertEqual(audio.snapshot(), expected)
        audio.add_clip("odd-fps", "effects", "step", frame=1, fps=29)
        audio.add_clip("tie", "voice", "step", seconds=0.00003125)
        starts = {clip["id"]: clip["start"] for clip in audio.snapshot()["clips"]}
        self.assertEqual((starts["odd-fps"], starts["tie"]), (1655, 2))
        self.assertEqual(self.wav.read_bytes(), self.pcm)

    def test_rejected_authoring_does_not_change_timeline(self):
        audio = self.timeline()
        before = audio.snapshot()
        for kwargs in ({}, {"frame": 1, "seconds": 0}, {"frame": 1}, {"frame": True, "fps": 24},
                       {"seconds": float("nan")}, {"seconds": -1}, {"seconds": 0, "source_end": 9},
                       {"seconds": 0, "source_start": 8}, {"seconds": 0, "source_start": True}):
            with self.subTest(kwargs=kwargs), self.assertRaises(ValueError):
                audio.add_clip("invalid", "effects", "step", **kwargs)
        for clip, track, asset in (("step-a", "effects", "step"), ("new", "missing", "step"),
                                   ("new", "effects", "missing")):
            with self.assertRaises(ValueError):
                audio.add_clip(clip, track, asset, seconds=0)
        with self.assertRaises(ValueError):
            audio.add_track("effects", "music")
        with self.assertRaises(ValueError):
            audio.add_track("other", "dialog")
        with self.assertRaises(ValueError):
            audio.add_asset(self.asset)
        self.assertEqual(audio.snapshot(), before)

    def test_copy_and_regeneration_preserve_edits_and_reopen_without_bundle(self):
        base = self.project()
        self.assertIsNone(AudioTimeline.load(base))
        plain = write_audio_project(base, self.root / "plain")
        self.assertEqual({p.name for p in plain.iterdir()}, {"graph.json"})
        edits = b' \n{"version":3,"nodes":[{"id":"actor","deltas":{"x":[[0,2,"hold"]]}}]}\n'
        (base / "graph-edits.json").write_bytes(edits)
        audio = self.timeline()
        audio.add_asset(PreparedAudio("alias", self.asset.prepared_sha256, 8))
        copy = write_audio_project(base, self.root / "copy", timeline=audio,
                                   prepared_from={"step": self.bundle, "alias": self.bundle})
        self.assertEqual((copy / "graph.json").read_bytes(), (base / "graph.json").read_bytes())
        self.bundle.rename(self.root / "offline")
        scene = self.project(duration=8, name=None)
        regen = write_audio_project(copy, self.root / "regen", scene=scene, validator=self.validator)
        self.assertEqual((regen / "graph.json").read_text(), scene.to_json())
        for project in (copy, regen):
            self.assertEqual((project / "graph-edits.json").read_bytes(), edits)
            self.assertEqual(list((project / "audio-assets").iterdir()), [project / self.asset.prepared_path])
            self.assertEqual((project / self.asset.prepared_path).read_bytes(), self.pcm)
            manifest = project / "audio.json"
            self.assertEqual(json.loads(manifest.read_bytes()), audio.snapshot())
            self.assertEqual(AudioTimeline.load(project).snapshot(), audio.snapshot())
        self.assertEqual((copy / "audio.json").read_bytes(), (regen / "audio.json").read_bytes())
        self.assertEqual({p.name for p in base.iterdir()}, {"graph.json", "graph-edits.json"})
        with self.assertRaises(FileExistsError):
            write_audio_project(copy, regen)
        self.assertEqual((regen / "graph.json").read_text(), scene.to_json())

    def test_missing_corrupt_or_unsafe_inputs_never_publish(self):
        base = self.project()
        kwargs = {"timeline": self.timeline(), "prepared_from": {"step": self.bundle}}
        dest = self.root / "dest"
        self.wav.rename(self.root / "kept.wav")
        with self.assertRaisesRegex(ValueError, "prepared audio 'step'"):
            write_audio_project(base, dest, **kwargs)
        self.wav.symlink_to(self.root / "kept.wav")
        with self.assertRaisesRegex(ValueError, "prepared audio 'step'"):
            write_audio_project(base, dest, **kwargs)
        self.wav.rename(self.root / "media-link")
        for invalid_pcm in (self.pcm[:-4], self.pcm[:-1] + b"\x01"):
            self.wav.write_bytes(invalid_pcm)
            with self.assertRaisesRegex(ValueError, "prepared audio 'step'"):
                write_audio_project(base, dest, **kwargs)
        held_media = self.wav.parent.rename(self.bundle / "held-media")
        self.wav.parent.symlink_to(held_media, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, "prepared audio 'step'.*expected a real directory"):
            write_audio_project(base, dest, **kwargs)
        document = kwargs["timeline"].snapshot()
        document["assets"][0]["prepared_path"] = "../kept.wav"
        (base / "audio.json").write_text(json.dumps(document))
        with self.assertRaisesRegex(ValueError, "expected audio fields: id prepared_sha256 sample_frames"):
            write_audio_project(base, dest)
        self.assertEqual(set(self.root.iterdir()), {base, self.bundle, self.root / "kept.wav", self.root / "media-link"})
        self.assertEqual((self.root / "kept.wav").read_bytes(), self.pcm)
        self.assertEqual(json.loads((base / "audio.json").read_bytes()), document)

    def test_correct_digest_does_not_make_a_noncanonical_wav_usable(self):
        data = self.pcm[:22] + b"\x01" + self.pcm[23:]  # mono, no longer canonical
        asset = PreparedAudio("bad", hashlib.sha256(data).hexdigest(), 8)
        (self.bundle / asset.prepared_path).write_bytes(data)
        audio = AudioTimeline()
        audio.add_asset(asset)
        base = self.project()
        with self.assertRaisesRegex(ValueError, "prepared audio 'bad': invalid prepared WAV header"):
            write_audio_project(base, self.root / "dest", timeline=audio, prepared_from={"bad": self.bundle})
        self.assertEqual(set(self.root.iterdir()), {base, self.bundle})
        self.assertEqual((self.bundle / asset.prepared_path).read_bytes(), data)
