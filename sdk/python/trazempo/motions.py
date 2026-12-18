"""Compile the profile character's seven-beat score into editable v3 channels."""
from __future__ import annotations

from copy import deepcopy
from dataclasses import dataclass, replace
from math import cos, sin, radians, isfinite, pi

from .gait import Boot, Stride, SIDES, HEEL, TOE, mix, ramp, phase_samples, swing
from .reach import SOLE_HEEL, SOLE_TOE
from .rig import ProfileProportions

ACTIONS = ('walk', 'run', 'brake', 'squat', 'rise', 'punch', 'recover')


def _finite(x):
    return type(x) in (int, float) and abs(x) < 1e100 and isfinite(x)


@dataclass(frozen=True)
class Beat:
    action: str
    seconds: float
    cycles: int = 1


@dataclass(frozen=True)
class MotionScore:
    """Durations are per cycle, in seconds. Each gait cycle contains two steps."""
    beats: tuple = tuple(Beat(a, f / 24) for a, f in zip(ACTIONS, (36, 22, 19, 24, 22, 15, 18)))

    def __post_init__(self):
        object.__setattr__(self, 'beats', tuple(self.beats))
        if tuple(b.action for b in self.beats) != ACTIONS:
            raise ValueError('expected the seven actions in score order')
        for b in self.beats:
            if not _finite(b.seconds) or b.seconds <= 0:
                raise ValueError('duration must be finite and positive')
            if type(b.cycles) is not int or b.cycles < 1:
                raise ValueError('cycles must be a positive integer')
            if b.cycles != 1 and b.action not in ACTIONS[:2]:
                raise ValueError('only walk and run can repeat')

    def _update(self, action, **change):
        if action not in ACTIONS:
            raise ValueError(f'unknown motion action: {action}')
        return MotionScore(tuple(replace(b, **change) if b.action == action else b for b in self.beats))

    def retime(self, action, seconds):
        return self._update(action, seconds=seconds)

    def repeat(self, action, cycles):
        return self._update(action, cycles=cycles)

    def span(self, action):
        start = 0.
        for b in self.beats:
            end = start + b.seconds * b.cycles
            if b.action == action:
                return start, end
            start = end
        raise ValueError(f'unknown motion action: {action}')

    @property
    def duration(self):
        return self.span('recover')[1]


@dataclass(frozen=True)
class Contact:
    action: str
    role: str
    point: tuple
    start: float
    end: float


@dataclass(frozen=True)
class Motion:
    score: MotionScore
    proportions: ProfileProportions
    contacts: tuple
    flights: tuple
    tracks: tuple

    @property
    def fist_target(self):
        return next(c.point for c in self.contacts if c.role == 'arm.near.hand')

    def apply(self, actor, *, start=0):
        """Replace only body tracks, after validating the entire local change."""
        scene = actor._scene
        if not _finite(start) or start < 0 or start + self.score.duration > scene.duration:
            raise ValueError('motion outside the scene')
        for side in SIDES:
            shoulder = scene._nodes[actor.node_id(f'arm.{side}.shoulder')]['motion']
            offset = .08 if side == 'near' else .26
            expected = offset*self.proportions.torso_width, -.86*self.proportions.torso_length
            if any(len(shoulder[a]) != 1 or shoulder[a][0][1] != v for a, v in zip('xy', expected)):
                raise ValueError('proportions do not match: shoulder frame')
            for kind in ('arm', 'leg'):
                node = scene._nodes[actor.node_id(f'{kind}.{side}.target')]
                if tuple(node['arm']['lengths']) != getattr(self.proportions, kind+'_lengths'):
                    raise ValueError('proportions do not match: '+kind)
        draft = deepcopy(scene)
        for role, channel, keys in self.tracks:
            draft.set_keyframes(actor.node_id(role), channel,
                                [(start+t, value, 'linear') for t, value in keys])
        scene._nodes = draft._nodes


def _vector(length, angle):
    return length*cos(radians(angle)), length*sin(radians(angle))


def _arm(p, upper, lower):
    a, b = p.arm_lengths
    x, y = _vector(a, upper)
    dx, dy = _vector(b, lower)
    return x+dx, y+dy, lower


# Upper arm and forearm headings in the shoulder frame, +Y down.
_REST = ((99, 67), (117, 83))
_GUARD = ((61, -51), (47, -65))


def _blend(first, last, u):
    return tuple(tuple(mix(x, y, u) for x, y in zip(a, b)) for a, b in zip(first, last))


def _swing(drive, effort):
    return tuple((90-25*d+16*effort, 60-42*d-40*effort) for d in (drive, -drive))


def _stationary(p, x, action, u):
    n = sum(p.leg_lengths)
    base = -24-.936*n
    hands = _REST
    lean = 5.
    if action in ('squat', 'rise'):
        depth = ramp(u, 0, 1) if action == 'squat' else 1-ramp(u, 0, 1)
        hands = _blend(_REST if action == 'squat' else _GUARD, ((25, -9), (33, -8)), depth)
        lean += 25*depth
        return (x-.14*n*depth, base+.39*n*depth), lean, hands
    if action in ('punch', 'recover'):
        load = ramp(u, 0, .45) if action == 'punch' else 1-ramp(u, .5, 1)
        reach = ramp(u, .45, .8) if action == 'punch' else 1-ramp(u, 0, .42)
        hands = _blend(_GUARD, ((103, -4), (52, -58)), load)
        hands = _blend(hands, ((-4, -21), (78, -42)), reach)
        lean += 15*reach-4*load
        if action == 'recover':
            hands = _blend(hands, _REST, ramp(u, .52, 1))
        return (x+n*(.092*reach-.035*load), base+.045*n*load), lean, hands
    raise ValueError(action)


def compile_motion(score, proportions, *, origin_x=100, floor_y=625):
    """Bake one score in the instance's local space without mutating a scene."""
    if not all(map(_finite, (origin_x, floor_y))):
        raise ValueError('invalid origin or floor')
    if sum(b.cycles for b in score.beats[:2]) > 7:
        raise ValueError('motion exceeds 256 keys per channel')
    p = proportions
    n = sum(p.leg_lengths)
    tracks, contacts, flights = {}, [], []

    def key(t, role, axis, value):
        track = tracks.setdefault((role, axis), {})
        track[t] = round(value, 7)
        if len(track) > 256:
            raise ValueError('motion exceeds 256 keys per channel')

    def sample(t, hip, lean, arms, boots):
        key(t, 'hip', 'x', hip[0]); key(t, 'hip', 'y', hip[1]+floor_y)
        key(t, 'torso', 'rotation', lean); key(t, 'head', 'rotation', -.78*lean)
        for side, arm, boot in zip(SIDES, arms, boots):
            ax, ay = boot.ankle
            wx, wy, heading = _arm(p, *arm)
            for axis, wrist, ankle in zip('xy', (wx, wy), (ax, ay+floor_y)):
                key(t, f'leg.{side}.target', axis, ankle)
                key(t, f'arm.{side}.target', axis, wrist)
            key(t, f'leg.{side}.boot', 'rotation', boot.pitch)
            key(t, f'arm.{side}.hand', 'rotation', heading)

    def plant(action, side, mark, x, start, end):
        offset = SOLE_HEEL if mark == 'heel' else SOLE_TOE
        contacts.append(Contact(action, f'leg.{side}.{mark}', (x+offset[0], floor_y), start, end))

    x = origin_x
    for beat in score.beats[:2]:
        action = beat.action
        a, b = score.span(action)
        count = 2*beat.cycles
        for i in range(count):
            step = Stride(x, n, i % 2, action == 'run', action == 'run' and i > 0)
            def time(u):
                return b if i+u == count else a+(b-a)*((i+u)/count)
            for side, mark, anchor, first, last in step.plants():
                plant(action, side, mark, anchor, time(first), time(last))
            if step.flight:
                flights.append(tuple(time(v) for v in step.flight))
            for u in step.samples():
                hip, lean, drive, effort = step.body(u)
                sample(time(u), hip, lean, _swing(drive, effort), step.feet(u))
            x += step.travel

    leading, trailing = x+.245*n, x-.245*n
    boots = (Boot(leading), Boot(trailing))
    for action in ACTIONS[2:]:
        a, b = score.span(action)
        def time(u):
            return b if u == 1 else a+(b-a)*u
        for side, boot in zip(SIDES, boots):
            for mark in ('heel', 'toe'):
                start = 0 if action != 'brake' else (.18 if side == 'near' and mark == 'toe' else
                                                      .5 if side == 'far' else 0)
                plant(action, side, mark, boot.x, time(start), b)
        for u in phase_samples(.18, .42, .45, .5, .52, .8):
            if action == 'brake':
                w = ramp(u, 0, .5)
                feet = (Boot(leading, HEEL*(1-ramp(u, 0, .18))),
                        swing(Boot(trailing+.10*n, TOE, .115*n), boots[1], min(1., 2*u), 0))
                hip = (x+.065*n*sin(pi*u), -24-.936*n+.052*n*sin(pi*u))
                sample(time(u), hip, 5-7*sin(pi*u), _blend(_swing(-1, 0), _REST, w), feet)
            else:
                hip, lean, arms = _stationary(p, x, action, u)
                sample(time(u), hip, lean, arms, boots)
        if action == 'punch':
            wx, wy, _ = _arm(p, *arms[0])
            dx, dy = wx+.08*p.torso_width, wy-.86*p.torso_length
            c, s = _vector(1, lean)
            point = hip[0]+dx*c-dy*s, floor_y+hip[1]+dx*s+dy*c
            contacts.append(Contact(action, 'arm.near.hand', point, time(.8), b))
    curves = tuple((role, axis, tuple(keys.items())) for (role, axis), keys in tracks.items())
    return Motion(score, p, tuple(contacts), tuple(flights), curves)
