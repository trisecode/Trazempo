"""Pick, carry and place a prop with one hand, without jumps (v0.11 T3).

The wrist follows an authored world-space path; the prop root is keyed to the
same path minus the grip offset while held, and holds still before grip and
after release. Because both tracks share the path keys, contact is continuous
at every phase boundary by construction. Targets are shoulder-local, so the
path is converted through the instance placement before keying.
"""

from .props import HAND_POSES, apply_hand_pose

_PHASES = ('reach', 'grip', 'lift', 'place', 'release', 'end')


def _root_placement(scene, actor):
    node = next(n for n in scene.snapshot()['nodes'] if n['id'] == actor.root_id)
    motion = node['motion']
    return (motion['x'][0][1], motion['y'][0][1]), motion['scale'][0][1]


def _shoulder_local(proportions, side):
    return ((0.08 if side == 'near' else 0.26) * proportions.torso_width,
            -0.86 * proportions.torso_length)


def pick_and_place(scene, actor, prop, proportions, *, grip='right', rest, place,
                   times, lift=120.0, side='near'):
    """Key wrist, hand pose and prop root for one pick-carry-place cycle.

    ``times`` maps reach/grip/lift/place/release/end to increasing seconds.
    ``rest`` and ``place`` are prop-root world positions. Returns the shared
    wrist world path keys for inspection and testing.
    """
    order = [times[name] for name in _PHASES]
    if order != sorted(order) or len(set(order)) != len(order):
        raise ValueError('phase times must strictly increase')
    if grip not in prop.grips:
        raise ValueError(f'unknown grip: {grip}')
    if lift <= 0:
        raise ValueError('lift must be positive')
    offset = prop.grips[grip]
    (rx, ry), scale = _root_placement(scene, actor)
    shoulder = _shoulder_local(proportions, side)
    neutral = proportions.neutral_targets()[f'arm.{side}.target']
    neutral_world = (rx + scale * (shoulder[0] + neutral[0]),
                     ry + scale * (shoulder[1] + neutral[1]))
    grip_at_rest = (rest[0] + offset[0], rest[1] + offset[1])
    grip_at_place = (place[0] + offset[0], place[1] + offset[1])
    path = [
        (0.0, neutral_world),
        (times['reach'], neutral_world),
        (times['grip'], grip_at_rest),
        (times['lift'], (grip_at_rest[0], grip_at_rest[1] - lift)),
        (times['place'], (grip_at_place[0], grip_at_place[1] - lift)),
        (times['release'], grip_at_place),
        (times['end'], neutral_world),
    ]
    target_keys = [(t, ((x - rx) / scale - shoulder[0], (y - ry) / scale - shoulder[1]), 'linear')
                   for t, (x, y) in path]
    target_keys[0] = (0.0, target_keys[0][1], 'hold')
    scene.set_keyframes(actor.node_id(f'arm.{side}.target'), 'x',
                        [(t, v[0], c) for t, v, c in target_keys])
    scene.set_keyframes(actor.node_id(f'arm.{side}.target'), 'y',
                        [(t, v[1], c) for t, v, c in target_keys])
    prop_keys = [(0.0, rest, 'hold'), (times['grip'], rest, 'linear')]
    prop_keys += [(t, (x - offset[0], y - offset[1]), 'linear')
                  for t, (x, y) in path if times['grip'] < t < times['release']]
    prop_keys.append((times['release'], place, 'hold'))
    scene.set_keyframes(prop.root_id, 'x', [(t, v[0], c) for t, v, c in prop_keys])
    scene.set_keyframes(prop.root_id, 'y', [(t, v[1], c) for t, v, c in prop_keys])
    apply_hand_pose(scene, actor, side, 'open', 0.0)
    apply_hand_pose(scene, actor, side, 'grip', times['grip'])
    apply_hand_pose(scene, actor, side, 'release', times['release'])
    return path


def sample_keys(keys, t):
    """Stateless piecewise evaluation of (time, value, curve) scalar keys."""
    if t <= keys[0][0]:
        return keys[0][1]
    for (t0, v0, c0), (t1, v1, _) in zip(keys, keys[1:]):
        if t <= t1:
            if c0 == 'hold':
                return v0
            w = (t - t0) / (t1 - t0)
            return v0 + (v1 - v0) * w
    return keys[-1][1]