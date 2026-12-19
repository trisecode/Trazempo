"""Key a sit-and-stand cycle against a bench seat without jumps (v0.11 T6).

The root holds its standing pose, descends so the pelvis rests on the seat
surface, holds, and returns along the same path; the scale track is held so
the body never resizes. Leg targets are instance-local (hip plant space), so
each ankle track is re-keyed against the moving root to keep both feet
planted at one constant world point with the heels on the floor. Every knee
and elbow angle is checked with two-link geometry before any key is written,
so an impossible seat raises before the scene is touched.
"""

from math import acos, degrees, hypot, sqrt

from .props import PropInstance
from .rig import _ELBOW_LIMITS, _KNEE_LIMITS

__all__ = ['KNEE_LIMITS', 'ELBOW_LIMITS', 'HIP_OVER_SEAT', 'KNEE_REACH', 'LAP',
           'SOLE_DROP', 'sit_and_stand', 'stand_x_for']

PHASES = ('start', 'seated', 'rise', 'end')
KNEE_LIMITS = _KNEE_LIMITS
ELBOW_LIMITS = _ELBOW_LIMITS
HIP_OVER_SEAT = 0.5    # seated hips rest half a world thigh above the seat surface
KNEE_REACH = 0.45      # the seated near knee reaches this fraction of the thigh forward
LAP = 0.5              # wrists rest halfway along the thigh from hip to knee
SOLE_DROP = 24         # the flat heel landmark sits 24 unscaled px below the ankle


def _pair(value, what):
    if (not isinstance(value, (tuple, list)) or len(value) != 2 or
            any(type(v) not in (int, float) or isinstance(v, bool) for v in value)):
        raise ValueError(f'{what} must be two numbers')
    return float(value[0]), float(value[1])


def _interior(lengths, dx, dy, limits, what):
    """Interior joint angle in degrees for links ``lengths`` reaching (dx, dy)."""
    a, b = lengths
    r = hypot(dx, dy)
    cos_angle = (a * a + b * b - r * r) / (2 * a * b)
    angle = degrees(acos(max(-1.0, min(1.0, cos_angle))))
    if not limits[0] <= angle <= limits[1]:
        raise ValueError(f'{what} angle {angle:.1f} deg is outside joint limits {limits}')
    return angle


def _knee_point(hip, ankle, thigh, shin):
    """Two-link knee vertex, forward of the hip-ankle line for a profile body."""
    dx, dy = ankle[0] - hip[0], ankle[1] - hip[1]
    d = hypot(dx, dy)
    ux, uy = dx / d, dy / d
    along = (thigh * thigh - shin * shin + d * d) / (2 * d)
    h = sqrt(max(thigh * thigh - along * along, 0.0))
    return (hip[0] + along * ux + h * uy, hip[1] + along * uy - h * ux)


def stand_x_for(seat, proportions, scale):
    """Standing root x that parks the seated hips on the seat centre.

    The seated root slides back one standing stride minus the seated knee
    reach, so the near foot keeps its world spot between both poses.
    """
    seat_x, _ = _pair(seat, 'seat point')
    neutral_x = proportions.neutral_targets()['leg.near.target'][0]
    hip_x = proportions._leg_root('near')[0]
    return seat_x + scale * (hip_x + KNEE_REACH * proportions.leg_lengths[0] - neutral_x)


def sit_and_stand(scene, actor, bench_prop, proportions, times, root_at, scale, *, arms='knees'):
    """Key one sit-down, seated hold and stand-up for a profile character.

    ``bench_prop`` is a bench ``PropInstance`` or a seat world point ``(x, y)``
    on the seat surface. ``times`` maps ``start/seated/rise/end`` to strictly
    increasing seconds inside the scene. ``root_at`` is the standing root
    world position, expected at the straight-leg height ``floor - scale *
    sum(leg_lengths)`` so the derived floor matches the stage. ``scale`` keys
    the root scale as a hold. ``arms='knees'`` rests both hands on the thighs
    toward the knees; ``arms=None`` leaves the arm targets untouched. Returns
    the chosen placement for inspection: seat, seat offset, floor, roots,
    constant ankle world points and the standing/seated knee angles.
    """
    if arms not in ('knees', None):
        raise ValueError(f'unknown arms option: {arms!r}')
    if isinstance(scale, bool) or type(scale) not in (int, float) or not scale > 0:
        raise ValueError('scale must be a positive number')
    if isinstance(bench_prop, PropInstance):
        try:
            seat = bench_prop.support_world('seat')
        except KeyError:
            raise ValueError(f'prop {bench_prop.root_id!r} has no seat support') from None
    else:
        seat = _pair(bench_prop, 'bench seat')
    (root_x0, root_y0), = (_pair(root_at, 'standing root'),)
    missing = [name for name in PHASES if name not in times]
    unknown = [name for name in times if name not in PHASES]
    order = [times[name] for name in PHASES if name in times]
    if (missing or unknown or len(order) != len(PHASES)
            or any(isinstance(t, bool) or type(t) not in (int, float) for t in order)
            or order != sorted(order) or len(set(order)) != len(order)):
        raise ValueError(f'times must map {PHASES} to strictly increasing seconds')
    if not 0 < order[0] or not scene.duration > 0 or order[-1] > scene.duration:
        raise ValueError('phase times must stay inside (0, scene duration]')

    thigh, shin = proportions.leg_lengths
    neutral = proportions.neutral_targets()
    stance = {side: neutral[f'leg.{side}.target'][0] for side in ('near', 'far')}
    hip_x = {side: proportions._leg_root(side)[0] for side in ('near', 'far')}

    # Standing pose: heels flat on the floor derived from the straight-leg root.
    floor_y = root_y0 + scale * (thigh + shin)
    ankle_y_world = floor_y - scale * SOLE_DROP
    stand_target = {side: (stance[side], (ankle_y_world - root_y0) / scale)
                    for side in ('near', 'far')}
    knees = {'standing': {}, 'seated': {}}
    for side in ('near', 'far'):
        knees['standing'][side] = _interior(
            (thigh, shin), stand_target[side][0] - hip_x[side], stand_target[side][1],
            KNEE_LIMITS, f'standing {side} knee')

    # Seated pose: hips on the seat, the near foot keeps its world spot.
    seat_x, seat_y = seat
    seat_offset = HIP_OVER_SEAT * scale * thigh
    root_y1 = seat_y - seat_offset
    root_x1 = root_x0 + scale * (stance['near'] - hip_x['near'] - KNEE_REACH * thigh)
    ankle = {}
    for side in ('near', 'far'):
        target = ((stance[side] * scale + root_x0 - root_x1) / scale,
                  (ankle_y_world - root_y1) / scale)
        knees['seated'][side] = _interior(
            (thigh, shin), target[0] - hip_x[side], target[1],
            KNEE_LIMITS, f'seated {side} knee')
        ankle[side] = target

    start, seated, rise, end = order
    root_keys = [(0.0, root_x0, 'hold'), (start, root_x0, 'linear'),
                 (seated, root_x1, 'hold'), (rise, root_x1, 'linear'), (end, root_x0, 'linear')]
    for axis, base in (('x', root_x0), ('y', root_y0)):
        keys = [(0.0, base, 'hold'), (start, base, 'linear'),
                (seated, root_y1 if axis == 'y' else root_x1, 'hold'),
                (rise, root_y1 if axis == 'y' else root_x1, 'linear'),
                (end, base, 'linear')]
        scene.set_keyframes(actor.root_id, axis, keys)
    scene.set_keyframes(actor.root_id, 'scale', [(0.0, scale, 'hold')])

    for side in ('near', 'far'):
        stand, seat_target = stand_target[side], ankle[side]
        keys = [(0.0, stand, 'hold'), (start, stand, 'linear'),
                (seated, seat_target, 'hold'), (rise, seat_target, 'linear'),
                (end, stand, 'linear')]
        scene.set_leg_targets(actor.node_id(f'leg.{side}.target'), keys)

    if arms == 'knees':
        for side in ('near', 'far'):
            hip = (hip_x[side], 0.0)
            knee = _knee_point(hip, (ankle[side][0], ankle[side][1]), thigh, shin)
            lap = (hip[0] + LAP * (knee[0] - hip[0]), hip[1] + LAP * (knee[1] - hip[1]))
            shoulder_x = (0.08 if side == 'near' else 0.26) * proportions.torso_width
            shoulder_y = -0.86 * proportions.torso_length
            rest = (lap[0] - shoulder_x, lap[1] - shoulder_y)
            _interior(proportions.arm_lengths, rest[0], rest[1],
                      ELBOW_LIMITS, f'seated {side} elbow')
            neutral_arm = neutral[f'arm.{side}.target']
            for axis, base, rest_value in (('x', neutral_arm[0], rest[0]),
                                           ('y', neutral_arm[1], rest[1])):
                scene.set_keyframes(actor.node_id(f'arm.{side}.target'), axis,
                                    [(0.0, base, 'hold'), (start, base, 'linear'),
                                     (seated, rest_value, 'hold'), (rise, rest_value, 'linear'),
                                     (end, base, 'linear')])

    return {'seat': seat, 'seat_offset': seat_offset, 'floor': floor_y,
            'standing_root': (root_x0, root_y0), 'seated_root': (root_x1, root_y1),
            'ankles': {side: (root_x0 + scale * stance[side], ankle_y_world)
                       for side in ('near', 'far')},
            'knees': knees}
