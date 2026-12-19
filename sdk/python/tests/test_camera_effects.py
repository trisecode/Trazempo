import os
import subprocess
import tempfile
import unittest
from pathlib import Path

from trazempo.camera import Camera2D
from trazempo.graph import SceneGraph, rect
from trazempo.camera_effects import Cue, apply_effects


class EffectTest(unittest.TestCase):
    def setUp(self):
        scene = SceneGraph(480, 240, duration=1, fps=24)
        scene.shape('actor', rect((350, 70), (14, 85), fill=(180, 40, 50, 255)))
        scene.shape('hud', rect((10, 10), (20, 20), fill=(20, 30, 40, 255)), order=2)
        self.view = Camera2D().apply(scene, roots=['actor'])
        self.before = self.view.snapshot()

    def render(self, view):
        with tempfile.TemporaryDirectory() as d:
            project = view.save(Path(d)/'test', validator=os.environ['TRAZEMPO_GRAPH'])
            data = subprocess.check_output([os.environ['TRAZEMPO_GRAPH_FRAMES'], project])
        size = 480*240*4
        self.assertEqual(len(data), 24*size)
        return [data[i:i+size] for i in range(0, len(data), size)]

    def test_independent_windows_and_intensity(self):
        baseline = self.render(self.view)
        for name in ('dust', 'speed', 'shake'):
            with self.subTest(name=name):
                def make(length, strength):
                    return apply_effects(self.view, **{name: Cue(4, length, strength, (350, 160))})
                self.assertEqual(make(8, 0).snapshot(), self.before)
                full = make(8, 1)
                images = self.render(full)
                self.assertEqual([i for i in range(24) if images[i] != baseline[i]], list(range(4, 12)))
                half = self.render(make(5, 0.5))
                self.assertNotEqual(images[4], half[4])
                self.assertEqual(half[9:], baseline[9:])
                self.assertEqual([n for n in full.snapshot()['nodes'] if n['id'] in ('actor', 'hud')],
                                 [n for n in self.before['nodes'] if n['id'] in ('actor', 'hud')])
                for frame in images:
                    self.assertEqual(frame[:480*40*4], baseline[0][:480*40*4])
        self.assertEqual(self.view.snapshot(), self.before)

    def test_reject_invalid_cues_without_writes(self):
        for args in [(-1, 2, 1), (23, 2, 1), (0, 0, 1), (0, 2, float('nan'))]:
            with self.assertRaises(ValueError):
                apply_effects(self.view, shake=Cue(*args))
        self.assertEqual(self.view.snapshot(), self.before)
