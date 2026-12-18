"""Reuse a T5 score on fixed-length profile rigs, with reach diagnostics."""
from __future__ import annotations

from dataclasses import dataclass, replace
from math import hypot

from .gait import SIDES, mix, ramp
from .motions import Motion, MotionScore, _finite, compile_motion
from .reach import Point, _offset
from .rig import ProfileProportions, _ELBOW_LIMITS, _KNEE_LIMITS, _radius

__all__ = ['RetargetIssue', 'RetargetedMotion', 'retarget_motion']
_WRIST = 'arm.near.target'
_HAND = 'arm.near.hand'


@dataclass(frozen=True)
class RetargetIssue:
    """Worst distance outside the allowed joint envelope for one controller."""

    role: str
    time: float
    distance: float
    limits: Point


@dataclass(frozen=True)
class RetargetedMotion:
    """Inspect the authored motion, its source actions, and any changed channels."""

    motion: Motion
    overrides: tuple[tuple[str, str, str], ...]
    issues: tuple[RetargetIssue, ...]

    @property
    def reused_actions(self) -> tuple[str, ...]:
        return tuple(beat.action for beat in self.motion.score.beats)

    def apply(self, actor, *, start=0):
        """Apply to a matching profile instance only if no pose issue was found."""
        if self.issues:
            issue = self.issues[0]
            lo, hi = issue.limits
            raise ValueError(f'retarget requires a pose adjustment: {issue.role} at '
                             f'{issue.time:.6f}s ({issue.distance:.3f} px outside [{lo:.3f}, {hi:.3f}])')
        self.motion.apply(actor, start=start)


def _curve_map(motion):
    return {(role, axis): dict(keys) for role, axis, keys in motion.tracks}


def _fist_override(motion, target):
    """Transport one local-space contact displacement along the baked wrist curve."""
    hit = next(c for c in motion.contacts if c.role == _HAND)
    if target == hit.point:
        return motion, ()

    base = _curve_map(motion)
    pitch = base['torso', 'rotation']
    begin = motion.score.span(hit.action)[0]
    end = motion.score.duration
    delta = tuple(x-y for x, y in zip(target, hit.point))
    correction = {}
    for t, lean in pitch.items():
        # No new timing keys, no change to the body, feet, or hand pitch.
        w = ramp(t, begin, hit.start) if t <= hit.end else 1-ramp(t, hit.end, end)
        correction[t] = _offset((0, 0), (delta[0]*w, delta[1]*w), -lean)

    overrides = []
    tracks = []
    for role, axis, keys in motion.tracks:
        if role == _WRIST:
            i = 'xy'.index(axis)
            changed = tuple((t, v + correction[t][i]) for t, v in keys)
            for beat in motion.score.beats:
                a, b = motion.score.span(beat.action)
                if any(a <= t <= b and v != base[role, axis][t] for t, v in changed):
                    overrides.append((beat.action, role, axis))
            keys = changed
        tracks.append((role, axis, keys))
    contacts = tuple(replace(c, point=target) if c is hit else c for c in motion.contacts)
    overrides = tuple(sorted(overrides, key=lambda row: (motion.score.span(row[0])[0], *row[1:])))
    return replace(motion, tracks=tuple(tracks), contacts=contacts), overrides


def _reach_issues(motion):
    """Check each linear root-to-target segment, not just the baked poses."""
    curves = _curve_map(motion)
    p = motion.proportions
    hip_x, hip_y = curves['hip', 'x'], curves['hip', 'y']
    for kind, angles in (('arm', _ELBOW_LIMITS), ('leg', _KNEE_LIMITS)):
        lengths = getattr(p, kind+'_lengths')
        lo, hi = limits = tuple(_radius(lengths, angle) for angle in angles)
        for side in SIDES:
            role = f'{kind}.{side}.target'
            xs, ys = curves[role, 'x'], curves[role, 'y']
            if kind == 'leg':
                # Native legs take instance-space ankles, but solve from the moving hip socket.
                hx, hy = p._leg_root(side)
                points = [(t, x-hip_x[t]-hx, ys[t]-hip_y[t]-hy) for t, x in xs.items()]
            else:
                # Wrist keys are already relative to their rotating shoulder frame.
                points = [(t, x, ys[t]) for t, x in xs.items()]
            candidates = [(t, hypot(x, y)) for t, x, y in points]
            for (a, x, y), (b, xx, yy) in zip(points, points[1:]):
                dx, dy = xx-x, yy-y
                delta2 = dx*dx + dy*dy
                if delta2:
                    u = -(x*dx + y*dy)/delta2
                    if 0 < u < 1:
                        candidates.append((mix(a, b, u), hypot(x+dx*u, y+dy*u)))

            def excess(sample):
                d = sample[1]
                return max(lo-d, d-hi)

            t, distance = max(candidates, key=excess)
            if not lo <= distance <= hi:
                yield RetargetIssue(role, t, distance, limits)


def retarget_motion(score: MotionScore, proportions: ProfileProportions, *,
                    origin_x=100, floor_y=625, fist_target: Point | None = None) -> RetargetedMotion:
    """Bake the same score for another profile; never silently clamp a target.

    The default wrist contact follows the proportions. ``fist_target=(x, y)``
    requests a fixed wrist target in unscaled instance coordinates instead.
    Read ``issues`` before applying; native sampling is still needed to check
    world contact, balance, and any custom transforms or stretch settings.
    """
    if fist_target is not None:
        if (not isinstance(fist_target, (list, tuple)) or len(fist_target) != 2
                or not all(map(_finite, fist_target))):
            raise ValueError('fist_target must be a finite (x, y) point')
        fist_target = tuple(fist_target)
    motion = compile_motion(score, proportions, origin_x=origin_x, floor_y=floor_y)
    overrides = ()
    if fist_target is not None:
        motion, overrides = _fist_override(motion, fist_target)
    return RetargetedMotion(motion, overrides, tuple(_reach_issues(motion)))
