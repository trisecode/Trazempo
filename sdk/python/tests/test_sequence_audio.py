import hashlib
import json
import os
from pathlib import Path
import struct
from tempfile import TemporaryDirectory
import unittest

from trazempo.audio import AudioTimeline, PreparedAudio, write_audio_project
from trazempo.dialogue import Dialogue, DialogueBinding, ResolvedMark, VisemeMark
from trazempo.graph import SceneGraph
from trazempo.sequence import Sequence


class SequenceAudioTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.scratch = Path(scratch.name)
        self.root = self.scratch / "montage"
        self.root.mkdir()
        self.bundle = self.scratch / "bundle"
        (self.bundle / "audio-assets").mkdir(parents=True)
        self.validator = os.environ["TRAZEMPO_GRAPH"]

    def asset(self, id, count, values=(), *, fill=0):
        samples = bytearray(struct.pack("<hh", fill, fill) * count)
        for index, value in values:
            struct.pack_into("<hh", samples, index * 4, value, value)
        header = struct.pack("<4sI8sIHHIIHH4sI", b"RIFF", len(samples) + 36, b"WAVEfmt ",
                             16, 1, 2, 48000, 192000, 4, 16, b"data", len(samples))
        pcm = header + samples
        asset = PreparedAudio(id, hashlib.sha256(pcm).hexdigest(), count)
        (self.bundle / asset.prepared_path).write_bytes(pcm)
        return asset

    def timeline(self, asset, kind, *, start=0, source_start=0, source_end=None):
        audio = AudioTimeline()
        audio.add_asset(asset)
        audio.add_track(kind, kind)
        audio.add_clip("line", kind, asset.id, frame=start, fps=24, source_start=source_start,
                       source_end=source_end)
        return audio

    def montage(self):
        graph = SceneGraph(8, 6, duration=1, fps=24)
        graph.group("pip")
        base = graph.save(self.scratch / "graph", validator=self.validator)
        repeated = self.timeline(self.asset("pip", 16000, [(8099, 31), (8100, 91), (4100, 44)]),
                                 "voice", start=1, source_start=100, source_end=13100)
        next_audio = self.timeline(self.asset("door", 16000, [(5999, 92), (6000, 32),
                                                             (13999, 43), (14000, 93)]), "effects")
        for name, audio in (("room", repeated), ("door", next_audio)):
            prepared = {asset["id"]: self.bundle for asset in audio.snapshot()["assets"]}
            write_audio_project(base, self.root / name, timeline=audio, prepared_from=prepared)
        sequence = Sequence(8, 6, 24)
        sequence.add_shot("entrance", "room", 1, 5)
        sequence.add_shot("reply", "door", 3, 9)
        sequence.add_shot("return", "room", 2, 8, transition={"kind": "fade_black", "frames": 3})
        sequence.save(self.root, validator=self.validator)
        return Sequence.open(self.root, validator=self.validator)

    def files(self):
        return {p.relative_to(self.root): p.read_bytes() for p in self.root.rglob("*") if p.is_file()}

    def test_cut_and_overlap_ownership_choose_one_local_impulse_and_keep_global_bed(self):
        from trazempo.sequence_audio import local_audio_spans, save_global_audio

        sequence = self.montage()
        before = self.files()
        bed = self.asset("music", 26000, fill=1)
        global_audio = self.timeline(bed, "music")
        global_audio.set_track_mix("music", gain=0.5)
        global_audio.set_clip_fades("line", fade_out=4)
        authored = global_audio.snapshot()
        self.assertIsNone(AudioTimeline.load(self.root))
        self.assertEqual(save_global_audio(self.root, global_audio, prepared_from={bed.id: self.bundle}),
                         self.root)
        self.assertEqual(global_audio.snapshot(), authored)
        self.assertEqual(AudioTimeline.load(self.root).snapshot(), authored)
        self.assertEqual((self.root / bed.prepared_path).read_bytes(),
                         (self.bundle / bed.prepared_path).read_bytes())
        self.assertEqual({p: (self.root / p).read_bytes() for p in before}, before)

        spans = local_audio_spans(sequence)
        self.assertEqual([(s.shot_id, s.project, s.shot_start_frame, s.start_frame, s.end_frame,
                           s.start_sample, s.end_sample, s.local_start_sample) for s in spans], [
            ("entrance", "room", 0, 0, 4, 0, 8000, 2000),
            ("reply", "door", 4, 4, 8, 8000, 16000, 6000),
            ("return", "room", 7, 8, 13, 16000, 26000, 6000),
        ])
        # Probe the authored WAVs at the two samples straddling each handoff.
        for global_sample, expected in ((7999, 31), (8000, 32), (15999, 43), (16000, 44)):
            with self.subTest(sample=global_sample):
                owner, = [s for s in spans if s.start_sample <= global_sample < s.end_sample]
                project = self.root / owner.project
                source = AudioTimeline.load(project).snapshot()
                clip, = source["clips"]
                asset = PreparedAudio(**source["assets"][0])
                local = owner.local_start_sample + global_sample - owner.start_sample
                offset = clip["source_start"] + local - clip["start"]
                pcm = (project / asset.prepared_path).read_bytes()
                self.assertEqual(struct.unpack_from("<hh", pcm, 44 + 4 * offset), (expected, expected))
                bed_pcm = (self.root / bed.prepared_path).read_bytes()
                self.assertEqual(struct.unpack_from("<hh", bed_pcm, 44 + 4 * global_sample), (1, 1))
        saved = self.files()
        with self.assertRaises(FileExistsError):
            save_global_audio(self.root, AudioTimeline())
        self.assertEqual(self.files(), saved)

    def test_dialogue_projects_each_occurrence_and_carries_only_existing_held_state(self):
        from trazempo.sequence_audio import project_dialogue

        sequence = self.montage()
        source = AudioTimeline.load(self.root / "room")
        source.add_clip("hidden", "voice", "pip", frame=1, fps=24, source_start=4100, source_end=4500)
        source.add_clip("outside", "voice", "pip", frame=20, fps=24, source_end=100)
        score = Dialogue([
            DialogueBinding("pip", "line", "Hola", [
                VisemeMark("hidden", 90, "U"), VisemeMark("first", 100, "MBP"),
                VisemeMark("held", 4000, "A"), VisemeMark("cut", 8100, "O"),
                VisemeMark("end", 13100, "rest"),
            ]),
            DialogueBinding("pip", "hidden", "Sí", [VisemeMark("prior", 4099, "A")]),
            DialogueBinding("pip", "outside", "No", [VisemeMark("outside", 0, "A")]),
        ])
        authored = self.root / "room" / "dialogue.json"
        authored.write_text(json.dumps(score.snapshot()))
        score = Dialogue.from_snapshot(json.loads(authored.read_text()), source)
        before = (sequence.snapshot(), source.snapshot(), score.snapshot(), self.files())
        clips = project_dialogue(sequence, {"room": source}, {"room": score})
        self.assertEqual([(c.shot_id, c.project, c.clip_id, c.character_id, c.asset_id, c.transcript,
                           c.start_sample, c.end_sample, c.source_start, c.source_end, c.marks)
                          for c in clips], [
            ("entrance", "room", "hidden", "pip", "pip", "Sí", 0, 400, 4100, 4500, ()),
            ("entrance", "room", "line", "pip", "pip", "Hola", 0, 8000, 100, 8100, (
                ResolvedMark("pip", "line", "first", 100, "MBP", 0),
                ResolvedMark("pip", "line", "held", 4000, "A", 3900),
            )),
            ("return", "room", "line", "pip", "pip", "Hola", 16000, 25000, 4100, 13100, (
                ResolvedMark("pip", "line", "held", 4000, "A", 16000),
                ResolvedMark("pip", "line", "cut", 8100, "O", 20000),
            )),
        ])
        with self.assertRaisesRegex(ValueError, "no audio timeline for dialogue project 'room'"):
            project_dialogue(sequence, {}, {"room": score})
        self.assertEqual((sequence.snapshot(), source.snapshot(), score.snapshot(), self.files()), before)

    def test_fractional_fps_clock_uses_absolute_boundaries_and_contiguous_local_samples(self):
        from trazempo.sequence_audio import local_audio_spans, project_dialogue

        sequence = Sequence(8, 6, 29)
        self.assertEqual(local_audio_spans(sequence), ())
        sequence.add_shot("first", "one", 1, 6)
        sequence.add_shot("second", "two", 3, 9, transition={"kind": "dissolve", "frames": 4})
        spans = local_audio_spans(sequence)
        self.assertEqual([(s.start_sample, s.end_sample, s.local_start_sample) for s in spans], [
            (0, 4966, 1655), (4966, 11586, 8276),
        ])
        audio = self.timeline(PreparedAudio("voice", "0" * 64, 16000), "voice")
        score = Dialogue([DialogueBinding("pip", "line", "Hola", [
            VisemeMark("prior", 8275, "MBP"), VisemeMark("exact", 8276, "A"),
            VisemeMark("last", 14895, "F"), VisemeMark("right", 14896, "rest"),
        ])])
        clip, = project_dialogue(sequence, {"two": audio}, {"two": score})
        self.assertEqual((clip.source_start, clip.source_end, clip.start_sample, clip.end_sample),
                         (8276, 14896, 4966, 11586))
        self.assertEqual(clip.marks, (ResolvedMark("pip", "line", "exact", 8276, "A", 4966),
                                      ResolvedMark("pip", "line", "last", 14895, "F", 11585)))

    def test_global_save_reuses_existing_prepared_media_without_replacing_or_accepting_bad_assets(self):
        from trazempo.sequence_audio import save_global_audio

        self.montage()
        bed = self.asset("bed", 10, fill=5)
        extra = self.asset("extra", 12, fill=6)
        audio = self.timeline(bed, "ambience")
        audio.add_asset(extra)
        (self.root / "audio-assets").mkdir()
        existing = self.root / bed.prepared_path
        existing.write_bytes(b"conflict")
        sources = {bed.id: self.bundle, extra.id: self.bundle}
        before = self.files()
        with self.assertRaises(ValueError):
            save_global_audio(self.root, audio, prepared_from=sources)
        self.assertEqual(self.files(), before)
        existing.write_bytes((self.bundle / bed.prepared_path).read_bytes())
        inode = existing.stat().st_ino
        with self.assertRaisesRegex(ValueError, "prepared audio 'extra'"):
            save_global_audio(self.root, audio)
        self.assertIsNone(AudioTimeline.load(self.root))
        self.assertFalse((self.root / extra.prepared_path).exists())
        self.assertEqual(existing.stat().st_ino, inode)
        save_global_audio(self.root, audio, prepared_from={extra.id: self.bundle})
        self.assertEqual(existing.stat().st_ino, inode)
        self.assertEqual(AudioTimeline.load(self.root).snapshot(), audio.snapshot())
        self.assertEqual((self.root / extra.prepared_path).read_bytes(),
                         (self.bundle / extra.prepared_path).read_bytes())

    def test_global_save_never_adds_media_to_a_shot_project_named_audio_assets(self):
        from trazempo.sequence_audio import save_global_audio

        graph = SceneGraph(8, 6, duration=1, fps=24)
        graph.group("pip")
        graph.save(self.root / "audio-assets", validator=self.validator)
        sequence = Sequence(8, 6, 24)
        sequence.add_shot("entrance", "audio-assets", 1, 5)
        sequence.save(self.root, validator=self.validator)
        bed = self.asset("music", 10, fill=5)
        audio = self.timeline(bed, "music")
        before = self.files()
        with self.assertRaisesRegex(ValueError, "sequence audio-assets is a graph project"):
            save_global_audio(self.root, audio, prepared_from={bed.id: self.bundle})
        self.assertEqual(self.files(), before)

    def test_contiguous_fractional_splits_preserve_source_phase(self):
        from trazempo.sequence_audio import project_dialogue

        for start, cut, end, impulse, expected in [(3, 6, 9, 9931, 4965), (2, 3, 5, 4965, 1655)]:
            seq = Sequence(2, 1, 29)
            seq.add_shot("left", "a", start, cut)
            seq.add_shot("right", "a", cut, end)
            audio = self.timeline(PreparedAudio("v", "0" * 64, 16000), "voice")
            score = Dialogue([DialogueBinding("pip", "line", "A", [VisemeMark("m", impulse, "A")])])
            left, right = project_dialogue(seq, {"a": audio}, {"a": score})
            self.assertEqual(left.source_end, right.source_start)
            self.assertEqual([m.timeline_sample for v in (left, right) for m in v.marks], [expected])
