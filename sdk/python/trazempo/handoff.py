"""Hand a prop from one character to another through a shared grip (v0.11 T7).

The giver holds grip A (the prop's ``left`` grip) and carries the prop to an
exchange point between the two shoulders; the receiver approaches grip B (the
``right`` grip) so that during ``[share0, share1]`` both wrists hold the SAME
single prop node — none is ever duplicated. The prop root is static through
the whole shared interval, and control transfers exactly once at
``transfer``: the giver's pose releases, the receiver's pose grips. Before
``share0`` the prop follows the giver's wrist path; afterwards it follows the
receiver's path to rest. Because the wrist and prop tracks share their path
keys, contact is continuous at every phase boundary by construction, and
``manipulation.sample_keys`` evaluation stays stateless for reverse seeks.
Targets are shoulder-local, so each path is converted through the instance
placement before keying. Both characters use their near arm.
"""

from math import hypot

from .manipulation import _root_placement, _shoulder_local
from .props import HAND_POSES

_PHASES = ('reach', 'grip', 'share0', 'transfer', 'share1', 'rest', 'end')
_LIFT = 120.0
_RISE = 60.0
_HAND = 'near'


def _neutral_world(proportions, root, scale):
    (rx, ry), s = root, scale
    shoulder = _shoulder_local(proportions, _HAND)
    neutral = proportions.neutral_targets()[f'arm.{_HAND}.target']
    return (rx + s * (shoulder[0] + neutral[0]), ry + s * (shoulder[1] + neutral[1]))


def _target_local(point, root, scale, shoulder):
    (rx, ry), s = root, scale
    return ((point[0] - rx) / s - shoulder[0], (point[1] - ry) / s - shoulder[1])


def hand_over(scene, giver, receiver, prop, proportions_g, proportions_r, times,
              giver_at, receiver_at, scale):
    """Key both wrists, hand poses and the prop root for one handoff.

    ``times`` maps reach/grip/share0/transfer/share1/rest/end to increasing
    seconds. ``giver_at`` and ``receiver_at`` are prop-root world stations;
    the prop's instantiation point must equal ``giver_at``. Each body's root
    placement and scale are read from the scene snapshot. ``scale`` is a
    world-unit multiplier for path geometry: the giver lifts by ``120*scale``
    before carrying to the exchange root, which sits ``60*scale`` above
    ``giver_at`` at the midpoint of the two shoulder world x positions.
    Returns the world paths and exchange root for inspection and testing.
    """
    if set(times) != set(_PHASES):
        raise ValueError(f'times must map exactly {", ".join(_PHASES)}')
    order = [times[name] for name in _PHASES]
    if order != sorted(order) or len(set(order)) != len(order):
        raise ValueError('phase times must strictly increase')
    if isinstance(scale, bool) or not isinstance(scale, (int, float)) or scale <= 0:
        raise ValueError('scale must be positive')
    grips = prop.grips
    if 'left' not in grips or 'right' not in grips:
        raise ValueError('prop needs left and right grips for a handoff')
    if tuple(prop.at) != tuple(giver_at):
        raise ValueError(f'prop rests at {tuple(prop.at)}, not giver_at {tuple(giver_at)}')
    left, right = grips['left'], grips['right']
    lift = _LIFT * scale
    rise = _RISE * scale
    g_root, g_scale = _root_placement(scene, giver)
    r_root, r_scale = _root_placement(scene, receiver)
    g_shoulder = _shoulder_local(proportions_g, _HAND)
    r_shoulder = _shoulder_local(proportions_r, _HAND)

    station_a = (giver_at[0] + left[0], giver_at[1] + left[1])
    apex_a = (station_a[0], station_a[1] - lift)
    apex_t = (times['grip'] + times['share0']) / 2
    exchange = ((g_root[0] + g_scale * g_shoulder[0] + r_root[0] + r_scale * r_shoulder[0]) / 2,
                giver_at[1] - rise)
    exchange_a = (exchange[0] + left[0], exchange[1] + left[1])
    exchange_b = (exchange[0] + right[0], exchange[1] + right[1])
    rest_b = (receiver_at[0] + right[0], receiver_at[1] + right[1])
    for label, proportions, point, root, body_scale, shoulder in (
            ('giver', proportions_g, exchange_a, g_root, g_scale, g_shoulder),
            ('receiver', proportions_r, exchange_b, r_root, r_scale, r_shoulder)):
        local = _target_local(point, root, body_scale, shoulder)
        if hypot(*local) > sum(proportions.arm_lengths):
            raise ValueError(f'{label} cannot reach the exchange grip at {point}')

    g_neutral = _neutral_world(proportions_g, g_root, g_scale)
    r_neutral = _neutral_world(proportions_r, r_root, r_scale)
    giver_path = [(0.0, g_neutral, 'hold'), (times['reach'], g_neutral, 'linear'),
                  (times['grip'], station_a, 'linear'), (apex_t, apex_a, 'linear'),
                  (times['share0'], exchange_a, 'hold'), (times['share1'], exchange_a, 'linear'),
                  (times['end'], g_neutral, 'linear')]
    receiver_path = [(0.0, r_neutral, 'hold'), (times['reach'], r_neutral, 'linear'),
                     (times['share0'], exchange_b, 'hold'), (times['share1'], exchange_b, 'linear'),
                     (times['rest'], rest_b, 'linear'), (times['end'], r_neutral, 'linear')]
    prop_path = [(0.0, tuple(giver_at), 'hold'), (times['grip'], tuple(giver_at), 'linear'),
                 (apex_t, (giver_at[0], giver_at[1] - lift), 'linear'),
                 (times['share0'], exchange, 'hold'), (times['share1'], exchange, 'linear'),
                 (times['rest'], tuple(receiver_at), 'hold'),
                 (times['end'], tuple(receiver_at), 'linear')]
    for actor, path, root, body_scale, shoulder in (
            (giver, giver_path, g_root, g_scale, g_shoulder),
            (receiver, receiver_path, r_root, r_scale, r_shoulder)):
        target_keys = [(t, _target_local(point, root, body_scale, shoulder), curve)
                       for t, point, curve in path]
        scene.set_keyframes(actor.node_id(f'arm.{_HAND}.target'), 'x',
                            [(t, v[0], c) for t, v, c in target_keys])
        scene.set_keyframes(actor.node_id(f'arm.{_HAND}.target'), 'y',
                            [(t, v[1], c) for t, v, c in target_keys])
    scene.set_keyframes(prop.root_id, 'x', [(t, p[0], c) for t, p, c in prop_path])
    scene.set_keyframes(prop.root_id, 'y', [(t, p[1], c) for t, p, c in prop_path])
    # apply_hand_pose replaces the whole rotation track per call, so key each
    # hand's pose sequence in one pass from the same presets.
    def pose_keys(poses):
        return [(t, HAND_POSES[pose]['wrist_pitch'], 'hold') for t, pose in poses]
    scene.set_keyframes(giver.node_id(f'arm.{_HAND}.hand'), 'rotation',
                        pose_keys(((0.0, 'open'), (times['grip'], 'grip'),
                                   (times['transfer'], 'release'))))
    scene.set_keyframes(receiver.node_id(f'arm.{_HAND}.hand'), 'rotation',
                        pose_keys(((0.0, 'open'), (times['transfer'], 'grip'))))
    return {'giver': [(t, p) for t, p, _ in giver_path],
            'receiver': [(t, p) for t, p, _ in receiver_path],
            'prop': [(t, p) for t, p, _ in prop_path],
            'exchange': exchange}
