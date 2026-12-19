"""Geometry and staging contracts for the v0.11 reference stage."""

import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

if __package__:
    from .objects_reference import DURATION, FLOOR, KEY_MOMENTS, build, write_reference
else:
    from objects_reference import DURATION, FLOOR, KEY_MOMENTS, build, write_reference


class ReferenceStage(unittest.TestCase):
    def test_props_and_landmarks(self):
        scene, marks = build()
        ids = {n['id'] for n in scene.snapshot()['nodes']}
        for prop in ('table', 'box', 'door', 'bench', 'box-handle-left', 'box-handle-right', 'door-handle'):
            self.assertIn(prop, ids)
        left, right = marks['box_handles']
        self.assertEqual(left[1], right[1])
        self.assertEqual((left[0] + right[0]) / 2, marks['table_top'][0])
        hinge, handle = marks['door_hinge'], marks['door_handle_rest']
        self.assertEqual(handle[0] - hinge[0], marks['door_handle_radius'])
        self.assertEqual(hinge[1] - handle[1], marks['door_handle_height'])
        self.assertLess(marks['bench_seat'][1], FLOOR)
        self.assertLess(marks['table_top'][1], FLOOR)
        times = [t for _, t in KEY_MOMENTS]
        self.assertEqual(times, sorted(times))
        self.assertLess(times[-1], DURATION)

    def test_build_is_deterministic(self):
        a, ma = build()
        b, mb = build()
        self.assertEqual(json.dumps(a.snapshot(), sort_keys=True), json.dumps(b.snapshot(), sort_keys=True))
        self.assertEqual(ma, mb)

    @unittest.skipUnless(os.environ.get('TRAZEMPO_GRAPH_FRAMES') and os.environ.get('TRAZEMPO_GRAPH'),
                         'native renderer and validator required')
    def test_props_render_at_their_landmarks(self):
        scene, marks = build(duration=1 / 24)
        with tempfile.TemporaryDirectory() as scratch:
            project = scene.save(Path(scratch) / 'project', validator=os.environ['TRAZEMPO_GRAPH'])
            frames = subprocess.run([os.environ['TRAZEMPO_GRAPH_FRAMES'], project],
                                    stdout=subprocess.PIPE, check=True, timeout=60).stdout
        width, height = 1920, 1080

        def pixel(x, y):
            i = (y * width + x) * 4
            return tuple(frames[i:i + 4])

        self.assertNotEqual(pixel(*marks['table_top']), (205, 212, 215, 255))
        self.assertNotEqual(pixel(marks['bench_seat'][0] - 100, marks['bench_seat'][1]),
                            (205, 212, 215, 255))
        self.assertNotEqual(pixel(marks['door_hinge'][0] + 30, marks['door_hinge'][1] - 200),
                            (205, 212, 215, 255))
        for handle in marks['box_handles']:
            self.assertNotEqual(pixel(*handle), (205, 212, 215, 255))

    def test_output_must_be_new(self):
        with tempfile.TemporaryDirectory() as scratch:
            existing = Path(scratch) / 'reference'
            existing.mkdir()
            with self.assertRaises(FileExistsError):
                write_reference(existing, validator='unused', renderer='unused')


if __name__ == '__main__':
    unittest.main()