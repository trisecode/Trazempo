"""Evaluate automatic Spanish visemes against the independent T1 references (read-only)."""

from __future__ import annotations

import argparse
from dataclasses import dataclass
from pathlib import Path
import wave

from trazempo.alignment import Alignment, align_spanish

from .dialogue_voices import VOICE_FIXTURES, VoiceFixture

_ROOT = Path(__file__).resolve().parents[1]
_FPS = 24


@dataclass(frozen=True)
class ClosureComparison:
    word: str
    reference_sample: int
    predicted_sample: int | None

    @property
    def error_frames(self) -> float | None:
        if self.predicted_sample is not None:
            return (self.predicted_sample - self.reference_sample) * _FPS / VoiceFixture.sample_rate
        return None


@dataclass(frozen=True)
class VoiceEvaluation:
    fixture: VoiceFixture
    proposal: Alignment
    comparisons: tuple[ClosureComparison, ...]


def propose(fixture: VoiceFixture, root: Path = _ROOT) -> Alignment:
    """Reusable T6 proposal; this path does not read the manual closure marks."""
    with wave.open(str(root / fixture.source_wav), 'rb') as reader:
        if (reader.getframerate(), reader.getnchannels(), reader.getsampwidth()) != (fixture.sample_rate, 2, 2):
            raise ValueError(f'{fixture.asset_id}: expected 48 kHz stereo PCM16 WAV')
        reader.setpos(fixture.source_start)
        frames = fixture.source_end - fixture.source_start
        pcm = reader.readframes(frames)
        if len(pcm) != 4 * frames:
            raise ValueError(f'{fixture.asset_id}: incomplete source slice')
    return align_spanish(fixture.transcript, pcm, source_start=fixture.source_start, pauses=fixture.pauses)


def evaluate(root: Path = _ROOT) -> tuple[VoiceEvaluation, ...]:
    """Score the midpoint of a unique same-word MBP hold, never the nearest to truth."""
    proposals = tuple(propose(fixture, root) for fixture in VOICE_FIXTURES)
    results = []
    for fixture, proposal in zip(VOICE_FIXTURES, proposals):
        comparisons = []
        for target in fixture.closures:
            words = [word for word in proposal.words if word.text.casefold() == target.word.casefold()]
            spans = [span for word in words for span in word.visemes if span.mark.viseme == 'MBP']
            predicted = None
            if len(words) == len(spans) == 1:
                span = spans[0]
                predicted = (span.mark.source_sample + span.end_sample) // 2
            comparisons.append(ClosureComparison(target.word, target.sample, predicted))
        results.append(VoiceEvaluation(fixture, proposal, tuple(comparisons)))
    return tuple(results)


def main() -> int:
    argparse.ArgumentParser(description=__doc__).parse_args()
    errors, total = [], 0
    for result in evaluate():
        print(result.fixture.clip_id)
        for comparison in result.comparisons:
            total += 1
            error = comparison.error_frames
            if error is None:
                print(f'  {comparison.word}: missing or ambiguous MBP proposal')
            else:
                errors.append(abs(error))
                print(f'  {comparison.word}: {error:+.3f} frames '
                      f'(proposal {comparison.predicted_sample}, reference {comparison.reference_sample})')
        print(f'  uncertain intervals ({len(result.proposal.uncertain)}; source samples):')
        for span in result.proposal.uncertain:
            print(f'    [{span.start_sample}, {span.end_sample}): {span.reason}')
    maximum = f'{max(errors):.3f} frames' if errors else 'n/a'
    print(f'Max absolute error: {maximum}; compared {len(errors)}/{total}')
    return int(len(errors) != total)


if __name__ == '__main__':
    raise SystemExit(main())
