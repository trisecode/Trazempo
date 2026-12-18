"""Author profile reach compensation as ordinary v3 graph tracks.

The animator supplies balance poses and contact timing. This module only chooses
among supplied poses and converts rigid landmarks to controller targets; Rust
still solves both links, joint limits, and the socket transforms.
"""

from bisect import bisect_right
from dataclasses import dataclass
from math import ceil, cos, dist, hypot, isfinite, radians, sin, sqrt
from typing import Iterable, Optional, Sequence

from .graph import SceneGraph

Point = tuple[float, float]
SOLE_HEEL: Point = (-22, 24)
SOLE_TOE: Point = (47, 24)


@dataclass(frozen=True)
class BodyPose:
    hip: Point
    lean: float = 0             # torso pitch from standing, clockwise degrees
    shoulder: Point = (0, 0)    # active shoulder translation in torso space


@dataclass(frozen=True)
class PalmPose:
    point: Point                 # world-space contact marker, not the wrist
    pitch: float                # world-space degrees


@dataclass(frozen=True)
class Step:
    """World-space step by the near boot; all times are seconds.

    Keep both boots flat until `roll`. The weight transfer must be in place by
    `loaded`, strictly before `roll`. Roll around the old toe until `toe_off`,
    swing without an anchor, strike with the new heel, then settle the new sole.
    """

    loaded: float
    roll: float
    toe_off: float
    heel_strike: float
    flat: float
    landing_heel: Point
    lift: float = 52
    toe_pitch: float = 24
    heel_pitch: float = -14


def _offset(point: Point, local: Point, angle: float, sign: int = 1) -> Point:
    c, s = cos(radians(angle)), sin(radians(angle))
    x, y = local
    return point[0] + sign * (x*c - y*s), point[1] + sign * (x*s + y*c)


def reach_pose(palm: PalmPose, candidates: Iterable[BodyPose], *, shoulder: Point,
               lengths: Point, limits: Point, palm_offset: Point, reserve: float = 2) -> BodyPose:
    """First admissible body pose in caller-defined order (e.g. neutral, lean, step).

    Use only the radial envelope of a fixed-length limb and leave `reserve`
    pixels at either limit. This filters end poses, not transitions or balance.
    It does not compute any joint position or project unreachable targets.
    """
    a, b = lengths
    low, high = limits
    if not (all(map(isfinite, (a, b, low, high, reserve))) and a > 0 and b > 0
            and 0 <= low < high <= 180 and reserve >= 0):
        raise ValueError('expected positive lengths, increasing limits within [0, 180], and nonnegative reserve')

    def radius(interior):
        return hypot(a-b, 2*sqrt(a*b)*sin(radians(interior)/2))

    inner, outer = radius(low) + reserve, radius(high) - reserve
    wrist = _offset(palm.point, palm_offset, palm.pitch, -1)
    for pose in candidates:
        root = _offset(pose.hip, _offset(shoulder, pose.shoulder, 0), pose.lean)
        if inner <= dist(root, wrist) <= outer:
            return pose
    raise ValueError('no candidate body pose reaches the palm target')


def _ease(u):
    return u*u*(3 - 2*u)


def _mix(a, b, u):
    return a + (b-a)*u


def _point(a, b, u):
    return _mix(a[0], b[0], u), _mix(a[1], b[1], u)


def _track(keys, duration):
    times, values = zip(*keys) if keys else ((), ())
    if (not times or times[0] != 0 or not all(isfinite(t) for t in times)
            or times[-1] > duration or any(a >= b for a, b in zip(times, times[1:]))):
        raise ValueError('reach keys must start at zero and increase within the scene')

    def sample(t):
        i = bisect_right(times, t) - 1
        if i == len(times) - 1:
            return values[i], values[i], 0
        return values[i], values[i+1], _ease((t-times[i])/(times[i+1]-times[i]))

    return sample


def _boot(t, heel, step):
    """Return the ankle and independent pitch from an oriented sole anchor."""
    if step is None or t <= step.roll:
        return _offset(heel, SOLE_HEEL, 0, -1), 0
    if t <= step.toe_off:
        toe = heel[0] + SOLE_TOE[0] - SOLE_HEEL[0], heel[1]
        pitch = step.toe_pitch * _ease((t-step.roll)/(step.toe_off-step.roll))
        return _offset(toe, SOLE_TOE, pitch, -1), pitch
    if t < step.heel_strike:
        start, _ = _boot(step.toe_off, heel, step)
        end = _offset(step.landing_heel, SOLE_HEEL, step.heel_pitch, -1)
        u = _ease((t-step.toe_off)/(step.heel_strike-step.toe_off))
        x, y = _point(start, end, u)
        return (x, y - step.lift*4*u*(1-u)), _mix(step.toe_pitch, step.heel_pitch, u)
    if t < step.flat:
        pitch = step.heel_pitch * (1 - _ease((t-step.heel_strike)/(step.flat-step.heel_strike)))
        return _offset(step.landing_heel, SOLE_HEEL, pitch, -1), pitch
    return _offset(step.landing_heel, SOLE_HEEL, 0, -1), 0


def _linear_keys(times, values):
    # Keep both ends of each constant run, but not every identical interior key.
    return [(t, v, 'linear') for i, (t, v) in enumerate(zip(times, values))
            if i == 0 or i == len(times)-1 or not values[i-1] == v == values[i+1]]


def author_reach(scene: SceneGraph, ids: dict[str, str], *,
                 body: Sequence[tuple[float, BodyPose]], palm: Sequence[tuple[float, PalmPose]],
                 palm_offset: Point, support_heel: Point, swing_heel: Point,
                 step: Optional[Step] = None, marker: Optional[str] = None) -> None:
    """Compile timed poses for a +X facing profile on a flat floor.

    Use unscaled instance coordinates. `hip` directly owns `torso` and the two
    parent-space leg controllers; `shoulder` is a translation-only group in
    `torso` that owns `near_arm`. `near_hand` and the boots use position-only
    wrist sockets. The caller owns the resting far arm. If supplied, `marker`
    is a scene-root group for the requested palm point. Tracks replace only the
    named controls. Re-bake when changing body timing to preserve exact intent.
    """
    body_at = _track(body, scene.duration)
    palm_at = _track(palm, scene.duration)
    if support_heel[1] != swing_heel[1]:
        raise ValueError('the boots must start on the same floor')
    step_times = ()
    if step:
        step_times = (step.loaded, step.roll, step.toe_off, step.heel_strike, step.flat)
        if not (0 <= step.loaded < step.roll < step.toe_off < step.heel_strike < step.flat <= scene.duration
                and isfinite(step.lift) and step.lift > 0 and 0 < step.toe_pitch <= 45
                and -45 <= step.heel_pitch < 0 and step.landing_heel[1] == swing_heel[1]):
            raise ValueError('step needs ordered contact times, positive lift, and a landing on the same floor')
    # Subdivide the rigid nonlinear transforms, but keep source beat times exact.
    rate = scene.fps
    times = sorted({i/rate for i in range(ceil(scene.duration*rate))}
                   | {t for t, _ in body} | {t for t, _ in palm} | set(step_times))
    wrist, hand_pitch = [], []
    for t in times:
        a, b, u = body_at(t)
        hip, lean = _point(a.hip, b.hip, u), _mix(a.lean, b.lean, u)
        if step and step.loaded <= t <= step.toe_off:
            # A drawing/authoring proxy, not a dynamics or center-of-mass solve.
            x, _ = _offset(hip, (0, -75), lean)
            if not support_heel[0] + 8 <= x <= support_heel[0] + SOLE_TOE[0]-SOLE_HEEL[0] - 8:
                raise ValueError('move the body over the support sole before toe roll')
        p, q, v = palm_at(t)
        pitch = _mix(p.pitch, q.pitch, v)
        world = _offset(_point(p.point, q.point, v), palm_offset, pitch, -1)
        local = _offset((0, 0), (world[0]-hip[0], world[1]-hip[1]), -lean)
        wrist.append(_offset(local, _point(a.shoulder, b.shoulder, u), 0, -1))
        hand_pitch.append(pitch - lean)

    def eased_point(node, keys):
        for i, axis in enumerate('xy'):
            scene.set_keyframes(node, axis, [(t, v[i], 'ease_in_out') for t, v in keys])

    eased_point(ids['hip'], [(t, pose.hip) for t, pose in body])
    eased_point(ids['shoulder'], [(t, pose.shoulder) for t, pose in body])
    scene.set_keyframes(ids['torso'], 'rotation', [(t, p.lean, 'ease_in_out') for t, p in body])
    if marker is not None:
        eased_point(marker, [(t, pose.point) for t, pose in palm])
    for i, axis in enumerate('xy'):
        scene.set_keyframes(ids['near_arm'], axis, _linear_keys(times, [p[i] for p in wrist]))
    scene.set_keyframes(ids['near_hand'], 'rotation', _linear_keys(times, hand_pitch))

    for side, heel, phases in (('far', support_heel, None), ('near', swing_heel, step)):
        samples = [_boot(t, heel, phases) for t in times] if phases else [_boot(0, heel, None)]
        # Interpolating ankle translations traces a chord while the sole rotates.
        # The second derivative bound r*dtheta^2/8 prevents chord penetration
        # even between baked contacts. Drift from the guard is subpixel in T5.
        radius = max(hypot(*SOLE_HEEL), hypot(*SOLE_TOE))
        pitch = [p for _, p in samples]
        guard = [radius*radians(b-a)**2/8 for a, b in zip(pitch, pitch[1:])]
        ankle = [(x, y - max(a, b)) for ((x, y), _), a, b in zip(samples, [0, *guard], [*guard, 0])]
        boot_times = times if phases else [0]
        scene.set_leg_targets(ids[f'{side}_leg'], _linear_keys(boot_times, ankle))
        scene.set_keyframes(ids[f'{side}_boot'], 'rotation', _linear_keys(boot_times, pitch))
