import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.body import body_template
from trazempo.graph import SceneGraph, Template


class BodyTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.validator = Path(os.environ["TRAZEMPO_GRAPH"])

    def assert_loads(self, project):
        result = subprocess.run([self.validator, project], capture_output=True)
        self.assertEqual((result.returncode, result.stdout, result.stderr), (0, b"", b""))

    def test_layout_uses_nested_controls_and_existing_wrist_sockets(self):
        rig = body_template(torso_offset=(3, -22), left_shoulder_offset=(-12, -13),
                            right_shoulder_offset=(16, -15), arm_lengths=(15, 12))
        self.assertIsInstance(rig, Template)
        scene = SceneGraph(160, 120, duration=2, fps=24)
        stage = scene.group("stage")
        ids = scene.instantiate(rig, "cast", parent=stage, order=3)
        parents = {"hip": None, "torso": "hip", "left_shoulder": "torso",
                   "right_shoulder": "torso", "left_arm": "left_shoulder",
                   "right_arm": "right_shoulder", "left_wrist": "left_arm",
                   "right_wrist": "right_arm"}
        self.assertEqual(ids, {name: f"cast--{name}" for name in parents})
        project = scene.save(self.root / "layout", validator=self.validator)
        nodes = {node["id"]: node for node in json.loads((project / "graph.json").read_bytes())["nodes"]}
        self.assertEqual((nodes["cast"]["parent"], nodes["cast"]["order"]), (stage, 3))
        for name, parent in parents.items():
            self.assertEqual(nodes[ids[name]]["parent"], "cast" if parent is None else ids[parent])
            self.assertNotIn("shape", nodes[ids[name]])
        for name, x, y in [("torso", 3, -22), ("left_shoulder", -12, -13),
                           ("right_shoulder", 16, -15)]:
            self.assertEqual(nodes[ids[name]]["motion"],
                             {"x": [[0, x, "hold"]], "y": [[0, y, "hold"]]})
        for side, bend in [("left", "counterclockwise"), ("right", "clockwise")]:
            arm = nodes[ids[f"{side}_arm"]]
            self.assertEqual(arm["arm"], {"shoulder": [0, 0], "lengths": [15, 12], "bend": bend})
            self.assertNotIn("max_stretch", arm)
            self.assertEqual(arm["motion"], {"y": [[0, 15, "hold"]]})
            self.assertEqual(nodes[ids[f"{side}_wrist"]]["socket"], "wrist")
        self.assert_loads(project)

    def test_instances_keep_independent_tracks_and_stable_manual_hip_edits(self):
        def build(names):
            scene = SceneGraph(160, 120, duration=2, fps=24)
            rig = body_template()
            for name in names:
                ids = scene.instantiate(rig, name)
                if name == "lead":
                    scene.set_keyframes(ids["hip"], "rotation", [(0, 0, "linear"), (1, 25, "hold")])
                    scene.set_keyframes(ids["right_arm"], "x", [(0, 12, "hold")])
            return scene

        scene = build(("lead", "echo"))
        nodes = {node["id"]: node for node in scene.snapshot()["nodes"]}
        self.assertEqual(nodes["lead--hip"]["motion"], {"rotation": [[0, 0, "linear"], [0.5, 25, "hold"]]})
        self.assertNotIn("motion", nodes["echo--hip"])
        self.assertEqual(nodes["lead--right_arm"]["motion"]["x"], [[0, 12, "hold"]])
        self.assertNotIn("x", nodes["echo--right_arm"]["motion"])
        edits = [{"id": "lead--hip", "deltas": {"x": [[0.5, 6, "hold"]]}}]
        original = scene.save(self.root / "original", validator=self.validator, edits=edits)
        regenerated = build(("echo", "lead")).save(self.root / "regenerated", validator=self.validator,
                                                    edits_from=original)
        self.assertEqual((original / "graph.json").read_text(), scene.to_json())
        self.assertEqual((regenerated / "graph.json").read_text(), scene.to_json())
        sidecar = (original / "graph-edits.json").read_bytes()
        self.assertEqual(json.loads(sidecar), {"version": 3, "nodes": edits})
        self.assertEqual((regenerated / "graph-edits.json").read_bytes(), sidecar)
        self.assert_loads(regenerated)
