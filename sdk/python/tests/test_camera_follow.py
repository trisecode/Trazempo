import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.graph import SceneGraph, rect


def follow(positions, **options):
    from trazempo.camera_follow import follow_camera

    return follow_camera(positions, **({"fps": 24, "viewport": (16, 16),
                                        "bounds": (0, 0, 64, 64)} | options))


def tracks(camera, scene):
    return {node["id"]: node.get("motion", {}) for node in camera.apply(scene).snapshot()["nodes"]}


class FollowCameraTests(unittest.TestCase):
    def test_lead_uses_direction_and_smoothing_resets_on_cut(self):
        scene = SceneGraph(16, 16, duration=6 / 24, fps=24)
        scene.group("actor")
        before = scene.to_json()
        positions = [(8, 16), (16, 16), (16, 16), (12, 16), (48, 16), (56, 16)]
        zoom = [1, 1, 1, 1, 2, 2]
        camera = follow(positions, lead=4, smoothing=0.5, cuts=[4], zoom=zoom)
        result = tracks(camera, scene)
        times = [(i / 24) / scene.duration for i in range(6)]
        curves = ["linear", "linear", "linear", "hold", "linear", "hold"]
        self.assertEqual(result["camera--focus"], {
            "x": [list(key) for key in zip(times, [-8, -14, -17, -12.5, -48, -54], curves)],
            "y": [list(key) for key in zip(times, [-16] * 6, curves)],
        })
        self.assertEqual(result["camera--lens"]["scale"], [list(key) for key in zip(times, zoom, curves)])
        self.assertEqual(result["camera--anchor"], {axis: [[0, 8, "hold"]] for axis in "xy"})
        self.assertEqual(scene.to_json(), before)
        self.assertEqual(positions, [(8, 16), (16, 16), (16, 16), (12, 16), (48, 16), (56, 16)])
        self.assertEqual(zoom, [1, 1, 1, 1, 2, 2])

    def test_zoom_reclamps_the_smoothed_focus_on_each_stage_edge(self):
        scene = SceneGraph(16, 16, duration=1, fps=24)
        camera = follow([(-12, 100), (-12, 100), (80, -5), (80, -5)],
                        smoothing=0.1, cuts=[2], zoom=[2, 1, 2, 1])
        focus = tracks(camera, scene)["camera--focus"]
        self.assertEqual([key[1] for key in focus["x"]], [-4, -8, -60, -56])
        self.assertEqual([key[1] for key in focus["y"]], [-60, -56, -4, -8])
        wide = follow([(30, 5)], bounds=(10, -10, 42, 6), zoom=1)
        self.assertEqual(tracks(wide, scene)["camera--focus"]["y"], [[0, 2, "hold"]])

    def test_exact_cut_changes_native_raster_on_the_requested_frame(self):
        scene = SceneGraph(16, 16, duration=4 / 24, fps=24)
        red = (255, 0, 0, 255)
        scene.shape("marker", rect((19, 15), (2, 2), fill=red))
        camera = follow([(16, 16)] * 2 + [(20, 16)] * 2, cuts=[2], zoom=[1, 1, 2, 2], smoothing=0.01)
        with TemporaryDirectory() as scratch:
            validator = os.environ["TRAZEMPO_GRAPH"]
            project = camera.apply(scene).save(Path(scratch) / "view", validator=validator)
            result = subprocess.run([validator, project], capture_output=True)
            self.assertEqual((result.returncode, result.stdout, result.stderr), (0, b"", b""))
            result = subprocess.run([os.environ["TRAZEMPO_GRAPH_FRAMES"], project], capture_output=True)
        self.assertEqual((result.returncode, result.stderr), (0, b""))
        expected = bytearray()
        for cx, radius in [(12, 1), (12, 1), (8, 2), (8, 2)]:
            for y in range(16):
                for x in range(16):
                    expected.extend(red if cx - radius <= x < cx + radius and 8 - radius <= y < 8 + radius
                                    else (0, 0, 0, 0))
        self.assertEqual(result.stdout, expected)

    def test_preflight(self):
        for positions in ([], [(0, 0)] * 257, [(1,)], [(True, 0)], [(float("nan"), 0)], [(10001, 0)]):
            with self.subTest(count=len(positions)), self.assertRaisesRegex(ValueError, "^positions"):
                follow(positions)
        for options, field in [
            ({"fps": True}, "fps"), ({"fps": 241}, "fps"),
            ({"viewport": (0, 16)}, "viewport"),
            ({"bounds": (64, 0, 0, 64)}, "bounds"), ({"bounds": (0, 0, float("inf"), 64)}, "bounds"),
            ({"lead": -1}, "lead"), ({"smoothing": 0}, "smoothing"), ({"smoothing": 1.1}, "smoothing"),
            ({"cuts": [0]}, "cuts"), ({"cuts": [3]}, "cuts"), ({"cuts": [True]}, "cuts"),
            ({"cuts": [1, 1]}, "cuts"), ({"cuts": [2, 1]}, "cuts"),
            ({"zoom": []}, "zoom"), ({"zoom": [1]}, "zoom"), ({"zoom": 0}, "zoom"),
            ({"zoom": [1, 0.1, 1]}, "zoom"), ({"zoom": 10001}, "zoom"),
        ]:
            with self.subTest(options=options), self.assertRaisesRegex(ValueError, "^" + field):
                follow([(20, 20)] * 3, **options)
