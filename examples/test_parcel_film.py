import unittest

from examples.parcel_film import montage, voice
from examples.parcel_flight import build


class Film(unittest.TestCase):
    def test_six_shots_fill_one_minute(self):
        seq = montage()
        self.assertEqual(seq.frame_count, 1440)
        self.assertEqual([s['out_frame'] for s in seq.snapshot()['shots']],
                         [192, 240, 240, 288, 240, 240])
        self.assertEqual([s['project'] for s in seq.snapshot()['shots']],
                         [f'shot{i:02}' for i in range(1, 7)])

    def test_voice_aperture_follows_only_its_own_samples(self):
        graph, _ = build(6)
        line = dict(shot=6, actor='pip', text='¡Ya vuelvo!', start=1, end=2,
                    envelope=[0]*24 + [1, 0, .5] + [0]*213)
        voice(graph, line)
        nodes = {n['id']: n for n in graph['nodes']}
        keys = nodes['pip--face-mouth']['motion']['scale']
        at = {round(t*240): v for t, v, _ in keys}
        self.assertGreater(at[24], at[26])
        self.assertGreater(at[26], at[25])
        self.assertEqual(at[25], 0)
        self.assertTrue(any(n.get('shape', {}).get('geometry', {}).get('text') == line['text']
                            for n in nodes.values()))
