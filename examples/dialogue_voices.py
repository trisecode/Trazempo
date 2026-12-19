"""Hand-marked Spanish dialogue references for the v0.10 examples."""

from dataclasses import dataclass
from pathlib import Path
from typing import ClassVar

_SAMPLE_RATE = 48_000
_Span = tuple[int, int]


@dataclass(frozen=True)
class Closure:
    """An acoustic estimate: [start, end) contains the chosen closed-mouth sample."""

    word: str
    phones: str
    start: int
    sample: int
    end: int


@dataclass(frozen=True)
class VoiceFixture:
    """A read-only source slice; all offsets are 48 kHz source sample frames."""

    character_id: str
    clip_id: str
    asset_id: str
    inter_sentence_pause: _Span
    following_pause: _Span
    closures: tuple[Closure, ...]

    sample_rate: ClassVar[int] = _SAMPLE_RATE
    source_start: ClassVar[int] = 0
    transcript: ClassVar[str] = 'La carrera empieza. Cada pisada marca el ritmo.'

    @property
    def source_wav(self) -> Path:
        """Repository-relative path to the original recording."""
        return Path('audios/narracion') / f'{self.asset_id}.wav'

    @property
    def source_asr(self) -> Path:
        """Repository-relative path to ASR word evidence, not closure truth."""
        return Path('target/v010') / f'{self.asset_id}.json'

    @property
    def source_end(self) -> int:
        """Exclusive trim point at the midpoint of the full following pause."""
        start, end = self.following_pause
        return (start + end) // 2

    @property
    def pauses(self) -> tuple[_Span, _Span]:
        """The two pause intervals as retained inside the clip."""
        return self.inter_sentence_pause, (self.following_pause[0], self.source_end)


def _samples(ms):
    return ms * (_SAMPLE_RATE // 1000)


def _mark(word, phones, start, sample, end):
    return Closure(word, phones, _samples(start), _samples(sample), _samples(end))


def _voice(profile, recording, between, after, *closures):
    return VoiceFixture(
        profile, f'v010-{profile}-race', f'narracion_prueba_{recording}',
        (_samples(between[0]), _samples(between[1])),
        (_samples(after[0]), _samples(after[1])),
        closures,
    )


# The authored values are milliseconds read from the recordings, not ASR word
# edges or 24 fps frame numbers. Keep the evidence in docs/dialogue-voices.md.
VOICE_FIXTURES = (
    _voice('short', 'narrador', (1190, 1460), (3120, 3420),
           _mark('empieza', 'mp', 655, 685, 780),
           _mark('pisada', 'p', 1690, 1725, 1760),
           _mark('marca', 'm', 2185, 2235, 2285),
           _mark('ritmo', 'm', 2910, 2935, 2960)),
    _voice('tall', 'mujer', (1220, 1548), (3090, 3390),
           _mark('empieza', 'mp', 640, 665, 745),
           _mark('pisada', 'p', 1760, 1790, 1820),
           _mark('marca', 'm', 2210, 2255, 2300),
           _mark('ritmo', 'm', 2880, 2925, 2970)),
    _voice('broad', 'varon_grave', (1620, 1775), (3850, 3950),
           _mark('empieza', 'mp', 765, 810, 960),
           _mark('pisada', 'p', 2045, 2095, 2145),
           _mark('marca', 'm', 2570, 2620, 2670),
           _mark('ritmo', 'm', 3500, 3545, 3585)),
)
