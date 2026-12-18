import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.camera import Camera2D
from trazempo.graph import SceneGraph, rect


def parallax(scene, camera, specs, **options):
    from trazempo.camera_layers import ParallaxLayer, apply_parallax

    return apply_parallax(scene, camera, layers=[ParallaxLayer(*spec) for spec in specs],
                          **({"reference_center": (32, 32)} | options))


class CameraLayerTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.work = Path(scratch.name)

    def render(self, scene, name):
        validator = os.environ["TRAZEMPO_GRAPH"]
        project = scene.save(self.work / name, validator=validator)
        result = subprocess.run([validator, project], capture_output=True)
        self.assertEqual((result.returncode, result.stdout, result.stderr), (0, b"", b""))
        result = subprocess.run([os.environ["TRAZEMPO_GRAPH_FRAMES"], project], capture_output=True)
        self.assertEqual((result.returncode, result.stderr), (0, b""))
        return result.stdout

    def test_native_relative_motion_shares_zoom_and_roll_but_hud_is_fixed(self):
        scene = SceneGraph(64, 64, duration=3, fps=1)
        scene.group("court")
        colors = [(255, 0, 0, 255), (0, 255, 0, 255), (0, 0, 255, 255), (255, 255, 0, 255)]
        for i, (name, cx, cy) in enumerate([("far", 24, 24), ("action", 32, 32), ("near", 44, 40), ("hud", 4, 4)]):
            scene.shape(name, rect((cx - 1, cy - 1), (2, 2), fill=colors[i]),
                        parent="court" if name in ("far", "near") else None, order=i)
        camera = Camera2D(screen_anchor=[(0, (32, 32), "hold")],
                          focus=[(0, (32, 32), "hold"), (1, (36, 34), "linear"), (2, (40, 36), "hold")],
                          zoom=[(0, 1, "hold"), (2, 2, "hold")], angle=[(0, 0, "hold"), (2, 90, "hold")])
        before = scene.to_json()
        view = parallax(scene, camera, [("distance", ["far"], 0.5), ("foreground", ["near"], 1.5)],
                        hud=["hud"], camera_id="shot")
        expected = bytearray()
        for markers in [((24, 24, 1), (32, 32, 1), (44, 40, 1)), ((22, 23, 1), (28, 30, 1), (38, 37, 1)),
                        ((12, 56, 2), (24, 48, 2), (36, 32, 2))]:
            for y in range(64):
                for x in range(64):
                    color = next((color for (cx, cy, r), color in zip(markers + ((4, 4, 1),), colors)
                                  if cx - r <= x < cx + r and cy - r <= y < cy + r), (0, 0, 0, 0))
                    expected.extend(color)
        self.assertEqual(self.render(view, "layers"), expected)
        self.assertEqual(scene.to_json(), before)
        expected_camera = camera.apply(scene, camera_id="shot", roots=["court", "action"]).snapshot()
        snapshot = {node["id"]: node for node in view.snapshot()["nodes"]}
        for group in (node for node in expected_camera["nodes"] if node["id"].startswith("shot--")):
            self.assertEqual(snapshot[group["id"]], group)
        self.assertEqual(snapshot["action"]["parent"], "shot--focus")
        self.assertIsNone(snapshot["hud"]["parent"])

    def test_neutral_preserves_draw_order_at_ties_and_ratio_one_has_no_offset(self):
        scene = SceneGraph(64, 64, duration=1, fps=1)
        scene.group("court")
        for i, name in enumerate("abcdef"):
            scene.shape(name, rect((i, i), (10, 10), fill=(220, 30 * i, 100, 128)), parent="court")
        for i, name in enumerate(("overlay-start", "overlay-top")):
            scene.shape(name, rect((1, 1), (10, 10), fill=(220, 210, 30, 128)), order=2 * i - 1)
        camera = Camera2D(focus=[(0, (32, 32), "hold")], screen_anchor=[(0, (32, 32), "hold")])
        view = parallax(scene, camera, [("z-far", ["c", "b"], 0.4), ("a-near", ["e", "f"], 1)],
                        hud=["overlay-start", "overlay-top"])
        self.assertEqual(self.render(scene, "plain"), self.render(view, "neutral"))
        near = next(node for node in view.snapshot()["nodes"] if node["id"] == "a-near")
        self.assertNotIn("motion", near)

    def test_preflight_rejects_invalid_layers_without_changing_source(self):
        scene = SceneGraph(64, 64, duration=1, fps=1)
        for name, parent in [("court", None), ("a", "court"), ("b", "court"), ("c", "court"),
                             ("deep", "a"), ("hud", None), ("label", "hud")]:
            scene.group(name, parent=parent)
        scene.group("moving", parent="b")
        scene.set_keyframes("b", "rotation", [(0, 25, "hold")])
        scene.arm("arm", shoulder=(0, 0), lengths=(3, 3), bend="clockwise", parent="c")
        scene.group("hand", parent="arm")
        scene.set_socket("hand", "wrist")
        before = scene.to_json()
        for specs, options, message in [
            ([("layer", ["missing"], 0.5)], {}, "world nodes"),
            ([("layer", ["label"], 0.5)], {"hud": ["hud"]}, "world nodes"),
            ([("layer", ["a", "c"], 0.5)], {}, "contiguous siblings"),
            ([("layer", ["b", "deep"], 0.5)], {}, "contiguous siblings"),
            ([("layer", ["a", "a"], 0.5)], {}, "unique"),
            ([("u", ["a"], 0.5), ("v", ["deep"], 1.5)], {}, "nested"),
            ([("u", ["a"], 0.5), ("v", ["a"], 1.5)], {}, "unique"),
            ([("camera--focus", ["a"], 0.5)], {}, "duplicate node id"),
            ([("a", ["a"], 0.5)], {}, "duplicate node id"),
            ([("u", ["hand"], 0.5)], {}, "parent-dependent"),
            ([("u", ["moving"], 0.5)], {}, "untransformed ancestors"),
            ([("u", ["a"], True)], {}, "ratio"),
            ([("u", ["a"], 10000)], {}, "offset"),
            ([], {"hud": ["label"]}, "hud"),
            ([], {"reference_center": (0, float("inf"))}, "reference_center"),
        ]:
            with self.subTest(specs=specs, options=options), self.assertRaisesRegex(ValueError, message):
                try:
                    parallax(scene, Camera2D(), specs, **options)
                finally:
                    self.assertEqual(scene.to_json(), before)
