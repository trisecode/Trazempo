import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import warnings

from trazempo.graph import GraphEditWarning, GraphError, SceneGraph


SIDECAR = "graph-edits.json"
EDITS = [{"id": "hand", "deltas": {"x": [[0, 0, "linear"], [0.5, 6, "hold"]]}}]
ORPHAN = "graph edit targets missing node 'hand'"


class GraphEditTests(unittest.TestCase):
    def setUp(self):
        self.validator = Path(os.environ["TRAZEMPO_GRAPH"])
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)

    def scene(self, duration, hand_order=None):
        scene = SceneGraph(32, 32, duration=duration, fps=24)
        scene.group("body", order=1)
        if hand_order is not None:
            scene.group("hand", order=hand_order)
            scene.set_keyframes("hand", "x", [(0, duration, "hold")])
        return scene

    def validate(self, project, outcome):
        result = subprocess.run([self.validator, project], capture_output=True)
        self.assertEqual((result.returncode, result.stdout, result.stderr), outcome)

    def test_manual_edits_carry_unchanged_through_regeneration_and_recovery(self):
        scene = self.scene(4, hand_order=0)
        original = scene.save(self.root / "original", validator=self.validator, edits=EDITS)
        sidecar = original / SIDECAR
        self.assertEqual(json.loads(sidecar.read_bytes()), {"version": 3, "nodes": EDITS})
        # A hand-authored file may have formatting the SDK must not erase.
        raw = b" \n" + sidecar.read_bytes()
        sidecar.write_bytes(raw)
        self.validate(original, (0, b"", b""))
        regenerated = self.scene(8, hand_order=2)
        reordered = regenerated.save(self.root / "reordered", validator=self.validator,
                                     edits_from=original)
        self.assertEqual((reordered / "graph.json").read_text(), regenerated.to_json())
        self.validate(reordered, (0, b"", b""))
        with self.assertWarnsRegex(GraphEditWarning, "^" + ORPHAN + "$"):
            missing = self.scene(8).save(self.root / "missing", validator=self.validator,
                                         edits_from=reordered)
        self.validate(missing, (0, b"", f"warning: {ORPHAN}\n".encode()))
        restored = regenerated.save(self.root / "restored", validator=self.validator,
                                    edits_from=missing)
        self.validate(restored, (0, b"", b""))
        for project in (original, reordered, missing, restored):
            self.assertEqual((project / SIDECAR).read_bytes(), raw)

    def test_validator_only_warns_once_per_missing_id_in_id_order(self):
        project = self.scene(4).save(self.root / "project", validator=self.validator)
        path = project / SIDECAR
        edits = json.dumps({"version": 3, "nodes": [
            {"id": "z", "deltas": {"x": [[0, 1, "hold"]], "y": [[0, 1, "hold"]]}},
            {"id": "a", "deltas": {"opacity": [[0, -1, "hold"]]}},
        ]}).encode()
        path.write_bytes(edits)
        self.validate(project, (0, b"", b"warning: graph edit targets missing node 'a'\n"
                                         b"warning: graph edit targets missing node 'z'\n"))
        self.assertEqual(path.read_bytes(), edits)

    def test_invalid_or_conflicting_inputs_never_publish_or_replace(self):
        scene = self.scene(4, hand_order=0)
        source = scene.save(self.root / "source", validator=self.validator, edits=EDITS)
        before = {p.name: p.read_bytes() for p in source.iterdir()}
        target = self.root / "new"
        invalid = [{"id": "gone", "deltas": {"rotation": [[0, 3601, "hold"]]}}]
        with self.assertRaisesRegex(GraphError, "^error: node 'gone' edit delta 'rotation' exceeds supported limits$"):
            scene.save(target, validator=self.validator, edits=invalid)
        with self.assertRaisesRegex(ValueError, "^pass edits or edits_from, not both$"):
            scene.save(target, validator=self.validator, edits=[], edits_from=source)
        for dst in (source, self.root / "link"):
            if dst != source:
                dst.symlink_to(source, target_is_directory=True)
            with self.assertRaises(FileExistsError):
                scene.save(dst, validator=self.validator, edits_from=source)
        with warnings.catch_warnings():
            warnings.simplefilter("error")
            with self.assertRaisesRegex(GraphEditWarning, ORPHAN):
                self.scene(8).save(target, validator=self.validator, edits_from=source)
        self.assertEqual(set(self.root.iterdir()), {source, self.root / "link"})
        self.assertEqual({p.name: p.read_bytes() for p in source.iterdir()}, before)
        self.assertEqual(scene.to_json().encode(), before["graph.json"])
        self.assertTrue((self.root / "link").is_symlink())
        raw = json.dumps({"version": 3, "nodes": invalid}).encode()
        (source / SIDECAR).write_bytes(raw)
        self.validate(source, (1, b"", b"error: node 'gone' edit delta 'rotation' exceeds supported limits\n"))
        with self.assertRaises(GraphError):
            scene.save(target, validator=self.validator, edits_from=source)
        self.assertFalse(target.exists())
        self.assertEqual((source / SIDECAR).read_bytes(), raw)

    def test_save_ignores_non_orphan_validator_diagnostics(self):
        scene = self.scene(4, hand_order=0)
        unrelated = b"warning: unrelated validator warning\n"
        orphan = f"warning: {ORPHAN}".encode()
        for name, edits, stderr in (
            ("plain", None, unrelated),
            ("plain-orphan", None, orphan + b"\n"),
            ("sidecar", EDITS, unrelated),
            ("sidecar-near-match", EDITS, orphan + b" (not an orphan)\n"),
        ):
            with self.subTest(name=name), warnings.catch_warnings():
                warnings.simplefilter("error")
                result = subprocess.CompletedProcess([], 0, b"", stderr)
                with patch("trazempo.graph.subprocess.run", return_value=result):
                    project = scene.save(self.root / name, validator=self.validator, edits=edits)
                self.assertEqual((project / "graph.json").read_bytes(), scene.to_json().encode())
                self.assertEqual((project / SIDECAR).exists(), edits is not None)

    def test_source_without_sidecar_preserves_plain_save(self):
        scene = self.scene(4)
        original = scene.save(self.root / "original", validator=self.validator)
        carried = scene.save(self.root / "carried", validator=self.validator, edits_from=original)
        self.validate(carried, (0, b"", b""))
        self.assertEqual({p.name: p.read_bytes() for p in carried.iterdir()},
                         {"graph.json": (original / "graph.json").read_bytes()})
        (original / SIDECAR).symlink_to(self.root / "missing")
        with self.assertRaises(FileNotFoundError):
            scene.save(self.root / "dangling", validator=self.validator, edits_from=original)
        self.assertEqual(set(self.root.iterdir()), {original, carried})
