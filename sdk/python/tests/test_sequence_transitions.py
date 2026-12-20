import json
import os
from pathlib import Path
import tempfile
import unittest

from trazempo.graph import SceneGraph
from trazempo.sequence import Sequence


PROJECT = "café"


def shot(id, start, end, **options):
    return {"id": id, "project": PROJECT, "in_frame": start, "out_frame": end, **options}


class SequenceTransitionTests(unittest.TestCase):
    def setUp(self):
        self.validator = Path(os.environ["TRAZEMPO_GRAPH"])
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.manifest = self.root / "sequence.json"
        graph = SceneGraph(8, 6, duration=1.0, fps=10)
        graph.group("actor")
        self.graph = graph.save(self.root / PROJECT, validator=self.validator) / "graph.json"
        self.source_bytes = self.graph.read_bytes()
        self.sequence = Sequence(8, 6, 10)

    def assert_rejected_manifest(self, wire):
        self.manifest.write_bytes(wire)
        with self.assertRaises(ValueError):
            Sequence.open(self.root, validator=self.validator)
        self.assertEqual(self.manifest.read_bytes(), wire)
        self.assertEqual(self.graph.read_bytes(), self.source_bytes)

    def assert_rejected_shot(self, earlier_shots, rejected, expected_count):
        sequence = Sequence(8, 6, 10)
        for item in earlier_shots:
            sequence.add_shot(**item)
        before = sequence.snapshot()
        with self.assertRaises(ValueError):
            sequence.add_shot(**rejected)
        self.assertEqual(sequence.snapshot(), before)
        self.assertEqual(sequence.frame_count, expected_count)
        self.assertEqual(self.graph.read_bytes(), self.source_bytes)
        # A rejected append must not reserve the ID.
        sequence.add_shot(rejected["id"], PROJECT, 0, 1)
        self.assertEqual(sequence.frame_count, expected_count + 1)
        self.assert_rejected_manifest(json.dumps(dict(before, shots=before["shots"] + [rejected])).encode())

    def test_hard_cuts_keep_v1_bytes_and_count_all_trimmed_frames(self):
        self.assertEqual(self.sequence.frame_count, 0)
        self.sequence.add_shot("a", PROJECT, 2, 6)
        self.sequence.add_shot("b", PROJECT, 3, 4, transition=None)
        self.assertEqual(self.sequence.frame_count, 5)
        self.assertEqual(self.sequence.save(self.root, validator=self.validator), self.root)
        expected = ('{"version":1,"canvas":{"width":8,"height":6},"fps":10,"shots":['
                    '{"id":"a","project":"café","in_frame":2,"out_frame":6},'
                    '{"id":"b","project":"café","in_frame":3,"out_frame":4}]}\n').encode("utf-8")
        self.assertEqual(self.manifest.read_bytes(), expected)
        reopened = Sequence.open(self.root, validator=self.validator)
        self.assertEqual(reopened.snapshot(), self.sequence.snapshot())
        self.assertEqual(reopened.frame_count, 5)
        self.assertEqual(self.manifest.read_bytes(), expected)
        self.assertEqual(self.graph.read_bytes(), self.source_bytes)

    def test_round_trip_counts_each_overlap_once_and_allows_exact_trim_fit(self):
        shots = [shot("a", 2, 6),
                 shot("b", 1, 8, transition={"kind": "dissolve", "frames": 4}),
                 shot("c", 5, 8, transition={"kind": "fade_black", "frames": 3})]
        for item, expected_count in zip(shots, (4, 7, 7)):
            self.sequence.add_shot(**item)
            self.assertEqual(self.sequence.frame_count, expected_count)
        expected = {"version": 1, "canvas": {"width": 8, "height": 6}, "fps": 10, "shots": shots}
        self.sequence.save(self.root, validator=self.validator)
        wire = self.manifest.read_bytes()
        self.assertEqual(json.loads(wire), expected)
        reopened = Sequence.open(self.root, validator=self.validator)
        self.assertEqual(reopened.snapshot(), expected)
        self.assertEqual(reopened.frame_count, 7)
        self.assertEqual(self.manifest.read_bytes(), wire)
        self.assertEqual(self.graph.read_bytes(), self.source_bytes)

    def test_transition_argument_and_snapshot_are_detached(self):
        self.sequence.add_shot("a", PROJECT, 0, 5)
        with self.assertRaises(TypeError):
            self.sequence.add_shot("b", PROJECT, 1, 5, {"kind": "dissolve", "frames": 3})
        self.assertEqual(self.sequence.snapshot()["shots"], [shot("a", 0, 5)])
        self.assertEqual(self.sequence.frame_count, 5)
        transition = {"kind": "dissolve", "frames": 3}
        self.sequence.add_shot("b", PROJECT, 1, 5, transition=transition)
        transition["frames"] = 100
        self.sequence.snapshot()["shots"][1]["transition"]["kind"] = "fade_black"
        self.assertEqual(self.sequence.snapshot()["shots"], [
            shot("a", 0, 5), shot("b", 1, 5, transition={"kind": "dissolve", "frames": 3}),
        ])
        self.assertEqual(self.sequence.frame_count, 6)

    def test_rejects_invalid_transition_schema_and_frame_values(self):
        cases = [[], "dissolve", True, {}, {"kind": "dissolve"}, {"frames": 3},
                 {"kind": "dissolve", "frames": 3, "extra": 0}]
        cases += [{"kind": kind, "frames": 3} for kind in ("cut", "Dissolve", 3, ["dissolve"])]
        cases += [{"kind": "dissolve", "frames": frames} for frames in (True, 3.0, "3", 0, -3, 2)]
        cases.append({"kind": "fade_black", "frames": 4})
        for transition in cases:
            with self.subTest(transition=transition):
                self.assert_rejected_shot([shot("a", 0, 8)], shot("b", 0, 8, transition=transition), 8)

    def test_rejects_first_transition_and_overlaps_larger_than_either_trim(self):
        overlap = {"kind": "dissolve", "frames": 3}
        cases = [([], shot("a", 0, 8, transition=overlap), 0),
                 ([shot("a", 6, 8)], shot("b", 1, 6, transition=overlap), 2),
                 ([shot("a", 1, 6)], shot("b", 6, 8, transition=overlap), 5),
                 ([shot("a", 1, 6), shot("b", 1, 6, transition=overlap)],
                  shot("c", 0, 8, transition=overlap), 7)]
        for earlier, rejected, count in cases:
            with self.subTest(earlier=earlier, rejected=rejected):
                self.assert_rejected_shot(earlier, rejected, count)

    def test_manifest_rejects_explicit_null_and_duplicate_transition_fields(self):
        document = dict(self.sequence.snapshot(), shots=[shot("a", 0, 5), shot("b", 0, 5, transition=None)])
        wire = json.dumps(document).encode()
        for value in (b'null', b'{"kind":"dissolve","kind":"fade_black","frames":3}',
                      b'{"kind":"dissolve","frames":3,"frames":3}',
                      b'{"kind":"dissolve","frames":3}, "transition": {"kind":"dissolve","frames":3}'):
            with self.subTest(value=value):
                self.assert_rejected_manifest(wire.replace(b'null', value))
