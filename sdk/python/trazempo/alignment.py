"""Deterministic Spanish dialogue blocking on the 48 kHz source clock."""

from __future__ import annotations

from dataclasses import dataclass
from itertools import groupby
from math import ceil, sqrt
import re
from struct import iter_unpack
from unicodedata import normalize

from .audio_assets import _RATE
from .dialogue import VisemeMark

__all__ = ['Alignment', 'UncertainInterval', 'VisemeSpan', 'WordAlignment', 'align_spanish']

_HOP = _RATE // 100
_VOWELS = dict(zip('aeiouüáéíóú', ('A', 'EI', 'EI', 'O', 'U', 'U', 'A', 'EI', 'EI', 'O', 'U')))
_VISIBLE = dict(_VOWELS, m='MBP', b='MBP', p='MBP', v='MBP', f='F', l='L')
_LETTERS = set('abcdefghijklmnñopqrstuvwxyzáéíóúü')
_WEIGHT = {'vowel': 1.6, 'nasal': 1., 'stop': .75, 'variable': .8, 'noise': 1., 'other': .85}


@dataclass(frozen=True)
class VisemeSpan:
    mark: VisemeMark
    end_sample: int


@dataclass(frozen=True)
class WordAlignment:
    index: int
    text: str
    start_sample: int | None
    end_sample: int | None
    visemes: tuple[VisemeSpan, ...]


@dataclass(frozen=True)
class UncertainInterval:
    start_sample: int
    end_sample: int
    reason: str


@dataclass(frozen=True)
class Alignment:
    marks: tuple[VisemeMark, ...]
    words: tuple[WordAlignment, ...]
    uncertain: tuple[UncertainInterval, ...]


@dataclass(frozen=True)
class _Phone:
    word: int
    shape: str
    kind: str


def _pronounce(word):
    tokens = re.findall(r'ch|ll|rr|qu(?=[eiéí])|gu(?=[eiéí])|[a-zñáéíóúü]', word.lower())
    tokens = [token for token in tokens if token != 'h'] or ['h']
    if tokens[-1] == 'y':
        tokens[-1] = 'i'
    vowels = [i for i, token in enumerate(tokens) if token in _VOWELS]
    for i, token in enumerate(tokens):
        kind = ('vowel' if token in _VOWELS else 'nasal' if token == 'm' else 'variable' if token in 'bv'
                else 'stop' if token in 'ptdk' or token == 'qu' else 'noise' if token in ('f', 's', 'j', 'z', 'ch')
                else 'other')
        # With no dedicated drawing, carry a nearby vowel (never invent a bilabial).
        fallback = _VOWELS[tokens[min(vowels, key=lambda j: abs(j - i))]] if vowels else 'rest'
        yield _VISIBLE.get(token, fallback), kind


def _levels(data):
    """RMS and broad spectral proxies: low-pass energy and high residual."""
    energy, bass, treble = [0., 0.], [0., 0.], [0., 0.]
    low, smooth = [0., 0.], [0., 0.]
    for pair in iter_unpack('<hh', data):
        for c, x in enumerate(pair):
            low[c] += .04 * (x - low[c])
            smooth[c] += .24 * (x - smooth[c])
            energy[c] += x * x
            bass[c] += low[c] ** 2
            treble[c] += (x - smooth[c]) ** 2
    c = int(energy[1] > energy[0])  # Don't cancel opposite-polarity stereo.
    e = max(1, energy[c])
    return sqrt(energy[c] / (len(data) // 4)), bass[c] / e, treble[c] / e


def _activity(pcm, start, end, pauses):
    windows = []
    for left, right in zip([start, *(b for _, b in pauses)], [*(a for a, _ in pauses), end]):
        section = []
        for a in range(left, right, _HOP):
            b = min(right, a + _HOP)
            section.append((a, b, *_levels(pcm[(a - start) * 4:(b - start) * 4])))
        windows.append(section)
    peak = max((rms for section in windows for _, _, rms, _, _ in section), default=0)
    floor = max(12, peak * .018)
    active = []
    # Never remove ordinary short stop closures inside activity. Treat a pause
    # adjoining a declared gap like an edge, not like an internal closure.
    for section in windows:
        for quiet, portions in groupby(enumerate(section), lambda row: row[1][2] < floor):
            run = list(portions)
            lo, left = run[0]
            hi, right = run[-1]
            edge = lo == 0 or hi == len(section) - 1
            if quiet and ((lo == 0 and hi == len(section) - 1)
                          or right[1] - left[0] >= _HOP * (2 if edge else 12)):
                continue
            active.extend((a, b, min(1., rms / max(1., peak / 3)), low, high)
                          for _, (a, b, rms, low, high) in run)
    return active


def _cue(kind, level, low, high):
    if kind == 'nasal':
        return 1.5 * (1 - low) + .8 * (1 - level)
    if kind == 'stop':
        return level
    if kind == 'variable':
        return min(level, 1 - low + .2)
    if kind == 'noise':
        return 1 - min(1., 3 * high) + .3 * (1 - level)
    if kind == 'vowel':
        return .8 * (1 - level) + .55 * low + .8 * high
    return .25 * (1 - level)


def _fit(phones, frames, breaks):
    """Minimum-cost monotone duration fit; each phone consumes at least one hop."""
    n = len(frames)
    unit = n / sum(_WEIGHT[p.kind] for p in phones)
    gap = [False, *(a[1] < b[0] for a, b in zip(frames, frames[1:]))]
    counts = [0]
    for item in gap:
        counts.append(counts[-1] + item)
    prev = [0.] + [float('inf')] * n
    history = []
    for i, phone in enumerate(phones):
        target = unit * _WEIGHT[phone.kind]
        cost = [0.]
        for frame in frames:
            cost.append(cost[-1] + _cue(phone.kind, *frame[2:]))
        same_word = i > 0 and phones[i - 1].word == phone.word
        gap_cost = 2. if same_word else (-5. if phone.word in breaks else -1.)
        scores = [float('inf')] * (n + 1)
        back = [0] * (n + 1)
        for end in range(i + 1, n - len(phones) + i + 2):
            for start in range(max(i, end - ceil(3 * target + 2)), end):
                delta = end - start - target
                score = (prev[start] + cost[end] - cost[start] + .35 * abs(delta)
                         + .28 * delta * delta / (target + 1) + gap_cost * gap[start]
                         + 2. * (counts[end] - counts[start + 1]))
                if score < scores[end]:
                    scores[end], back[end] = score, start
        prev = scores
        history.append(back)
    for back in reversed(history):
        yield back[n], n
        n = back[n]


def _score_words(words, phones, frames, bounds):
    spans = [[] for _ in words]
    word_bounds = [[] for _ in words]
    uncertain = []
    for i, (phone, (left, right)) in enumerate(zip(phones, bounds)):
        word_bounds[phone.word].extend((frames[left][0], frames[right - 1][1]))
        fit = frames[left:right]
        cuts = [0, *(j for j in range(1, len(fit)) if fit[j - 1][1] != fit[j][0]), len(fit)]
        weak = (phone.kind == 'variable' or phone.shape == 'rest' or
                sum(_cue(phone.kind, *frame[2:]) for frame in fit) / len(fit) >
                {'vowel': .70, 'nasal': .90, 'stop': .65, 'noise': .80, 'other': .20}.get(phone.kind, 0))
        rows = spans[phone.word]
        for part, (a, b) in enumerate(zip(cuts, cuts[1:])):
            start, end = fit[a][0], fit[b - 1][1]
            if rows and rows[-1].end_sample == start and rows[-1].mark.viseme == phone.shape:
                rows[-1] = VisemeSpan(rows[-1].mark, end)
            else:
                rows.append(VisemeSpan(VisemeMark(f'v{i}-{part}', start, phone.shape), end))
            split_word = (a > 0 or b < len(fit)
                          or (i > 0 and phones[i - 1].word == phone.word and frames[left - 1][1] != start)
                          or (i + 1 < len(phones) and phones[i + 1].word == phone.word and end != frames[right][0]))
            if weak or split_word:
                reason = 'pause interrupts word' if split_word else 'weak acoustic evidence'
                if uncertain and uncertain[-1].end_sample == start and uncertain[-1].reason == reason:
                    start = uncertain.pop().start_sample
                uncertain.append(UncertainInterval(start, end, reason))
    return tuple(WordAlignment(i, word, bounds[0], bounds[-1], tuple(rows))
                 for i, (word, bounds, rows) in enumerate(zip(words, word_bounds, spans))), tuple(uncertain)


def align_spanish(transcript: str, pcm: bytes, *, source_start: int = 0, pauses=()) -> Alignment:
    """Propose marks from Spanish text and interleaved little-endian stereo PCM16.

    PCM must be 48 kHz. Pauses are ordered, disjoint half-open source sample
    ranges inside the supplied slice. All result coordinates use that clock.
    """
    if type(pcm) is not bytes or not pcm or len(pcm) % 4:
        raise ValueError('expected nonempty stereo PCM16 bytes')
    if type(source_start) is not int or source_start < 0:
        raise ValueError('source_start must be a nonnegative integer')
    end = source_start + len(pcm) // 4
    pauses = tuple(pauses)
    previous = source_start
    for pause in pauses:
        if (type(pause) not in (list, tuple) or len(pause) != 2 or any(type(x) is not int for x in pause)
                or not previous <= pause[0] < pause[1] <= end):
            raise ValueError('invalid source pause')
        previous = pause[1]
    text = normalize('NFC', transcript) if isinstance(transcript, str) else ''
    matches = list(re.finditer(r'[^\W_]+', text))
    words = [match[0] for match in matches]
    if not words or any(not set(word.lower()) <= _LETTERS for word in words):
        raise ValueError('expected Spanish words in transcript')
    breaks = {i for i in range(1, len(matches))
              if re.search(r'[.!?;:…]', text[matches[i - 1].end():matches[i].start()])}
    phones = [_Phone(i, shape, kind) for i, word in enumerate(words) for shape, kind in _pronounce(word)]
    frames = _activity(pcm, source_start, end, pauses)
    if len(frames) < len(phones):
        reason = 'too little speech for transcript' if frames else 'no speech detected'
        return Alignment((VisemeMark(f'r{source_start}', source_start, 'rest'),),
                         tuple(WordAlignment(i, word, None, None, ()) for i, word in enumerate(words)),
                         (UncertainInterval(source_start, end, reason),))
    fitted, uncertain = _score_words(words, phones, frames, list(reversed(list(_fit(phones, frames, breaks)))))
    marks = [span.mark for word in fitted for span in word.visemes]
    for a, b in zip([source_start, *(frame[1] for frame in frames)], [*(frame[0] for frame in frames), end]):
        if a < b:
            marks.append(VisemeMark(f'r{a}', a, 'rest'))
    return Alignment(tuple(sorted(marks, key=lambda mark: mark.source_sample)), fitted, uncertain)
