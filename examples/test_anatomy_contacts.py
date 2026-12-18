"""Public authoring and project-export checks for the isolated contact study."""

import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from trazempo.graph import SceneGraph

ROOT = Path(__file__).resolve().parents[1]
VALIDATOR = ROOT / "target/debug/examples/validate_graph"
EXAMPLE = ROOT / "examples/anatomy_contacts.py"


class ContactAuthoringTests(unittest.TestCase):
    def test_export_and_refusal_to_replace(self):
        with TemporaryDirectory(prefix="anatomy-contacts-test-") as scratch:
            destination = Path(scratch) / "study"
            command = [sys.executable, "-B", EXAMPLE, destination, "--validator", VALIDATOR]
            run = subprocess.run(command, capture_output=True, text=True, timeout=15)
            self.assertEqual((run.returncode, run.stdout, run.stderr), (0, "Saved graph.json.\n", ""))
            graph = destination / "graph.json"
            before = graph.read_bytes()
            refused = subprocess.run(command, capture_output=True, text=True, timeout=15)
            reason = os.strerror(17)
            self.assertEqual((refused.returncode, refused.stdout, refused.stderr),
                             (1, "", f"error: [Errno 17] {reason}: '{destination}'\n"))
            self.assertEqual(graph.read_bytes(), before)
            self.assertEqual(list(destination.iterdir()), [graph])
            self.assertEqual(list(Path(scratch).iterdir()), [destination])

    def test_template_can_be_reused_and_only_bound_instance_is_animated(self):
        from anatomy_contacts import CARRY, STEP, author_contacts, contact_template

        scene = SceneGraph(960, 720, duration=5, fps=24)
        template = contact_template()
        study = scene.instantiate(template, "study")
        spare = scene.instantiate(template, "spare")
        before = {node["id"]: node for node in scene.snapshot()["nodes"]}
        author_contacts(scene, study, carry=CARRY, step=STEP)
        after = {node["id"]: node for node in scene.snapshot()["nodes"]}
        self.assertEqual(set(after), set(before))
        self.assertEqual([after[ident] for ident in spare.values()],
                         [before[ident] for ident in spare.values()])
        for control in ("hammer", "near_arm", "far_arm", "near_leg", "far_leg"):
            with self.subTest(control=control):
                self.assertNotEqual(after[study[control]], before[study[control]])


if __name__ == "__main__":
    unittest.main()
