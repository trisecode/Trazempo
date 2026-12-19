"""Open the reference door on its hinge while one hand tracks the handle (v0.11 T5).

The door root rotates about its own origin — the group placement carried by
the ``x/y`` hold keys is the hinge — so the handle traces the strict arc
``hinge + R(angle) * (radius, -height)``. The wrist is keyed to that same
world arc, converted to shoulder-local controller targets, so contact is
exact at every sampled frame by construction. The hand grips at contact and
releases once the leaf rests at the final angle; the door stays there.
"""

from math import cos, hypot, isfinite, radians, sin

from .manipulation import _root_placement, _shoulder_local
from .props import HAND_POSES

_PHASES = ('reach', 'contact', 'open', 'release', 'end')


def _handle_world(hinge, grip, degrees):
    """Standard rotation about the hinge in y-down scene space."""
    c, s = cos(radians(degrees)), sin(radians(degrees))
    return (hinge[0] + grip[0] * c - grip[1] * s,
            hinge[1] + grip[0] * s + grip[1] * c)


def _frame_samples(scene, t0, t1):
    """Frame-aligned times strictly inside ``(t0, t1)`` so the wrist rides the arc."""
    step = 1.0 / scene.fps
    samples = []
    k = int(t0 * scene.fps) + 1
    while k * step < t1:
        t = k * step
        if t > t0 and (not samples or t - samples[-1] > 1e-9):
            samples.append(t)
        k += 1
    return samples


def open_door(scene, actor, door_prop, proportions, times, angle, *, side='near'):
    """Key the door swing and the tracking wrist for one door opening.

    ``times`` maps reach/contact/open/release/end to increasing seconds within
    the scene. ``angle`` is the signed opening in degrees: negative swings the
    leaf away from a body standing on the handle side. Returns
    ``{'wrist': world path keys, 'door': rotation keys}`` for inspection.
    """
    missing = [name for name in _PHASES if name not in times]
    if missing:
        raise ValueError(f'missing phase times: {missing}')
    order = [times[name] for name in _PHASES]
    if order != sorted(order) or len(set(order)) != len(order):
        raise ValueError('phase times must strictly increase')
    if times['end'] > scene.duration:
        raise ValueError('phase times must stay within the scene')
    if isinstance(angle, bool) or not isinstance(angle, (int, float)) or not isfinite(angle):
        raise ValueError('angle must be a finite number in degrees')
    if not 0 < abs(angle) < 180:
        raise ValueError('angle must be nonzero and less than a half turn')
    if side not in ('near', 'far'):
        raise ValueError(f'unknown hand side: {side}')
    grip = door_prop.grips.get('handle')
    if grip is None:
        raise ValueError('open_door needs a door prop with a handle grip')

    t = times
    rotation = [(0.0, 0.0, 'hold'), (t['open'], 0.0, 'linear'), (t['release'], angle, 'hold')]
    scene.set_keyframes(door_prop.root_id, 'rotation', rotation)

    (rx, ry), scale = _root_placement(scene, actor)
    shoulder = _shoulder_local(proportions, side)
    hinge, span = door_prop.at, t['release'] - t['open']
    rest = _handle_world(hinge, grip, 0.0)
    samples = [t['open'], *_frame_samples(scene, t['open'], t['release']), t['release']]
    neutral = proportions.neutral_targets()[f'arm.{side}.target']
    neutral_world = (rx + scale * (shoulder[0] + neutral[0]),
                     ry + scale * (shoulder[1] + neutral[1]))
    path = [(0.0, neutral_world, 'hold'), (t['reach'], neutral_world, 'linear'),
            (t['contact'], rest, 'linear'), (t['open'], rest, 'linear')]
    path += [(s, _handle_world(hinge, grip, angle * ((s - t['open']) / span)), 'linear')
             for s in samples[1:]]
    path.append((t['end'], neutral_world, 'linear'))

    (rx, ry), scale = _root_placement(scene, actor)
    shoulder = _shoulder_local(proportions, side)
    local = [((x - rx) / scale - shoulder[0], (y - ry) / scale - shoulder[1])
             for _, (x, y), _ in path]
    target = actor.node_id(f'arm.{side}.target')
    scene.set_keyframes(target, 'x', [(seg[0], point[0], seg[2]) for seg, point in zip(path, local)])
    scene.set_keyframes(target, 'y', [(seg[0], point[1], seg[2]) for seg, point in zip(path, local)])

    # apply_hand_pose replaces the whole track, so key the pose sequence at once.
    scene.set_keyframes(actor.node_id(f'arm.{side}.hand'), 'rotation',
                        [(when, HAND_POSES[pose]['wrist_pitch'], 'hold')
                         for pose, when in (('open', 0.0), ('grip', t['contact']),
                                            ('release', t['release']))])
    return {'wrist': path, 'door': rotation}


def actor_bbox(scene, actor, proportions, *, pad=0.0):
    """Standing silhouette envelope of a profile instance (authoring proxy).

    Axis-aligned box around the rooted body: torso width plus the near
    shoulder offset, a head allowance above the hip and the neutral sole line
    below it. An authoring guard for clearance checks, not a render measure.
    """
    (x, y), scale = _root_placement(scene, actor)
    half = scale * (0.58 * proportions.torso_width + pad)
    return (x - half,
            y - scale * (proportions.torso_length + 0.75 * proportions.torso_width),
            x + half,
            y + scale * proportions.neutral_floor_y)


def _box_distance(point, box):
    """Signed distance from a point to an axis-aligned box (negative inside)."""
    x, y = point
    x0, y0, x1, y1 = box
    if x0 <= x <= x1 and y0 <= y <= y1:
        return -min(x - x0, x1 - x, y - y0, y1 - y)
    return hypot(max(x0 - x, x - x1, 0.0), max(y0 - y, y - y1, 0.0))


def leaf_margin(door_prop, angle, box, *, steps=32):
    """Smallest signed distance (px) between the fully opened leaf and ``box``.

    The leaf is sampled along its four edges at the final angle; negative
    values mean the drawing overlaps the box. Checked at the final angle
    only: a monotonic hinge swing keeps the leaf farthest from its rest side
    there.
    """
    width, height = door_prop.definition.width, door_prop.definition.height
    hinge = door_prop.at
    corners = ((0.0, 0.0), (width, 0.0), (width, -height), (0.0, -height))
    c, s = cos(radians(angle)), sin(radians(angle))

    def world(point):
        return (hinge[0] + point[0] * c - point[1] * s,
                hinge[1] + point[0] * s + point[1] * c)

    margin = None
    for a, b in ((0, 1), (1, 2), (2, 3), (3, 0)):
        start, end = corners[a], corners[b]
        for i in range(steps + 1):
            u = i / steps
            point = world((start[0] + (end[0] - start[0]) * u,
                           start[1] + (end[1] - start[1]) * u))
            distance = _box_distance(point, box)
            margin = distance if margin is None else min(margin, distance)
    return margin
