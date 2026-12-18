import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.graph import SceneGraph, rect


def camera(**tracks):
    from trazempo.camera import Camera2D

    return Camera2D(**tracks)


class CameraTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.validator = Path(os.environ["TRAZEMPO_GRAPH"])

    def render(self, scene, name):
        project = scene.save(self.root / name, validator=self.validator)
        validated = subprocess.run([self.validator, project], capture_output=True)
        self.assertEqual((validated.returncode, validated.stdout, validated.stderr), (0, b"", b""))
        rendered = subprocess.run([os.environ["TRAZEMPO_GRAPH_FRAMES"], project], capture_output=True)
        self.assertEqual((rendered.returncode, rendered.stderr), (0, b""))
        return rendered.stdout

    def test_native_projection_samples_all_tracks_in_seconds(self):
        scene = SceneGraph(64, 64, duration=4, fps=1)
        red, green = (255, 0, 0, 255), (0, 255, 0, 255)
        scene.group("world")
        scene.shape("marker", rect((-1, -1), (2, 2), fill=red), parent="world")
        scene.set_keyframes("world", "x", [(0, 10, "hold")])
        scene.set_keyframes("world", "y", [(0, 8, "hold")])
        scene.shape("hud", rect((2, 3), (2, 2), fill=green), order=1)
        view = camera(screen_anchor=[(0, (18, 18), "linear"), (2, (42, 38), "hold")],
                      focus=[(0, (2, 1), "hold"), (1, (6, 4), "linear"), (3, (10, 8), "hold")],
                      zoom=[(0, 1, "linear"), (2, 3, "hold")],
                      angle=[(0, 0, "linear"), (2, 180, "hold")]).apply(scene, roots=["world"])
        expected = bytearray()
        for cx, cy, radius in [(26, 25, 1), (38, 20, 2), (36, 32, 3), (42, 38, 3)]:
            for y in range(64):
                for x in range(64):
                    color = (0, 0, 0, 0)
                    if cx - radius <= x < cx + radius and cy - radius <= y < cy + radius:
                        color = red
                    if 2 <= x < 4 and 3 <= y < 5:
                        color = green
                    expected.extend(color)
        self.assertEqual(self.render(view, "animated"), expected)

    def test_editable_groups_keep_source_ids_tracks_and_sidecar(self):
        scene = SceneGraph(16, 16, duration=4, fps=1)
        scene.group("world", order=-4)
        scene.group("child", parent="world", pivot=(1, 2))
        scene.set_keyframes("child", "rotation", [(1, 45, "hold")])
        before = scene.snapshot()
        curve = {"bezier": [0.25, -0.1, 0.75, 1.2]}
        focus = [(1, (3, 4), curve), (4, (5, 6), "hold")]
        rig = camera(focus=focus, angle=[(0, 90, "hold")])
        curve["bezier"][0] = 9
        view = rig.apply(scene, camera_id="shot")
        nodes = {node["id"]: node for node in view.snapshot()["nodes"]}
        self.assertEqual(nodes, {
            "shot--anchor": {"id": "shot--anchor", "parent": None, "order": -4},
            "shot--lens": {"id": "shot--lens", "parent": "shot--anchor", "order": 0,
                           "motion": {"rotation": [[0, -90, "hold"]]}},
            "shot--focus": {"id": "shot--focus", "parent": "shot--lens", "order": 0,
                            "motion": {channel: [[0.25, start, {"bezier": [0.25, -0.1, 0.75, 1.2]}],
                                                  [1, end, "hold"]]
                                       for channel, start, end in [("x", -3, -5), ("y", -4, -6)]}},
            "world": {"id": "world", "parent": "shot--focus", "order": -4},
            "child": before["nodes"][0],
        })
        edits = [{"id": "child", "deltas": {"y": [[0, 3, "hold"]]}}]
        source = scene.save(self.root / "source", validator=self.validator, edits=edits)
        saved = view.save(self.root / "view", validator=self.validator, edits_from=source)
        self.assertEqual((saved / "graph-edits.json").read_bytes(), (source / "graph-edits.json").read_bytes())
        view.set_keyframes("child", "x", [(0, 3, "hold")])
        self.assertEqual(scene.snapshot(), before)
        self.assertEqual((source / "graph.json").read_text(), scene.to_json())

    def test_neutral_keeps_painter_order_with_all_or_selected_roots(self):
        scene = SceneGraph(16, 16, duration=1, fps=1)
        for i, name in enumerate(("back", "drawing", "prop", "top")):
            scene.shape(name, rect((i, i), (10, 10), fill=(128, i * 60, 0, 160)))
        plain = self.render(scene, "plain")
        for name, roots in [("all", None), ("selected", ["prop", "drawing"])]:
            with self.subTest(name=name):
                neutral = camera().apply(scene, camera_id="zz", roots=roots)
                self.assertEqual(self.render(neutral, name), plain)

    def test_preflight_rejects_invalid_selection_and_namespace(self):
        scene = SceneGraph(16, 16, duration=4, fps=1)
        for name in ("a", "b", "c", "occupied--focus"):
            scene.group(name)
        scene.group("child", parent="a")
        before = scene.to_json()
        for options, message in [
            ({"roots": ["a", "c"]}, "selected roots must be contiguous in draw order"),
            ({"roots": ["a", "a"]}, "roots must be distinct scene root IDs"),
            ({"roots": ["child"]}, "roots must be distinct scene root IDs"),
            ({"roots": ["missing"]}, "roots must be distinct scene root IDs"),
            ({"roots": "a"}, "roots must be distinct scene root IDs"),
            ({"roots": []}, "roots must be distinct scene root IDs"),
            ({"camera_id": "occupied"}, "duplicate node id 'occupied--focus'"),
            ({"camera_id": "x" * 57}, "camera_id must match"),
            ({"camera_id": "not valid"}, "camera_id must match"),
        ]:
            with self.subTest(options=options), self.assertRaisesRegex(ValueError, message):
                try:
                    camera().apply(scene, **options)
                finally:
                    self.assertEqual(scene.to_json(), before)

    def test_preflight_rejects_invalid_tracks_without_changing_scene(self):
        scene = SceneGraph(16, 16, duration=4, fps=1)
        scene.group("world")
        before = scene.to_json()
        for track, keys in [
            ("zoom", []), ("zoom", [(0, 1, "hold")] * 257),
            ("zoom", [(0, 0, "hold")]), ("zoom", [(0, 10001, "hold")]),
            ("zoom", [(0, True, "hold")]), ("zoom", [(0, float("nan"), "hold")]),
            ("angle", [(0, 3601, "hold")]),
            ("focus", [(0, (1, 2, 3), "hold")]),
            ("focus", [(0, (1, float("inf")), "hold")]),
            ("screen_anchor", [(0, (-10001, 0), "hold")]),
            ("angle", [(0, 0, "bogus")]), ("angle", [(0, 0, {"bezier": [0, 0, 1.1, 1]})]),
            ("angle", [(0, 0, {"bezier": [0, 0, 1, 11]})]),
            ("angle", [(0, 0)]), ("angle", [(False, 0, "hold")]),
            ("angle", [(-1, 0, "hold")]), ("angle", [(4.01, 0, "hold")]),
            ("angle", [(1, 0, "hold"), (1, 90, "hold")]),
            ("angle", [(1, 0, "hold"), (0, 90, "hold")]),
            ("angle", [(0, 0, "hold"), (5e-324, 90, "hold")]),
        ]:
            with self.subTest(track=track, keys=keys), self.assertRaisesRegex(ValueError, "^" + track):
                try:
                    camera(**{track: keys}).apply(scene)
                finally:
                    self.assertEqual(scene.to_json(), before)
        self.assertEqual(self.render(camera().apply(scene), "after-rejection"), bytes(16 * 16 * 4 * 4))

    def test_preflight_node_budget_and_duration(self):
        scene = SceneGraph(16, 16, duration=1, fps=1)
        for i in range(4094):
            scene.group(f"group_{i}")
        before = scene.snapshot()
        with self.assertRaisesRegex(ValueError, "at most 4096 nodes"):
            camera().apply(scene)
        self.assertEqual(scene.snapshot(), before)
        for duration in (0, 3601, True, float("inf")):
            with self.subTest(duration=duration), self.assertRaisesRegex(ValueError, "^duration"):
                camera().apply(SceneGraph(16, 16, duration=duration, fps=1))
