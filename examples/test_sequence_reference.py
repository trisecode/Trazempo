"""Boundary oracle for two independent 72-frame source projects."""
import json
import os
from pathlib import Path
import tempfile
import unittest

from examples import sequence_reference as reference


class ReferenceTest(unittest.TestCase):
    def test_cut_has_two_distinct_adjacent_exposures_and_sample_markers(self):
        with tempfile.TemporaryDirectory() as scratch:
            dest = Path(scratch) / 'reference'
            reference.write_reference(dest, validator=os.environ['TRAZEMPO_GRAPH'],
                                      renderer=os.environ['TRAZEMPO_GRAPH_FRAMES'])
            shots = json.loads((dest / 'boundary.json').read_text())['shots']
            self.assertEqual(len(shots), 2)
            for i, (name, frame, local, sample, pulse) in enumerate([
                    ('wide', 71, 71, 143999, 12000), ('detail', 72, 0, 144000, -12000)]):
                shot = shots[i]
                self.assertEqual((shot['id'], shot['frame'], shot['local']), (name, frame, local))
                self.assertEqual((shot['sample'], shot['pulse']), (sample, pulse))
                self.assertAlmostEqual(shot['door_degrees'], -frame / 6)
                self.assertEqual(shot['rgba_sha256'], (
                    'c9e0d9d8f1878bfbc0ca5db9d4dbf41ef29d81c696d894521a6a577c377f1888',
                    '53d425103806b5c463a11cfa72e6b7871482f3474a9dda84da6ac6288bc30807')[i])
                self.assertEqual((dest / f'{frame}.png').read_bytes()[:8], b'\x89PNG\r\n\x1a\n')
                graph = json.loads((dest / name / 'graph.json').read_text())
                self.assertEqual((graph['canvas']['width'], graph['canvas']['height'], graph['fps'], graph['duration']),
                                 (1920, 1080, 24, 3))
                motion = next(n['motion'] for n in graph['nodes'] if n['id'] == 'door')
                self.assertEqual([motion[c][0][1] for c in ('x', 'y')], [300, 980])
                self.assertEqual(motion['rotation'], [[0, -12*i, 'linear'], [1, -12*(i+1), 'hold']])
                self.assertTrue((dest / name / 'audio.json').is_file())
            self.assertNotEqual(shots[0]['rgba_sha256'], shots[1]['rgba_sha256'])
            with self.assertRaises(FileExistsError):
                reference.write_reference(dest, validator='unused', renderer='unused')
