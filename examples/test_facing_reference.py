import unittest
from examples.facing_reference import CASES, annotate


class FacingReference(unittest.TestCase):
    def test_observed_direction_is_not_the_intended_direction(self):
        self.assertEqual([(c.frame, c.actor, c.observed, c.expected) for c in CASES], [
            (240, 'Vela', '>>>>>', '<'), (240, 'Pip', '>>>>>', '>'),
            (355, 'Oro', '>>>>>', '<'), (355, 'Pip', '>>>>>', '>'),
            (300, 'Vela', '<>>>>', '<'), (300, 'Pip', '>>>>>', '>'),
            (759, 'Oro', '<>>>>', '<'), (759, 'Pip', '>>>>>', '>')])
        for case in CASES:
            self.assertEqual(len(case.points), 5)
            self.assertTrue(all(0 <= x < 800 and 0 <= y < 450 for x, y in case.points))
            self.assertEqual(annotate(case).count('<path '), 5)
            self.assertEqual(annotate(case).count('#ff655e'), sum(d != case.expected for d in case.observed))
