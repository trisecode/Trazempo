"""Finish v0.11 showcase and weight-comparison wrists after the motion pass."""

from math import acos, atan2, cos, degrees, dist, hypot, radians, remainder, sin, sqrt

from trazempo.props import HAND_POSES

_PALM_X = 27.0                  # cast_v07 artwork and the profile palm landmark
_GRIP_SCALE = .75
_HANDLE_IDS = ('parcel-box-handle-left', 'parcel-box-handle-right', 'front-door-door-handle')


def _nodes(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


def _value(node, axis, progress, default=0.0):
    keys = node.get('motion', {}).get(axis)
    if not keys:
        return default
    i = next((index for index, key in enumerate(keys) if key[0] > progress), len(keys))
    if not i or i == len(keys):
        return keys[max(0, i - 1)][1]
    a, start, curve = keys[i - 1]
    b, end, _ = keys[i]
    if curve == 'hold':
        return start
    u = (progress - a) / (b - a)
    if curve == 'ease_out':
        u *= 2 - u
    elif curve == 'ease_in_out':
        u = u * u * (3 - 2 * u)
    elif curve != 'linear':
        raise ValueError(f'unsupported v0.11 hand-fit curve {curve!r}')
    return start + (end - start) * u


def _chain(nodes, node_id):
    while node_id is not None:
        node = nodes[node_id]
        yield node
        node_id = node['parent']


def _world(chain, progress, point):
    x, y = point
    scale = 1.0
    for node in chain:
        local = _value(node, 'scale', progress, 1.0)
        tilt = radians(_value(node, 'rotation', progress))
        c, s = cos(tilt) * local, sin(tilt) * local
        x, y = (_value(node, 'x', progress) + c*x - s*y,
                _value(node, 'y', progress) + s*x + c*y)
        scale *= local
    return (x, y), scale


def _envelope(arm):
    a, b = arm['lengths']
    return tuple(hypot(a-b, 2*sqrt(a*b)*sin(radians(limit)/2))
                 for limit in arm['joint_limits'])


def _forearm(node, progress, envelope):
    """Native fixed-link solution in the translation-only wrist socket frame."""
    arm = node['arm']
    sx, sy = arm['shoulder']
    x, y = _value(node, 'x', progress) - sx, _value(node, 'y', progress) - sy
    upper, lower = arm['lengths']
    radius = max(envelope[0], min(envelope[1], hypot(x, y)))
    ray = atan2(y, x)
    cosine = (radius*radius + lower*lower - upper*upper) / (2*radius*lower)
    sign = 1 if arm['bend'] == 'clockwise' else -1
    angle = ray - sign * acos(max(-1, min(1, cosine)))
    return (sx + radius*cos(ray), sy + radius*sin(ray)), degrees(angle)


def _calm_oro_elbow(scene, nodes, oro):
    # Oro reaches behind his +X profile. The opposite static branch drops the
    # elbow on those reaches without changing reach, targets or bend limits.
    arm_id = oro.node_id('arm.near.target')
    if nodes[arm_id]['arm']['bend'] == 'counterclockwise':
        return
    scene._nodes[arm_id]['arm']['bend'] = 'counterclockwise'
    for node in nodes.values():
        if node['parent'] != arm_id or 'deform' not in node:
            continue
        # The sleeve tucks were drawn on the original inside of the bend.
        # Mirror both poses' transverse coordinates in their own socket frames.
        deform = node['deform']
        base = node['shape']['geometry']['commands']
        alternate = deform['bend']['commands']
        for commands in (base, alternate):
            for command in commands:
                for key in command.keys() - {'op'}:
                    x, y = command[key]
                    command[key] = (x, -y)
        scene._nodes[node['id']]['shape']['geometry']['commands'] = base
        scene.set_deform(node['id'], deform['anchors'], bend_angles=deform['bend']['angles'],
                         bend_commands=alternate)


def _round_pip_lift(scene, nodes, pip):
    arm = nodes[pip.node_id('arm.near.target')]
    box = nodes['parcel-box']
    xy = arm['motion']
    minimum, _ = _envelope(arm['arm'])
    shoulder = tuple(_chain(nodes, arm['parent']))
    handle = nodes['parcel-box-handle-left']
    grip = _center(handle)
    handle_chain = tuple(_chain(nodes, handle['id']))
    count = len(xy['x'])
    for i in range(1, count - 1):
        time, x, _ = xy['x'][i]
        y = _value(arm, 'y', time)
        if hypot(x, y) >= minimum:
            continue
        # The handoff helper authors three shared keys: pickup, apex and
        # exchange. Confirm the folded key is that held lift, not a free reach.
        a, b = (xy['x'][i + offset][0] for offset in (-1, 1))
        phases = (a, time, b)
        if not all(dist(_world(shoulder, p, tuple(_value(arm, axis, p) for axis in 'xy'))[0],
                        _world(handle_chain, p, grip)[0]) < 1 for p in phases):
            continue
        # Approach the table corner from the left. At Pip's 2x scale the
        # right edge clears the post before the parcel crosses the tabletop.
        forward, apex = 20.0, 57.5
        (before_x, before_y), _ = _world(shoulder, time, (x, y))
        (after_x, after_y), _ = _world(shoulder, time, (forward, apex))
        # Keep the original contact at the bench and exchange. Replace the
        # unreachable apex with a lower one, easing both tracks together.
        for node, delta in ((arm, (forward-x, apex-y)), (box, (after_x-before_x, after_y-before_y))):
            for axis, shift in zip('xy', delta):
                keys = [(p * scene.duration, v + (shift if p == time else 0.0),
                         'ease_in_out' if p in (a, time) else curve)
                        for p, v, curve in node['motion'][axis]]
                scene.set_keyframes(node['id'], axis, keys)
        return


def _center(handle):
    geometry = handle['shape']['geometry']
    return tuple(a + b/2 for a, b in zip(geometry['origin'], geometry['size']))


def _compact(samples, tolerance):
    """Linear keys with bounded sample error; static tracks cost one key."""
    if all(value == samples[0][1] for _, value in samples):
        return [(0.0, round(samples[0][1], 4), 'hold')]
    keep, pending = {0, len(samples)-1}, [(0, len(samples)-1)]
    while pending:
        a, b = pending.pop()
        if b - a <= 1:
            continue
        start, v0 = samples[a]
        end, v1 = samples[b]
        slope = (v1 - v0) / (end - start)
        gap, i = max((abs(v - (v0 + slope*(t-start))), j)
                     for j, (t, v) in enumerate(samples[a+1:b], a+1))
        if gap > tolerance:
            keep.add(i)
            pending.extend(((a, i), (i, b)))
    return [(samples[i][0], round(samples[i][1], 4), 'linear') for i in sorted(keep)]


def _grip(wrist, scale, positions):
    # Close on actual painted hardware rather than on pose keys spliced by
    # another action. Full curl covers the handle even at subpixel IK error.
    gap = min((dist(wrist, p) for p in positions), default=float('inf'))
    u = max(0.0, min(1.0, (32*scale - gap) / (32*scale - 2)))
    return u*u*(3 - 2*u)


def _fit_arm(scene, nodes, actor, side, clock):
    arm_id = actor.node_id(f'arm.{side}.target')
    hand = actor.node_id(f'arm.{side}.hand')
    arm = nodes[arm_id]
    envelope = _envelope(arm['arm'])
    chain = tuple(_chain(nodes, arm['parent']))
    rotation, curl = [], []
    for t, positions in clock:
        p = t / scene.duration
        wrist, angle = _forearm(arm, p, envelope)
        wrist, scale = _world(chain, p, wrist)
        grip = _grip(wrist, scale, positions)
        angle += HAND_POSES['grip']['wrist_pitch'] * grip
        if rotation:
            previous = rotation[-1][1]
            angle = previous + remainder(angle - previous, 360)
        rotation.append((t, angle))
        curl.append((t, grip))
    scene.set_keyframes(hand, 'rotation', _compact(rotation, .12))
    grip_keys = _compact(curl, .001)
    if all(g == 0 for _, g, _ in grip_keys):
        return

    def animate(node_id, axis, value):
        scene.set_keyframes(node_id, axis, [(t, round(value(g), 4), c) for t, g, c in grip_keys])

    # In a closed grasp the knuckle plate contracts and wraps across the
    # wrist, where the handle is pinned. Slide the cuff back along the sleeve
    # so the painted glove is visible in front of the parcel.
    animate(actor.node_id(f'arm.{side}.palm'), 'x', lambda g: _PALM_X*(1-g))
    for name in ('fist', 'knuckles'):
        animate(f'{hand}-{name}', 'scale', lambda g: 1 - (1-_GRIP_SCALE)*g)
        animate(f'{hand}-{name}', 'x', lambda g: -_PALM_X*_GRIP_SCALE*g)
    for name in ('cuff', 'cuff-seam', 'rivet-0', 'rivet-1'):
        node_id = f'{hand}-{name}'
        if node_id in nodes:
            animate(node_id, 'x', lambda g: -12*g)


def fit_hands(scene, actors):
    """Fit only v0.11 scene hands in place, before any camera wrapping."""
    nodes = _nodes(scene)
    if 'oro' in actors:
        _calm_oro_elbow(scene, nodes, actors['oro'])
    if 'oro' in actors and 'pip' in actors:
        _round_pip_lift(scene, nodes, actors['pip'])
    nodes = _nodes(scene)
    handles = [(tuple(_chain(nodes, handle)), _center(nodes[handle]))
               for handle in _HANDLE_IDS if handle in nodes]
    # Include the motion knots as well as frame samples. The curves then
    # interpolate angles and closure continuously when scrubbing or slowing down.
    times = {i / scene.fps for i in range(round(scene.duration * scene.fps) + 1)}
    relevant = {node['id'] for chain, _ in handles for node in chain}
    for actor in actors.values():
        for side in ('near', 'far'):
            relevant.update(node['id'] for node in _chain(nodes, actor.node_id(f'arm.{side}.target')))
    times.update(p * scene.duration for name in relevant
                 for keys in nodes[name].get('motion', {}).values() for p, _, _ in keys)
    clock = [(t, [_world(chain, t / scene.duration, point)[0] for chain, point in handles])
             for t in sorted({round(t, 9) for t in times})]
    for actor in actors.values():
        for side in ('near', 'far'):
            _fit_arm(scene, nodes, actor, side, clock)
