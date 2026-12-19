import unittest

from dialogue_reference import build
from trazempo.audio import AudioTimeline, PreparedAudio
from trazempo.dialogue import Dialogue, DialogueBinding, VisemeMark
from trazempo.expressions import expression_edits
from trazempo.visemes import apply_visemes


def score(*marks):
    audio = AudioTimeline()
    audio.add_asset(PreparedAudio('sample', '0' * 64, 48000))
    audio.add_track('voice', 'voice')
    audio.add_clip('line', 'voice', 'sample', seconds=0)
    binding = DialogueBinding('pip', 'line', 'La carrera empieza.', [
        VisemeMark(f'm{i}', time, name) for i, (time, name) in enumerate(marks)
    ])
    return audio, Dialogue([binding])


def track(scene, name):
    return next(node['motion']['opacity'] for node in scene.snapshot()['nodes']
                if node['id'] == f'pip_viseme--{name}')


class ArticulationTests(unittest.TestCase):
    def test_vowel_leads_without_shrinking_closure_or_silence(self):
        from trazempo.articulation import apply_articulation

        scene, pip = build('short', 1)
        edits = expression_edits(pip, [(0, 'surprise')])
        audio, dialogue = score((6000, 'F'), (16000, 'A'), (22000, 'MBP'),
                                (23000, 'O'), (27000, 'rest'), (28000, 'U'))
        inputs = audio.snapshot(), dialogue.snapshot(), repr(edits)
        apply_articulation(pip, dialogue, audio, profile='pip')
        samples = (0, 6000, 13000, 16000, 22000, 23000, 27000, 28000, 48000)
        for name, values in [('rest', '100000101'), ('MBP', '000010000'),
                             ('A', '000100000'), ('F', '011000000'), ('O', '000001000')]:
            self.assertEqual(track(scene, name), [[t / 48000, int(value),
                             'ease_in_out' if t == 13000 else 'hold'] for t, value in zip(samples, values)])
        self.assertEqual(track(scene, 'legacy'), [[0, 0, 'hold']])
        nodes = {node['id']: node for node in scene.snapshot()['nodes']}
        self.assertEqual(nodes['pip_expr']['parent'], 'pip_viseme--rest')
        self.assertEqual((audio.snapshot(), dialogue.snapshot(), repr(edits)), inputs)
        before = scene.to_json()
        apply_articulation(pip, dialogue, audio, profile='pip')
        self.assertEqual(scene.to_json(), before)

    def test_single_frame_boundary_and_repeated_shapes(self):
        from trazempo.articulation import apply_articulation

        scene, pip = build('short', 1)
        audio, dialogue = score((0, 'A'), (4000, 'A'), (8000, 'EI'), (9999, 'A'),
                                (14000, 'EI'), (16000, 'A'))
        apply_articulation(pip, dialogue, audio, profile='pip')
        self.assertEqual(track(scene, 'EI'), [[t / 48000, value, curve] for t, value, curve in
                         [(0, 0, 'hold'), (11000, 0, 'ease_in_out'), (14000, 1, 'hold'),
                          (15000, 1, 'ease_in_out'), (16000, 0, 'hold'), (48000, 0, 'hold')]])

    def test_move_trim_and_other_speakers_use_t4_visibility(self):
        from trazempo.articulation import apply_articulation

        scene, pip = build('short', 1)
        audio, dialogue = score((2000, 'F'), (4000, 'MBP'), (8000, 'EI'))
        trimmed, _ = dialogue.trim(audio, 'pip', 'line', source_start=3000, source_end=8000)
        moved, _ = dialogue.move(trimmed, 'pip', 'line', start=12000)
        moved.add_clip('other', 'voice', 'sample', seconds=0)
        score_with_other = Dialogue([*dialogue.bindings, DialogueBinding('vela', 'other', 'Hola',
                                    [VisemeMark('o', 0, 'O')])])
        apply_articulation(pip, score_with_other, moved, profile='pip')
        self.assertEqual(track(scene, 'MBP'), [[0, 0, 'hold'], [13000 / 48000, 1, 'hold'],
                                               [17000 / 48000, 0, 'hold']])
        self.assertEqual(track(scene, 'rest'), [[0, 1, 'hold'], [13000 / 48000, 0, 'hold'],
                                                [17000 / 48000, 1, 'hold']])

    def test_discrete_mode_is_unchanged_and_clears_previous_easing(self):
        from trazempo.articulation import apply_articulation

        scene, pip = build('short', 1)
        audio, dialogue = score((0, 'F'), (8000, 'A'))
        apply_articulation(pip, dialogue, audio, profile='pip')
        apply_visemes(pip, [(0, 'F'), (8000 / 48000, 'A')], profile='pip')
        self.assertEqual(track(scene, 'F'), [[0, 1, 'hold'], [8000 / 48000, 0, 'hold']])

    def test_rejects_same_actor_overlap_without_changing_state(self):
        from trazempo.articulation import apply_articulation

        scene, pip = build('short', 1)
        audio, dialogue = score((5000, 'A'))
        audio.add_clip('overlap', 'voice', 'sample', seconds=0)
        dialogue = Dialogue([*dialogue.bindings, DialogueBinding('pip', 'overlap', 'Otra')])
        before = scene.to_json(), audio.snapshot(), dialogue.snapshot()
        with self.assertRaises(ValueError) as error:
            apply_articulation(pip, dialogue, audio, profile='pip')
        self.assertEqual(str(error.exception), 'articulation clips for one actor must not overlap')
        self.assertEqual((scene.to_json(), audio.snapshot(), dialogue.snapshot()), before)
