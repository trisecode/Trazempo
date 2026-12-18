from hashlib import sha256
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.body import body_template
from trazempo.graph import GraphError, SceneGraph, rect


class LegTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.validator = Path(os.environ["TRAZEMPO_GRAPH"])

    def assert_validates(self, project, expected=(0, b"", b"")):
        result = subprocess.run([self.validator, project], capture_output=True)
        self.assertEqual((result.returncode, result.stdout, result.stderr), expected)

    def test_body_instances_keep_their_own_targets_and_hip_edits(self):
        def build(order):
            rig = body_template(leg_lengths=(35, 30), left_leg_offset=(-12, 2),
                                right_leg_offset=(9, -1))
            scene = SceneGraph(160, 120, duration=2, fps=24)
            for name in order:
                ids = scene.instantiate(rig, name)
                for part in ("hip", "left_leg", "left_ankle", "right_leg", "right_ankle"):
                    self.assertEqual(ids[part], f"{name}--{part}")
                if name == "lead":
                    scene.set_leg_targets(ids["left_leg"], iter([
                        (0, (-12, 55), "linear"), (1, (16, 45), "hold")]))
            return scene

        scene = build(("lead", "echo"))
        nodes = {node["id"]: node for node in scene.snapshot()["nodes"]}
        for name in ("lead", "echo"):
            for side, x, y, bend in (("left", -12, 2, "counterclockwise"),
                                    ("right", 9, -1, "clockwise")):
                controller = f"{name}--{side}_leg"
                leg = nodes[controller]
                self.assertEqual(leg["parent"], f"{name}--hip")
                self.assertIs(leg["parent_space_target"], True)
                self.assertNotIn("max_stretch", leg)
                self.assertEqual(leg["arm"], {"shoulder": [x, y], "lengths": [35, 30], "bend": bend})
                ankle = nodes[f"{name}--{side}_ankle"]
                self.assertEqual((ankle["parent"], ankle["socket"]), (controller, "wrist"))
                motion = ({"x": [[0, -12, "linear"], [0.5, 16, "hold"]],
                           "y": [[0, 55, "linear"], [0.5, 45, "hold"]]}
                          if controller == "lead--left_leg" else
                          {"x": [[0, x, "hold"]], "y": [[0, y + 35, "hold"]]})
                self.assertEqual(leg["motion"], motion)

        edits = [{"id": "lead--hip", "deltas": {"x": [[0.5, 6, "hold"]],
                                               "rotation": [[0, 15, "hold"]]}}]
        original = scene.save(self.root / "original", validator=self.validator, edits=edits)
        carried = build(("echo", "lead")).save(self.root / "carried", validator=self.validator,
                                               edits_from=original)
        for project in (original, carried):
            self.assertEqual((project / "graph.json").read_bytes(), scene.to_json().encode())
            self.assertEqual((project / "graph-edits.json").read_bytes(),
                             (original / "graph-edits.json").read_bytes())
            self.assert_validates(project)

    def test_standalone_leg_reuses_graph_validation_and_preserves_state_on_rejection(self):
        scene = SceneGraph(160, 120, duration=1, fps=24)
        hip = scene.group("hip")
        arm = scene.arm("arm", shoulder=(0, 0), lengths=(8, 8), bend="clockwise")
        leg = scene.leg("leg", parent=hip, hip_offset=(2, 3), lengths=(8, 9),
                        bend="clockwise", order=2)
        self.assertEqual(leg, "leg")
        scene.set_leg_targets(leg, [(0, (2, 12), "hold")])
        before = scene.to_json()
        with self.assertRaisesRegex(ValueError, "^node 'arm' is not a leg$"):
            scene.set_leg_targets(arm, [(0, (2, 12), "hold")])
        with self.assertRaisesRegex(ValueError, "^duplicate node id 'leg'$"):
            scene.leg(leg, parent=arm, hip_offset=(2, 3), lengths=(8, 9), bend="clockwise")
        self.assertEqual(scene.to_json(), before)
        original = scene.save(self.root / "original", validator=self.validator)
        self.assert_validates(original)
        self.assertEqual(next(node for node in scene.snapshot()["nodes"] if node["id"] == leg)["order"], 2)

        scene.leg("bad", parent=arm, hip_offset=(2, 3), lengths=(8, 9), bend="clockwise")
        invalid = scene.to_json()
        message = "error: node 'bad' parent_space_target requires a non-arm, non-socket parent"
        with self.assertRaises(GraphError) as error:
            scene.save(self.root / "rejected", validator=self.validator)
        self.assertEqual(str(error.exception), message)
        self.assertEqual(set(self.root.iterdir()), {original})
        self.assertEqual(scene.to_json(), invalid)
        self.assertEqual((original / "graph.json").read_bytes(), before.encode())
        raw = self.root / "raw"
        raw.mkdir()
        (raw / "graph.json").write_bytes(invalid.encode())
        self.assert_validates(raw, (1, b"", (message + "\n").encode()))
        self.assertEqual((raw / "graph.json").read_bytes(), invalid.encode())

    def test_legacy_body_and_arm_bytes_stay_identical(self):
        scene = SceneGraph(160, 120, duration=2, fps=24)
        scene.instantiate(body_template(), "actor")
        scene.arm("other", shoulder=(2, 3), lengths=(3, 7), bend="clockwise", max_stretch=2.5)
        self.assertEqual(sha256(scene.to_json().encode()).hexdigest(),
                         "b9e8263f3dc5588e72a01d2ce2bc2b0af32f082893bab469aa3142bca5ee2b35")

    @unittest.skipUnless(os.environ.get("TRAZEMPO_GRAPH_FRAMES"), "set TRAZEMPO_GRAPH_FRAMES for offscreen raster checks")
    def test_raster_step_holds_the_planted_foot_through_hip_motion_and_edits(self):
        rig = body_template(leg_lengths=(65, 60), left_leg_offset=(-14, 0), right_leg_offset=(14, 0))
        markers = {"hip": (37, 157, 85, 255), "left_ankle": (26, 130, 210, 255),
                   "right_ankle": (222, 64, 81, 255)}
        for part, color in markers.items():
            rig.shape(f"{part}_marker", rect((-4, -4), (8, 8), fill=color), parent=part)
        scene = SceneGraph(1920, 1080, duration=1, fps=24)
        ids = scene.instantiate(rig, "lead")
        for channel, value in (("x", 960), ("y", 540)):
            scene.set_keyframes("lead", channel, [(0, value, "hold")])
        scene.set_keyframes(ids["hip"], "x", [(0, -12, "linear"), (0.75, 20, "hold")])
        scene.set_keyframes(ids["hip"], "rotation", [(0, -8, "linear"), (0.75, 12, "hold")])
        scene.set_leg_targets(ids["left_leg"], [(0, (-35, 105), "hold")])
        scene.set_leg_targets(ids["right_leg"], [(0, (34, 105), "hold"),
                                                (5 / 24, (34, 105), "linear"),
                                                (11 / 24, (58, 75), "linear"),
                                                (17 / 24, (80, 105), "hold")])
        edits = [{"id": ids["hip"], "deltas": {"x": [[0, 15, "hold"]],
                                             "rotation": [[0, 8, "hold"]],
                                             "scale": [[0, 0.1, "hold"]]}}]
        original = scene.save(self.root / "step", validator=self.validator)
        edited = scene.save(self.root / "edited", validator=self.validator, edits=edits)

        def measure(project):
            self.assert_validates(project)
            rgba = self.root / f"{project.name}.rgba"
            with rgba.open("wb") as output:
                result = subprocess.run([os.environ["TRAZEMPO_GRAPH_FRAMES"], project],
                                        stdout=output, stderr=subprocess.PIPE, timeout=30)
            self.assertEqual((result.returncode, result.stderr), (0, b""))
            frame_size = 1920 * 1080 * 4
            self.assertEqual(rgba.stat().st_size, 24 * frame_size)
            with rgba.open("rb") as frames:
                return [{part: self.marker_center(frame, color) for part, color in markers.items()}
                        for frame in iter(lambda: frames.read(frame_size), b"")]

        plain, modified = measure(original), measure(edited)
        for frames in (plain, modified):
            self.assertGreater(frames[-1]["hip"][0] - frames[0]["hip"][0], 30)
            for index, points in enumerate(frames):
                self.assertEqual(points["left_ankle"], (925, 645), f"plant drift at frame {index}")
                if index <= 5:
                    self.assertEqual(points["right_ankle"], (994, 645))
                elif index >= 17:
                    self.assertEqual(points["right_ankle"], (1040, 645))
                else:
                    self.assertLess(points["right_ankle"][1], 645)
            self.assertEqual(frames[11]["right_ankle"], (1018, 615))
        self.assertGreater(modified[0]["hip"][0] - plain[0]["hip"][0], 14)

    def marker_center(self, frame, color):
        token = bytes(color)
        first, last = frame.find(token), frame.rfind(token)
        self.assertGreaterEqual(first, 0)
        self.assertEqual((first % 4, last % 4), (0, 0))
        y0, x0 = divmod(first // 4, 1920)
        y1, x1 = divmod(last // 4, 1920)
        return ((x0 + x1 + 1) / 2, (y0 + y1 + 1) / 2)
