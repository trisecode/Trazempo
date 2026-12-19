"""Derive stable audio event selectors from a compiled profile motion."""

from collections import Counter
from dataclasses import dataclass

from .gait import SIDES
from .motions import Motion

__all__ = ['MotionAudioEvent', 'motion_audio_events']

# Treat adjacent contact intervals as continuous despite score-clock roundoff.
_CONTACT_EPSILON = 1e-9


@dataclass(frozen=True)
class MotionAudioEvent:
    """One selectable onset; seconds are relative to the motion's start."""

    id: str
    kind: str
    role: str
    seconds: float


def motion_audio_events(motion: Motion) -> tuple[MotionAudioEvent, ...]:
    """Return chronological touchdowns, brake start and first punch contact."""
    if not isinstance(motion, Motion):
        raise ValueError('expected a compiled Motion')

    events = []
    for side in SIDES:
        foot = f'leg.{side}'
        plants = sorted((c for c in motion.contacts
                         if c.role in (f'{foot}.heel', f'{foot}.toe') and c.start < c.end),
                        key=lambda c: (c.start, c.action, c.role))
        counts = Counter()
        held_until = 0.0  # Initial support has no preceding airborne interval.
        for contact in plants:
            if contact.start > held_until + _CONTACT_EPSILON:
                counts[contact.action] += 1
                identifier = f'touchdown-{contact.action}-{side}-{counts[contact.action]}'
                events.append(MotionAudioEvent(identifier, 'touchdown', foot, contact.start))
            held_until = max(held_until, contact.end)

    events.append(MotionAudioEvent('brake', 'brake', 'leg.near.heel', motion.score.span('brake')[0]))
    hit = min((c for c in motion.contacts if (c.action, c.role) == ('punch', 'arm.near.hand')),
              key=lambda c: c.start, default=None)
    if hit is not None:
        events.append(MotionAudioEvent('punch', 'punch', hit.role, hit.start))
    return tuple(sorted(events, key=lambda event: (event.seconds, event.kind, event.id)))
