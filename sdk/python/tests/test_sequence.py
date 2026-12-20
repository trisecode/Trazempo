import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from trazempo.graph import GraphError, SceneGraph
from trazempo.sequence import Sequence


LIMIT = 1024 * 1024
PROJECT = "sources/café"


class SequenceTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.manifest = self.root / "sequence.json"
        self.validator = Path(os.environ["TRAZEMPO_GRAPH"])
        self.frames = Path(os.environ["TRAZEMPO_GRAPH_FRAMES"])
        (self.root / "sources").mkdir()
        graph = SceneGraph(8, 6, duration=0.26, fps=10)
        graph.group("actor")
        self.project = graph.save(self.root / PROJECT, validator=self.validator)
        self.graph = self.project / "graph.json"
        self.sequence = Sequence(8, 6, 10)
        self.sequence.add_shot("shot_1-A", PROJECT, 0, 3)
        self.document = {
            "version": 1, "canvas": {"width": 8, "height": 6}, "fps": 10,
            "shots": [{"id": "shot_1-A", "project": PROJECT, "in_frame": 0, "out_frame": 3}],
        }

    def assert_invalid_source(self, error, message=None, *, sequence=None, validator=None):
        sequence = self.sequence if sequence is None else sequence
        validator = self.validator if validator is None else validator
        before = sequence.snapshot()
        source = self.graph.read_bytes()
        rejected = self.assertRaises(error) if message is None else self.assertRaisesRegex(error, message)
        with rejected:
            sequence.save(self.root, validator=validator)
        self.assertEqual(sequence.snapshot(), before)
        self.assertFalse(self.manifest.exists())
        wire = json.dumps(before).encode("utf-8")
        self.manifest.write_bytes(wire)
        rejected = self.assertRaises(error) if message is None else self.assertRaisesRegex(error, message)
        with rejected:
            Sequence.open(self.root, validator=validator)
        self.assertEqual(self.manifest.read_bytes(), wire)
        self.assertEqual(self.graph.read_bytes(), source)
        self.manifest.unlink()

    def test_round_trip_preserves_order_reuse_and_earlier_project_files(self):
        legacy = self.project / "scene.json"
        legacy.write_bytes(b"historical scene left untouched")
        edits = self.project / "graph-edits.json"
        edits.write_bytes(b'{"version":3,"nodes":[]}\n')
        before = {p.name: p.read_bytes() for p in self.project.iterdir()}
        last_id = "z" * 64
        self.sequence.add_shot(last_id, PROJECT, 2, 3)
        self.document["shots"].append({"id": last_id, "project": PROJECT, "in_frame": 2, "out_frame": 3})
        detached = self.sequence.snapshot()
        detached["canvas"]["height"] = 1
        detached["shots"][0]["project"] = "lost"
        detached["shots"].pop()
        self.assertEqual(self.sequence.snapshot(), self.document)

        self.assertEqual(self.sequence.save(self.root, validator=self.validator), self.root)
        wire = self.manifest.read_bytes()
        self.assertEqual(json.loads(wire.decode("utf-8")), self.document)
        reopened = Sequence.open(self.root, validator=self.validator)
        self.assertEqual(reopened.snapshot(), self.document)
        reopened.add_shot("new", PROJECT, 1, 2)
        self.assertEqual(len(reopened.snapshot()["shots"]), 3)
        self.assertEqual(self.sequence.snapshot(), self.document)
        self.assertEqual(self.manifest.read_bytes(), wire)
        self.assertEqual({p.name: p.read_bytes() for p in self.project.iterdir()}, before)
        self.assertEqual(set(self.root.iterdir()), {self.root / "sources", self.manifest})

    def test_no_overwrite_for_existing_manifest_or_dangling_symlink(self):
        for dangling in (False, True):
            with self.subTest(dangling=dangling):
                target = self.root / "absent"
                if dangling:
                    self.manifest.symlink_to(target)
                else:
                    self.manifest.write_bytes(b"existing bytes")
                with self.assertRaises(FileExistsError):
                    self.sequence.save(self.root, validator=self.validator)
                if dangling:
                    self.assertEqual(self.manifest.readlink(), target)
                    self.assertFalse(target.exists())
                    with self.assertRaises(OSError):
                        Sequence.open(self.root, validator=self.validator)
                else:
                    self.assertEqual(self.manifest.read_bytes(), b"existing bytes")
                self.assertEqual(self.sequence.snapshot(), self.document)
                self.manifest.unlink()

    def test_bad_author_inputs_do_not_add_shots(self):
        for width, height, fps in [(0, 6, 10), (8, 8193, 10), (8, 6, 0), (8, 6, 241),
                                   (True, 6, 10), (8, 6.0, 10), (8, 6, True)]:
            with self.subTest(canvas_and_fps=(width, height, fps)), self.assertRaises(ValueError):
                Sequence(width, height, fps)
        cases = [(name, PROJECT, 0, 1) for name in ("", "shot_1-A", "naïve", "a\n", "a" * 65, 1)]
        cases += [("next", project, 0, 1) for project in (
            "", "/café", "C:/café", "a\\b", ".", "..", "a/../b", "a/./b", "a//b", "a/",
            "a\x00b", "a\x1fb", "a\x7fb", "a\x85b", "a\ud800b", Path(PROJECT),
        )]
        cases += [("next", PROJECT, start, end) for start, end in
                  [(-1, 1), (1, 1), (2, 1), (0, 0), (False, 1), (0, True), (0, 1.0)]]
        for shot in cases:
            with self.subTest(shot=shot):
                with self.assertRaises(ValueError):
                    self.sequence.add_shot(*shot)
                self.assertEqual(self.sequence.snapshot(), self.document)
        self.assertFalse(self.manifest.exists())

    def test_open_strict_manifest_objects_and_value_types(self):
        raw = json.dumps(self.document, ensure_ascii=False).encode("utf-8")
        cases = [b"[]", b"{", raw + b" {}", b"\xef\xbb\xbf" + raw, raw.replace(b"\xc3\xa9", b"\xff")]
        for key, value, invalid in [
            (b"version", b"1", b"2"), (b"width", b"8", b"8.0"), (b"fps", b"10", b"true"),
            (b"id", b'"shot_1-A"', b'"naive\\u00e9"'), (b"out_frame", b"3", b"1.5"),
            (b"project", b'"sources/caf\xc3\xa9"', b'"../outside"'),
        ]:
            field = b'"' + key + b'": '
            cases.append(raw.replace(field + value, field + invalid))
            cases.append(raw.replace(field, b'"unknown": null, ' + field))
            cases.append(raw.replace(field, field + value + b", " + field))
        cases += [raw.replace(b'"width": 8, ', b""), raw.replace(b'{"width": 8, "height": 6}', b"[8, 6]"),
                  b'{"version":1,"canvas":{"width":8,"height":6},"fps":10,"shots":{}}',
                  b'{"version":1,"canvas":{"width":8,"height":6},"fps":10,"shots":[[]]}']
        cases += [json.dumps(dict(self.document, shots=self.document["shots"] * 2)).encode("utf-8")]
        graph_before = self.graph.read_bytes()
        for wire in cases:
            with self.subTest(wire=wire):
                self.manifest.write_bytes(wire)
                with self.assertRaises(ValueError):
                    Sequence.open(self.root, validator=self.validator)
                self.assertEqual(self.manifest.read_bytes(), wire)
                self.assertEqual(self.graph.read_bytes(), graph_before)

    def test_shot_count_and_manifest_byte_boundaries(self):
        empty = Sequence(8, 6, 10)
        self.assert_invalid_source(ValueError, sequence=empty)
        for index in range(1, 4096):
            self.sequence.add_shot(str(index), PROJECT, 2, 3)
        snapshot = self.sequence.snapshot()
        with self.assertRaises(ValueError):
            self.sequence.add_shot("overflow", PROJECT, 0, 1)
        self.assertEqual(self.sequence.snapshot(), snapshot)
        self.sequence.save(self.root, validator=self.validator)
        exact = self.manifest.read_bytes().ljust(LIMIT, b" ")
        self.manifest.write_bytes(exact)
        self.assertEqual(Sequence.open(self.root, validator=self.validator).snapshot(), snapshot)
        for wire in [exact + b" ", json.dumps(dict(snapshot, shots=snapshot["shots"] + [
            {"id": "overflow", "project": PROJECT, "in_frame": 0, "out_frame": 1},
        ])).encode("utf-8")]:
            with self.subTest(length=len(wire)):
                self.manifest.write_bytes(wire)
                with self.assertRaises(ValueError):
                    Sequence.open(self.root, validator=self.validator)
                self.assertEqual(self.manifest.read_bytes(), wire)
        self.manifest.unlink()
        oversized = Sequence(8, 6, 10)
        for index in range(4096):
            oversized.add_shot(str(index), "é" * 110, 0, 1)
        self.assert_invalid_source(ValueError, "exceeds 1 MiB", sequence=oversized)

    def test_source_compatibility_and_native_rejections(self):
        graph = json.loads(self.graph.read_bytes())
        for changes, error, message in [
            ({"canvas": {"width": 7, "height": 6}}, ValueError, "canvas"),
            ({"fps": 11}, ValueError, "fps"),
            ({"version": 2}, GraphError, "unsupported graph version"),
            ({"nodes": [{"id": "lost", "parent": "absent", "order": 0}]}, GraphError, "missing parent"),
        ]:
            with self.subTest(changes=changes):
                self.graph.write_text(json.dumps(dict(graph, **changes)), encoding="utf-8")
                self.assert_invalid_source(error, message)
        self.graph.write_text(json.dumps(graph), encoding="utf-8")
        self.assert_invalid_source(FileNotFoundError, validator=self.root / "no-validator")
        sidecar = self.project / "graph-edits.json"
        sidecar.write_bytes(b'{"version":3,"nodes":[{"id":"actor","deltas":{"opacity":"bad"}}]}')
        edits = sidecar.read_bytes()
        self.assert_invalid_source(GraphError, "graph-edits.json")
        self.assertEqual(sidecar.read_bytes(), edits)
        sidecar.unlink()
        self.graph.write_bytes(b" " * (LIMIT + 1))
        self.assert_invalid_source((ValueError, GraphError), "exceeds 1 MiB")

    def test_requires_real_directories_and_regular_graph_without_symlinks(self):
        outside = self.root / "real"
        self.project.rename(outside)
        self.graph = outside / "graph.json"
        legacy = self.root / "old"
        legacy.mkdir()
        (legacy / "scene.json").write_bytes(b"old scene")
        (self.root / "not-directory").write_bytes(b"file")
        (self.root / "alias").symlink_to(self.root, target_is_directory=True)
        self.project.symlink_to(outside, target_is_directory=True)
        for path in ("missing", "old", "not-directory", "alias/real", PROJECT):
            with self.subTest(path=path):
                candidate = Sequence(8, 6, 10)
                candidate.add_shot("take", path, 0, 1)
                self.assert_invalid_source(OSError, sequence=candidate)
        self.project.unlink()
        self.project.mkdir()
        linked_graph = self.project / "graph.json"
        linked_graph.symlink_to(self.graph)
        self.assert_invalid_source(OSError)
        linked_graph.unlink()
        linked_graph.mkdir()
        self.assert_invalid_source(OSError)
        linked_graph.rmdir()
        linked_graph.write_bytes(self.graph.read_bytes())
        (self.project / "graph-edits.json").symlink_to(self.root / "missing-adjustments")
        self.assert_invalid_source(OSError)
        self.assertEqual(set(legacy.iterdir()), {legacy / "scene.json"})

    def test_end_frame_uses_native_sample_grid_not_raw_float_ceil(self):
        cases = [(0.26, 10, 3), (1.1, 100, 110), (0.33333333333333337, 3, 2), (0.001, 1, 1)]
        for duration, fps, available in cases:
            with self.subTest(duration=duration, fps=fps):
                graph = json.loads(self.graph.read_bytes())
                self.graph.write_text(json.dumps(dict(graph, duration=duration, fps=fps)), encoding="utf-8")
                native = subprocess.run([self.frames, self.project], capture_output=True)
                self.assertEqual((native.returncode, len(native.stdout), native.stderr),
                                 (0, available * 8 * 6 * 4, b""))
                good = Sequence(8, 6, fps)
                good.add_shot("last-frame", PROJECT, available - 1, available)
                good.save(self.root, validator=self.validator)
                self.assertEqual(Sequence.open(self.root, validator=self.validator).snapshot(), good.snapshot())
                self.manifest.unlink()
                bad = Sequence(8, 6, fps)
                bad.add_shot("past-end", PROJECT, available, available + 1)
                self.assert_invalid_source(ValueError, "out_frame", sequence=bad)
