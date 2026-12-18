"""Paint continuous T3 sleeves and trousers onto existing fixed-length controls.

Call paint_limb() while building a Template or SceneGraph, *instead* of the
T3 upper/lower link art. The torso and seat can still overlap the cloth roots.
Keep hands and boots on separate `wrist` sockets at order 2 or higher, with
their independent rotations. The painter never authors a controller or track.
"""

from trazempo.graph import path, stroke

if __package__:
    from .anatomy_contacts import ARM_LENGTHS, INK, LEG_LENGTHS
    from .cartoon import rgba
else:
    from anatomy_contacts import ARM_LENGTHS, INK, LEG_LENGTHS
    from cartoon import rgba


# T3 half-widths at the shoulder/seat, elbow/knee and cuff/boot, in local px.
_CUTS = {
    'arm': (ARM_LENGTHS, (23, 15, 10), 'clockwise', 150, 3.38),
    'leg': (LEG_LENGTHS, (27, 19, 12), 'counterclockwise', 155, 3.85),
}
# The cloth and its light match T3; the third tone is a muted fold shadow.
_PALETTES = {
    ('arm', 'near'): ('527d77', '779991', '3e6460'),
    ('arm', 'far'): ('304d50', '426467', '243d42'),
    ('leg', 'near'): ('625f60', '828077', '504d50'),
    ('leg', 'far'): ('434850', '545964', '363b43'),
}


def _commands(segments):
    """Build the path and its parallel control/endpoint anchor list together."""
    commands, anchors = [], []
    for segment in segments:
        command = {'op': 'move_to' if len(segment) == 1 else 'cubic_to'}
        fields = ('to',) if len(segment) == 1 else ('control1', 'control2', 'to')
        for key, (anchor, x, y) in zip(fields, segment):
            command[key] = (x, y)
            anchors.append(anchor)
        commands.append(command)
    return [*commands, {'op': 'close'}], anchors


def _return(track):
    """Trace a cubic track in reverse, omitting its move-to."""
    return [(segment[1], segment[0], prev[-1])
            for prev, segment in reversed(list(zip(track, track[1:])))]


def _art(lengths, widths, sign, setback, deep):
    upper, lower = lengths
    root, joint, tip = widths

    def u(x, y):
        return 'upper', x, sign*y

    def f(x, y):
        return 'forearm', x, sign*y

    # Tangents of two distinct anchors round the outside instead of filling a
    # disk at the hinge. Pull the inside edge back at deep angles to leave a
    # round recess rather than intersecting the inside offset of the other link.
    radius = joint*(1.04 if deep else 1)
    handle = joint*(.91 if deep else -.05)
    back = joint*(setback if deep else .68)
    inner = -joint*(.71 if deep else .94)
    throat = .45*joint

    def outside(start, end, r, h):
        x0, y0 = start
        x1, y1 = end
        return [(u(x0, y0),),
                (u(x0+.33*(upper-x0), y0), u(upper-1.8*joint, r), u(upper-.32*joint, r)),
                (u(upper+h, r), f(-h, r), f(.32*joint, r)),
                (f(1.68*joint, r), f(.76*x1, y1), f(x1, y1))]

    inside_end = upper-back
    shell = [*outside((0, root), (lower, tip), radius, handle),
             (f(lower+.55*tip, tip), f(lower+.55*tip, -tip), f(lower, -tip)),
             (f(back+.62*(lower-back), -tip), f(back+.28*(lower-back), inner), f(back, inner)),
             (f(back-throat, inner), u(inside_end+throat, inner), u(inside_end, inner)),
             (u(.70*inside_end, inner), u(.32*inside_end, -root), u(0, -root)),
             (u(-.91*root, -root), u(-.91*root, root), u(0, root))]

    # A single tapered light plane stays on the curved exterior of both links.
    ends = ((.13*upper, .52*root), (.92*lower, .47*tip))
    shine = [*outside(*ends, .73*radius, .73*handle),
             *_return(outside(*ends, .24*radius, .24*handle))]

    def crease(point, x, flow, weight):
        # Two compressed fabric tucks grow from a point; no ink across the limb.
        d = joint*flow if deep else 0
        w = joint*weight if deep else 0
        return [(point(x, -.53*joint),),
                (point(x+.68*d, -.53*joint+w), point(x+.94*d, -.53*joint+2.9*w),
                 point(x+d, -.53*joint+3.6*w)),
                (point(x+.48*d, -.53*joint+2.6*w), point(x+.38*d, -.53*joint+1.2*w),
                 point(x, -.53*joint))]

    return (shell, shine, crease(f, back+.38*joint, -1.19, .195),
            crease(u, inside_end-.50*joint, 1.28, .174))


def paint_limb(nodes, limb, *, kind, side, bend=None):
    """Paint one T3-profile arm or leg and return its added layer IDs.

    `limb` is an existing controller on `nodes` with T3 link lengths and joint
    limits (arm 30–175°, leg 25–178° interior). The default bend matches T3;
    pass the controller's bend explicitly if it is reversed. `side` chooses
    near/far colors, not the bend direction. Keep the controller's own order.
    """
    if kind not in _CUTS:
        raise ValueError("kind must be 'arm' or 'leg'")
    if side not in ('near', 'far'):
        raise ValueError("side must be 'near' or 'far'")
    lengths, widths, default_bend, max_turn, setback = _CUTS[kind]
    bend = default_bend if bend is None else bend
    if bend not in ('clockwise', 'counterclockwise'):
        raise ValueError("bend must be 'clockwise' or 'counterclockwise'")
    sign = 1 if bend == 'clockwise' else -1
    cloth, light, shadow = _PALETTES[kind, side]
    layers = ('cloth', 'light', 'lower-fold', 'upper-fold')
    base = _art(lengths, widths, sign, setback, False)
    folded = _art(lengths, widths, sign, setback, True)
    added = []
    for index, (name, color, normal, bent) in enumerate(zip(layers, (cloth, light, shadow, shadow), base, folded)):
        commands, anchors = _commands(normal)
        bend_commands, _ = _commands(bent)
        outline = stroke(rgba(INK), 2) if index == 0 else None
        node = nodes.shape(f'{limb}-{name}', path(commands, fill=rgba(color), stroke=outline),
                           parent=limb, order=int(index > 0))
        nodes.set_deform(node, anchors, bend_angles=(38, max_turn), bend_commands=bend_commands)
        added.append(node)
    return tuple(added)
