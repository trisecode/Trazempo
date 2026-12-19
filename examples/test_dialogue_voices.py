"""Check the speech fixtures without requiring local media or an aligner."""

import unittest

from dialogue_voices import VOICE_FIXTURES


class DialogueVoiceTests(unittest.TestCase):
    def test_each_cast_member_links_the_exact_spanish_text_and_originals(self):
        self.assertEqual(
            [(voice.character_id, voice.clip_id, voice.asset_id) for voice in VOICE_FIXTURES],
            [
                ('short', 'v010-short-race', 'narracion_prueba_narrador'),
                ('tall', 'v010-tall-race', 'narracion_prueba_mujer'),
                ('broad', 'v010-broad-race', 'narracion_prueba_varon_grave'),
            ],
        )
        for voice in VOICE_FIXTURES:
            with self.subTest(voice=voice.clip_id):
                self.assertEqual(voice.transcript, 'La carrera empieza. Cada pisada marca el ritmo.')
                self.assertEqual(voice.source_wav.as_posix(),
                                 f'audios/narracion/{voice.asset_id}.wav')
                self.assertEqual(voice.source_asr.as_posix(), f'target/v010/{voice.asset_id}.json')

    def test_pauses_and_clip_span_are_sample_exact(self):
        self.assertEqual(
            [(v.character_id, v.sample_rate, v.source_start, v.source_end,
              v.inter_sentence_pause, v.following_pause, v.pauses) for v in VOICE_FIXTURES],
            [
                ('short', 48000, 0, 156960, (57120, 70080), (149760, 164160),
                 ((57120, 70080), (149760, 156960))),
                ('tall', 48000, 0, 155520, (58560, 74304), (148320, 162720),
                 ((58560, 74304), (148320, 155520))),
                ('broad', 48000, 0, 187200, (77760, 85200), (184800, 189600),
                 ((77760, 85200), (184800, 187200))),
            ],
        )
        for voice in VOICE_FIXTURES:
            self.assertEqual(2 * voice.source_end, sum(voice.following_pause))

    def test_hand_marked_closures_have_sample_windows_and_stable_word_keys(self):
        self.assertEqual(
            {v.character_id: tuple((m.word, m.phones, m.start, m.sample, m.end)
                                   for m in v.closures) for v in VOICE_FIXTURES},
            {
                'short': (
                    ('empieza', 'mp', 31440, 32880, 37440),
                    ('pisada', 'p', 81120, 82800, 84480),
                    ('marca', 'm', 104880, 107280, 109680),
                    ('ritmo', 'm', 139680, 140880, 142080),
                ),
                'tall': (
                    ('empieza', 'mp', 30720, 31920, 35760),
                    ('pisada', 'p', 84480, 85920, 87360),
                    ('marca', 'm', 106080, 108240, 110400),
                    ('ritmo', 'm', 138240, 140400, 142560),
                ),
                'broad': (
                    ('empieza', 'mp', 36720, 38880, 46080),
                    ('pisada', 'p', 98160, 100560, 102960),
                    ('marca', 'm', 123360, 125760, 128160),
                    ('ritmo', 'm', 168000, 170160, 172080),
                ),
            },
        )
        for voice in VOICE_FIXTURES:
            phrase_end, next_phrase = voice.inter_sentence_pause
            second_end, _ = voice.following_pause
            previous_end = voice.source_start
            for mark in voice.closures:
                with self.subTest(voice=voice.clip_id, word=mark.word):
                    self.assertLessEqual(previous_end, mark.start)
                    self.assertLessEqual(mark.start, mark.sample)
                    self.assertLess(mark.sample, mark.end)
                    if mark.word == 'empieza':
                        self.assertLessEqual(mark.end, phrase_end)
                    else:
                        self.assertGreaterEqual(mark.start, next_phrase)
                        self.assertLessEqual(mark.end, second_end)
                    previous_end = mark.end


if __name__ == '__main__':
    unittest.main()
