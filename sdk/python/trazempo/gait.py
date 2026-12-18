"""Support phases and ankle arcs for the +X profile motion score."""

from __future__ import annotations

from dataclasses import dataclass
from math import ceil, cos, pi, sin

from .reach import SOLE_HEEL, SOLE_TOE, Point, _offset

SIDES = ('near', 'far')
HEEL, TOE = -12., 18.
WALK_FLAT, WALK_ROLL, WALK_OFF = .16, .82, .15
RUN_FLAT, RUN_ROLL, RUN_OFF = .13, .46, .72
_HEIGHT = .936


def ease(u: float) -> float:
    return u*u*(3-2*u)


def mix(a: float, b: float, u: float) -> float:
    return a + (b-a)*u


def ramp(u: float, start: float, end: float) -> float:
    return ease(max(0., min(1., (u-start)/(end-start))))


def phase_samples(*breaks: float):
    """Bake in phase units so retiming cannot change the pose or contact keys."""
    yield 0.
    phases = sorted({0., 1., *breaks})
    for a, b in zip(phases, phases[1:]):
        count = ceil((b-a)*16)
        for i in range(1, count):
            yield mix(a, b, i/count)
        yield b


@dataclass(frozen=True)
class Boot:
    """Ankle guide: x of the unrolled ankle, pitch in degrees, lift off the floor."""

    x: float
    pitch: float = 0.
    lift: float = 0.

    @property
    def ankle(self) -> Point:
        # Reuse the v0.6.1 sole landmarks/rigid transform. Roll around the
        # lowest point; x is the stable reference even when the boot pitches.
        pivot = SOLE_HEEL if self.pitch < 0 else SOLE_TOE
        return _offset((self.x+pivot[0], -self.lift), pivot, self.pitch, -1)


def swing(first: Boot, last: Boot, u: float, height: float) -> Boot:
    """Carry the boot between anchors; the arc clears both sole points."""
    w = ease(u)
    return Boot(mix(first.x, last.x, w), mix(first.pitch, last.pitch, w),
                mix(first.lift, last.lift, w) + height*sin(pi*u)**2)


@dataclass(frozen=True)
class Stride:
    """One alternating support step; a full repeat contains two steps."""

    x: float                       # hip at the leading heel strike
    length: float                  # total leg length
    lead: int                      # 0 near, 1 far
    run: bool = False
    airborne_entry: bool = False  # false on the walk-to-run join

    @property
    def travel(self) -> float:
        return .49*self.length

    @property
    def lead_x(self) -> float:
        return self.x + self.travel/2

    @property
    def rear_x(self) -> float:
        return self.x - self.travel/2

    @property
    def flight(self):
        return (RUN_OFF, 1.) if self.run else None

    def plants(self):
        """Yield (side, landmark, flat-ankle x, first phase, last phase)."""
        side, rear = SIDES[self.lead], SIDES[1-self.lead]
        flat, roll = (RUN_FLAT, RUN_ROLL) if self.run else (WALK_FLAT, WALK_ROLL)
        yield side, 'heel', self.lead_x, 0., roll
        yield side, 'toe', self.lead_x, flat, RUN_OFF if self.run else 1.
        if not self.run:
            yield rear, 'toe', self.rear_x, 0., WALK_OFF

    def samples(self):
        return phase_samples(*(RUN_FLAT, RUN_ROLL, RUN_OFF, .84) if self.run else
                             (WALK_OFF, WALK_FLAT, WALK_ROLL, .52))

    def feet(self, u: float) -> tuple[Boot, Boot]:
        n = self.length
        flat, roll, off = (RUN_FLAT, RUN_ROLL, RUN_OFF) if self.run else (WALK_FLAT, WALK_ROLL, 1.)
        pitch = HEEL*(1-ramp(u, 0, flat)) + TOE*ramp(u, roll, off)
        push = ramp(u, off, 1.) if self.run else 0.
        support = Boot(self.lead_x + .10*n*push, pitch, .115*n*push)
        rear = Boot(self.rear_x + (.10*n if self.airborne_entry else 0.), TOE,
                    .115*n if self.airborne_entry else 0.)
        departure = 0. if self.run else WALK_OFF
        landing = Boot(self.lead_x + self.travel, HEEL)
        moving = rear if u <= departure else swing(rear, landing, (u-departure)/(1-departure),
                                                     n*(.182 if self.run else .14))
        return (support, moving) if self.lead == 0 else (moving, support)

    def body(self, u: float) -> tuple[Point, float, float, float]:
        """Return hip, lean, counter-swing drive and run effort."""
        wave = sin(pi*u)**2
        if self.run:
            bob = -.030*sin(pi*min(u/RUN_OFF, 1.))**2 + .090*sin(pi*ramp(u, RUN_ROLL, 1.))**2
            effort = 1. if self.airborne_entry else ramp(u, 0, .55)
        else:
            bob = .048*wave - .015*sin(pi*ramp(u, 0, .32))**2
            effort = 0.
        # Both gaits use the same hip height at heel strike; running has
        # additional torso lean and arm compression inside the step.
        lean = 5 + (11 if self.run else -3)*wave
        hip = (self.x+self.travel*u, -SOLE_HEEL[1] - (_HEIGHT+bob)*self.length)
        drive = (-1 if self.lead == 0 else 1)*cos(pi*u)
        return hip, lean, drive, effort*wave
