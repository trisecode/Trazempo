"""Opt-in coarticulation of the painted profile visemes on the T4 clock."""

from collections import defaultdict

from .audio_assets import _RATE
from .character import CharacterInstance
from .visemes import VISEMES, apply_visemes

__all__ = ['apply_articulation']

_PROTECTED = {'rest', 'MBP'}
_VOWELS = {'A', 'EI', 'O', 'U'}
_JITTER = _RATE // 24


def _beats(marks):
    beats = []
    for mark in marks:
        time, shape = mark.timeline_sample, mark.viseme
        if beats and beats[-1][1] == shape:
            continue
        if (len(beats) > 1 and beats[-2][1] == shape and shape not in _PROTECTED
                and beats[-1][1] not in _PROTECTED and time - beats[-1][0] < _JITTER):
            # Drop only a brief open-mouth A → X → A reversal, not a new target.
            beats.pop()
        else:
            beats.append((time, shape))
    return beats


def apply_articulation(actor: CharacterInstance, dialogue, audio, *, profile: str) -> None:
    """Ease between open T3 mouths using the actor's visible T4 marks.

    Prepare expression edits first, as for apply_visemes. Rest and MBP are
    exact holds; neither a blend nor jitter suppression can enter them.
    One actor's clips must fit the scene and cannot overlap. Other actors
    are independent. No audio, dialogue, or expression records are edited.
    """
    marks = defaultdict(list)
    for mark in dialogue.resolve(audio, actor.root_id):
        marks[mark.clip_id].append(mark)
    owned = {binding.clip_id for binding in dialogue.bindings if binding.character_id == actor.root_id}
    clips = sorted((clip for clip in audio.snapshot()['clips'] if clip['id'] in owned),
                   key=lambda clip: clip['start'])
    keys = {0: ('rest', 'hold')}
    end = 0
    for clip in clips:
        start = clip['start']
        if start < end:
            raise ValueError('articulation clips for one actor must not overlap')
        end = start + clip['source_end'] - clip['source_start']
        if end / _RATE > actor._scene.duration:
            raise ValueError('articulation clip extends past the scene')
        beats = _beats(marks[clip['id']])
        for index, (time, shape) in enumerate(beats):
            if index:
                before, previous = beats[index - 1]
                if {previous, shape}.isdisjoint(_PROTECTED):
                    lead = min(3000 if shape in _VOWELS else 1500, (time - before) // 2)
                    if lead:
                        keys[time - lead] = (previous, 'ease_in_out')
            keys[time] = (shape, 'hold')
        keys[end] = ('rest', 'hold')

    score = []
    for time, (shape, curve) in sorted(keys.items()):
        if score and score[-1][1:] == (shape, 'hold') and curve == 'hold':
            continue
        score.append((time / _RATE, shape, curve))
    # Reuse the discrete path's validation, idempotent artwork installation,
    # legacy aperture policy, and no-op on untargeted actors.
    apply_visemes(actor, [(time, shape) for time, shape, _ in score], profile=profile)
    if any(curve != 'hold' for _, _, curve in score):
        for name in VISEMES:
            actor._scene.set_keyframes(f'{actor.root_id}_viseme--{name}', 'opacity',
                                       [(time, int(name == shape), curve) for time, shape, curve in score])
