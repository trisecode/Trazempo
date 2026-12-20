"""Rebase a production profile rig without moving its props or contact paths."""

from bisect import bisect_left
from math import ceil, cos, hypot, nextafter, radians, remainder, sin

from .objects_hands import _chain, _compact, _envelope, _forearm, _value

_HZ = 96
_POSITION_TOLERANCE = .02       # rig pixels; validated in world space by the native probe
_ANGLE_TOLERANCE = .12          # unchanged from the production hand fit


def _shoulder_frame(chain, progress):
    """Return the shoulder origin and its local +X basis in actor space."""
    x, y, a, b = 0., 0., 1., 0.
    for node in chain:
        angle = radians(_value(node, 'rotation', progress))
        scale = _value(node, 'scale', progress, 1.)
        c, s = cos(angle) * scale, sin(angle) * scale
        px, py = node.get('pivot', (0., 0.))
        x, y = (px + _value(node, 'x', progress) + c * (x - px) - s * (y - py),
                py + _value(node, 'y', progress) + s * (x - px) + c * (y - py))
        a, b = c * a - s * b, s * a + c * b
    return x, y, a, b


def _clock(nodes, duration):
    channels = [keys for node in nodes for axis, keys in node.get('motion', {}).items()
                if axis in ('x', 'y', 'rotation', 'scale')]
    # Retain authored beats even when they fall off the audit grid. Preserve
    # discontinuous holds as boundaries, not short linear interpolations.
    clock = {i / _HZ: i / _HZ / duration for i in range(ceil(duration * _HZ))}
    clock[duration] = 1.
    clock.update((p * duration, p) for keys in channels for p, _, _ in keys)
    jumps = {p * duration: p for keys in channels
             for (_, old, curve), (p, new, _) in zip(keys, keys[1:])
             if curve == 'hold' and old != new}
    times = sorted(clock)
    for t, p in jumps.items():
        before = times[bisect_left(times, t) - 1]
        clock[t - min(1e-7, (t - before) / 2)] = nextafter(p, 0.)
        clock[t] = p
    return sorted(clock.items()), sorted(jumps)


def _baked(samples, tolerance, jumps):
    start, keys = 0, []
    times = [t for t, _ in samples]
    cuts = [bisect_left(times, t) for t in jumps] + [len(samples)]
    for cut in cuts:
        chunk = samples[start:cut]
        fitted = _compact(chunk, tolerance)
        if len(fitted) == 1:
            fitted[0] = (chunk[0][0], fitted[0][1], 'hold')
        if cut != len(samples):
            # The following fitted chunk starts at the outgoing (new) pose.
            t, value, _ = fitted[-1]
            fitted[-1] = (t, value, 'hold')
        keys.extend(fitted)
        start = cut
    if len(keys) > 256:
        raise ValueError('contact rebasing exceeds the 256-key native channel budget')
    return keys


def _rebase_arm(nodes, arm_id, hand_id, actor_id, pivot_x, duration):
    arm, hand = nodes[arm_id], nodes[hand_id]
    chain = []
    for node in _chain(nodes, arm['parent']):
        if node['id'] == actor_id:
            break
        chain.append(node)
    else:
        raise ValueError(f'{arm_id} is not below {actor_id}')
    if any(any(field in node for field in ('arm', 'socket', 'facing', 'visual_link'))
           for node in chain):
        raise ValueError(f'{arm_id} requires a rigid shoulder chain inside {actor_id}')

    envelope = _envelope(arm['arm'])
    opposite = {'clockwise': 'counterclockwise', 'counterclockwise': 'clockwise'}
    bend = opposite[arm['arm']['bend']]
    flipped_arm = dict(arm['arm'], bend=bend)
    targets, angles = [], []
    clock, jumps = _clock([arm, hand, *chain], duration)
    for seconds, progress in clock:
        (wx, wy), old_tangent = _forearm(arm, progress, envelope)
        x, _, a, b = _shoulder_frame(chain, progress)
        # Compose F^-1 R F, where F is the shoulder-to-actor frame and R
        # reflects only the actor about its authored pivot. The actor root's
        # motion and any camera above it cancel out of the change of basis.
        delta_x = 2 * (pivot_x - (x + a * wx - b * wy))
        scale = hypot(a, b)
        tx, ty = wx + (a / scale) * (delta_x / scale), wy - (b / scale) * (delta_x / scale)
        targets.append((seconds, (tx, ty)))
        posed = {'arm': flipped_arm, 'motion': {'x': [(0, tx, 'hold')], 'y': [(0, ty, 'hold')]}}
        _, tangent = _forearm(posed, 0., envelope)
        angle = tangent + remainder(_value(hand, 'rotation', progress) - old_tangent, 360.)
        if angles:
            angle = angles[-1][1] + remainder(angle - angles[-1][1], 360.)
        angles.append((seconds, angle))
    wrist = [_baked([(t, point[i]) for t, point in targets], _POSITION_TOLERANCE, jumps)
             for i in range(2)]
    return bend, wrist, _baked(angles, _ANGLE_TOLERANCE, jumps)


def _transverse(commands):
    # As in the original Oro elbow fit, sleeve tucks follow the inside of the
    # bend. When changing branches, reverse transverse offsets in both poses.
    return [{key: (point[0], -point[1]) if key != 'op' else point
             for key, point in command.items()} for command in commands]


def orient_interaction(scene, actor_id):
    """Face one originally right-facing cast rig left in a detached SceneGraph.

    Run after fitting the hands/feet and before saving the comparison shot.
    Only the actor's rig is edited, in place; preserve the original by passing
    a copy. Prop/grip tracks and visual-link topology are left alone. Uses the
    production cast's fixed-length limbs and hand-fit motion curves.
    Flat contacts hold the same ankles; step/turn choreography is not authored
    by this static-profile helper.
    """
    nodes = {node['id']: node for node in scene.snapshot()['nodes']}
    root = nodes[actor_id]
    facing = root.get('facing', {'initial': 'right', 'turns': []})
    if facing['turns']:
        raise ValueError(f'{actor_id} already has animated facing')
    if facing['initial'] == 'left':
        return
    pivot_x = root.get('pivot', (0., 0.))[0]
    edits = []
    for side in ('near', 'far'):
        arm, hand, leg = (f'{actor_id}--{side}_{kind}' for kind in ('arm', 'hand', 'leg'))
        if not nodes[leg].get('parent_space_target') or nodes[nodes[leg]['parent']]['parent'] != actor_id:
            raise ValueError(f'{leg} must solve its ankle in actor space')
        bend, wrist, pitch = _rebase_arm(nodes, arm, hand, actor_id, pivot_x, scene.duration)
        ankle = [(t, 2 * pivot_x - x, curve) for t, x, curve in scene._nodes[leg]['motion']['x']]
        edits.append((arm, hand, leg, bend, wrist, pitch, ankle))

    for arm, hand, leg, bend, wrist, pitch, ankle in edits:
        for axis, keys in zip('xy', wrist):
            scene.set_keyframes(arm, axis, keys)
        scene.set_keyframes(hand, 'rotation', pitch)
        scene.set_keyframes(leg, 'x', ankle)
        scene._nodes[arm]['arm']['bend'] = bend
        for node in nodes.values():
            parent = nodes.get(node['parent'], {})
            if 'deform' not in node or parent.get('visual_link', parent.get('id')) != arm:
                continue
            deform = node['deform']
            geometry = scene._nodes[node['id']]['shape']['geometry']
            geometry['commands'] = _transverse(geometry['commands'])
            alternate = deform.get('bend')
            scene.set_deform(node['id'], deform['anchors'], **({
                'bend_angles': alternate['angles'],
                'bend_commands': _transverse(alternate['commands']),
            } if alternate else {}))
    # SceneGraph exposes key/socket setters, but no facing setter for a group ID.
    scene._nodes[actor_id]['facing'] = {'initial': 'left', 'turns': []}
