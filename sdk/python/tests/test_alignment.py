import math
import struct
import unittest

from trazempo.alignment import align_spanish
from trazempo.dialogue import DialogueBinding, VisemeMark


def tone(ms, hz, level=10_000):
    values = (round(level * math.sin(2 * math.pi * hz * i / 48_000)) for i in range(ms * 48))
    return b''.join(struct.pack('<hh', x, -x) for x in values)


def silence(ms):
    return bytes(ms * 48 * 4)


class AlignmentTests(unittest.TestCase):
    def test_source_clock_silence_word_occurrences_and_t4_binding(self):
        start = 123
        pcm = silence(40) + tone(240, 550) + silence(180) + tone(240, 550) + silence(40)
        result = align_spanish('¡Mamá! ¿Mamá?', pcm, source_start=start)
        self.assertEqual(align_spanish('¡Mamá! ¿Mamá?', pcm, source_start=start), result)
        self.assertEqual([(word.index, word.text) for word in result.words], [(0, 'Mamá'), (1, 'Mamá')])
        self.assertEqual([(word.start_sample, word.end_sample) for word in result.words],
                         [(start + 1920, start + 13440), (start + 22080, start + 33600)])
        for word in result.words:
            self.assertEqual([span.mark.viseme for span in word.visemes], ['MBP', 'A', 'MBP', 'A'])
        self.assertEqual([mark.source_sample for mark in result.marks if mark.viseme == 'rest'],
                         [start, start + 13440, start + 33600])
        self.assertEqual(len({mark.id for mark in result.marks}), len(result.marks))
        self.assertEqual(DialogueBinding('actor', 'line', '¡Mamá! ¿Mamá?', result.marks).marks, result.marks)
        self.assertTrue(all(isinstance(mark, VisemeMark) for mark in result.marks))

    def test_declared_pause_is_exact_and_span_never_leaves_audio(self):
        pcm = tone(400, 550) + bytes(4)
        pause = (9501, 11237)
        result = align_spanish('Sol. Luz.', pcm, pauses=(pause,))
        rest = [mark for mark in result.marks if mark.viseme == 'rest']
        self.assertEqual([mark.source_sample for mark in rest], [pause[0]])
        self.assertEqual(result.words[0].end_sample, pause[0])
        self.assertEqual(result.words[1].start_sample, pause[1])
        self.assertEqual(result.words[1].end_sample, 19201)
        self.assertTrue(all(mark.source_sample < 19201 for mark in result.marks))

    def test_orthography_distinguishes_shapes_on_identical_audio(self):
        pcm = tone(1_000, 540)
        result = align_spanish('¡Qué! Fía, pingüino y olla.', pcm)
        self.assertEqual([[span.mark.viseme for span in word.visemes] for word in result.words],
                         [['EI'], ['F', 'EI', 'A'], ['MBP', 'EI', 'U', 'EI', 'O'], ['EI'], ['O', 'A']])
        self.assertTrue(result.uncertain)

    def test_timing_responds_to_spectrum_not_just_level(self):
        earlier = align_spanish('Ama', tone(100, 750) + tone(80, 150) + tone(220, 750))
        later = align_spanish('Ama', tone(220, 750) + tone(80, 150) + tone(100, 750))
        earlier_m, later_m = [next(span for span in result.words[0].visemes if span.mark.viseme == 'MBP')
                              for result in (earlier, later)]
        self.assertGreaterEqual(later_m.mark.source_sample - earlier_m.mark.source_sample, 2400)

    def test_pause_inside_one_word_flags_both_sides(self):
        result = align_spanish('Ama', tone(160, 750), pauses=((3360, 4320),))
        splits = [span for span in result.uncertain if span.reason == 'pause interrupts word']
        self.assertTrue(any(span.end_sample == 3360 for span in splits))
        self.assertTrue(any(span.start_sample == 4320 for span in splits))
        self.assertTrue(all(span.end_sample <= 3360 or span.start_sample >= 4320 for span in splits))

    def test_no_evidence_leaves_unmatched_words_not_guessed_closures(self):
        for pcm, reason in ((silence(80), 'no speech detected'), (tone(10, 500), 'too little speech for transcript')):
            with self.subTest(reason=reason):
                result = align_spanish('Un beso', pcm, source_start=23)
                self.assertEqual([(mark.source_sample, mark.viseme) for mark in result.marks], [(23, 'rest')])
                self.assertEqual([(word.text, word.start_sample, word.end_sample, word.visemes)
                                  for word in result.words], [('Un', None, None, ()), ('beso', None, None, ())])
                self.assertEqual([(span.start_sample, span.end_sample, span.reason) for span in result.uncertain],
                                 [(23, 23 + len(pcm) // 4, reason)])

    def test_input_rejection(self):
        pcm = silence(20)
        for transcript, data, kwargs, message in (
            ('...', pcm, {}, 'expected Spanish words in transcript'),
            ('1 sol', pcm, {}, 'expected Spanish words in transcript'),
            ('Sol', b'\x00', {}, 'expected nonempty stereo PCM16 bytes'),
            ('Sol', b'', {}, 'expected nonempty stereo PCM16 bytes'),
            ('Sol', pcm, {'source_start': True}, 'source_start must be a nonnegative integer'),
            ('Sol', pcm, {'pauses': [(0, 100), (90, 110)]}, 'invalid source pause'),
            ('Sol', pcm, {'pauses': [(0, 961)]}, 'invalid source pause'),
        ):
            with self.subTest(transcript=transcript, message=message), self.assertRaises(ValueError) as raised:
                align_spanish(transcript, data, **kwargs)
            self.assertEqual(str(raised.exception), message)
