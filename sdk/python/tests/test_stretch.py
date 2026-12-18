import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.graph import SceneGraph, Template


ARM = dict(shoulder=(2, 3), lengths=(3, 7), bend="clockwise")


class StretchTests(unittest.TestCase):
    def test_cap_is_optional_and_publishes_at_the_controller_level(self):
        actor = Template()
        actor.arm("elastic", **ARM, max_stretch=2.5)
        actor.arm("fixed", **ARM)
        scene = SceneGraph(32, 32, duration=1, fps=24)
        ids = scene.instantiate(actor, "actor")
        nodes = {node["id"]: node for node in scene.snapshot()["nodes"]}
        self.assertEqual(nodes[ids["elastic"]]["max_stretch"], 2.5)
        self.assertEqual(nodes[ids["elastic"]]["arm"], nodes[ids["fixed"]]["arm"])
        self.assertNotIn("max_stretch", nodes[ids["fixed"]])
        validator = os.environ["TRAZEMPO_GRAPH"]
        with TemporaryDirectory() as scratch:
            project = scene.save(Path(scratch) / "stretch", validator=validator)
            self.assertEqual((project / "graph.json").read_text(), scene.to_json())
            result = subprocess.run([validator, project], capture_output=True)
            self.assertEqual((result.returncode, result.stdout, result.stderr), (0, b"", b""))

    def test_invalid_caps_leave_the_scene_unchanged(self):
        scene = SceneGraph(32, 32, duration=1, fps=24)
        before = scene.to_json()
        for cap in (False, True, "2", [2], {}, float("nan"), float("inf"), 0.999, 8.001):
            with self.subTest(cap=cap):
                with self.assertRaisesRegex(ValueError, r"^max_stretch must be a number in \[1, 8\]$"):
                    scene.arm("arm", **ARM, max_stretch=cap)
                self.assertEqual(scene.to_json(), before)
        for cap in (None, 1, 8):
            scene.arm(str(cap), **ARM, max_stretch=cap)
        nodes = {node["id"]: node.get("max_stretch") for node in scene.snapshot()["nodes"]}
        self.assertEqual(nodes, {"None": None, "1": 1, "8": 8})
