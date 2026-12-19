"""Opt-in native ankle compression and curved leather gussets."""

from math import cos, isfinite, radians

from .graph import Template

__all__ = ['fit_ankle_folds']

_ANGLES = (74., 106.)
_LINK = 24.
_POINTS = {'move_to': 1, 'line_to': 1, 'quad_to': 2, 'cubic_to': 3, 'close': 0}


def _tracks(load, duration):
    keys = list(load)
    if (not 2 <= len(keys) <= 256 or any(not (isfinite(t) and isfinite(a) and
             0 <= t <= duration and 0 <= a <= 1) for t, a in keys)
            or any(b <= a for (a, _), (b, _) in zip(keys, keys[1:]))):
        raise ValueError('load keys must have increasing in-range times and amounts in [0, 1]')
    # The equal-link driver bends as its reach shortens. The small end guards
    # make rest and full load exact even after floating-point IK sampling.
    rest = 2*_LINK*cos(radians(_ANGLES[0])/2) + 1e-11
    full = 2*_LINK*cos(radians(_ANGLES[1])/2) - 1e-11
    travel = [(t, rest + a*(full-rest), 'ease_in_out') for t, a in keys]
    # The nested neutral patch has nothing to add. Turn off both of its
    # paint passes over zero-load intervals instead of re-inking the vamp.
    visible = [(0., int(keys[0][1] > 0), 'hold')] if keys[0][0] > 0 else []
    for i, (t, a) in enumerate(keys):
        on = int(a > 0 or (i+1 < len(keys) and keys[i+1][1] > 0))
        if not visible or visible[-1][1] != on:
            visible.append((t, on, 'hold'))
    return travel, visible


def _driver(draft, name, parent, order, keys, *, socket=None):
    frame = draft.group(name, parent=parent, order=order)
    if socket is not None:
        draft.set_socket(frame, socket)
    pivot = draft.arm(f'{name}-driver', parent=frame, shoulder=(0, 0), lengths=(_LINK, _LINK), bend='clockwise')
    draft.set_keyframes(frame, 'x', [(t, -r, curve) for t, r, curve in keys])
    draft.set_keyframes(pivot, 'x', keys)
    return pivot


def _panel(draft, key, parent, order, drawable, loaded):
    if drawable['geometry']['kind'] != 'path':
        raise ValueError('ankle compression requires path art')
    base = drawable['geometry']['commands']
    axes = [c['op'] for c in base]
    alternate = base if loaded is None else list(loaded)
    if axes != [c['op'] for c in alternate]:
        raise ValueError('compressed path topology differs')
    draft.shape(key, drawable, parent=parent, order=order)
    draft.set_deform(key, ['wrist'] * sum(_POINTS[op] for op in axes),
                     bend_angles=_ANGLES, bend_commands=alternate)


def fit_ankle_folds(graph, *, boot, shaft, compressed, gusset_id, gusset, loaded_gusset,
                    load, gusset_load=None, trim=None, creases=None):
    """Compress fitted shaft art and fill the inside bend with a boot-local gusset.

    Call after fitting footwear and any sole art. Supply the shin-local
    alternate shaft commands and optional alternates for its direct trim
    children. The gusset is a boot-local opaque cut matching the shaft fill.
    Supply gusset alternate commands and optional crease ID -> (drawable,
    alternate commands) pairs. Each alternate must retain the base topology.
    Keep the unloaded gusset inside the vamp, the loaded cut overlapping both
    panels, and all gusset paint above the sole. Creases may collapse to an
    empty fill at rest and should remain inside the leather at all loads.

    ``load`` is a scored series of (seconds, amount in [0, 1]) keys. Use
    ``gusset_load`` to open the bridge less in a shallower ankle position;
    otherwise both cuts use the same load. Both passes and details of each
    cut share a native bend. The driver's wrist translation cancels locally,
    so the paint inherits live shin and boot transforms without replacing any
    leg, foot, contact or sole tracks.
    """
    nodes = graph._nodes
    wrist = nodes.get(boot, {})
    leg = wrist.get('parent')
    outline = f'{shaft}-outline'
    for name in (shaft, outline):
        node = nodes.get(name, {})
        if (wrist.get('socket') != 'wrist' or node.get('parent') != leg or
                node.get('socket') != 'forearm' or set(node) != {'id', 'parent', 'order', 'shape', 'socket'}):
            raise ValueError('ankle folds require a fitted shin sleeve and wrist boot')
    trim = trim or {}
    children = sorted((node for node in nodes.values() if node['parent'] == shaft),
                      key=lambda node: (node['order'], node['id']))
    if (not trim.keys() <= {child['id'] for child in children}
            or any(set(child) != {'id', 'parent', 'order', 'shape'} for child in children)):
        raise ValueError('ankle trim must be untransformed shaft path art')
    fill = gusset.get('fill', ())
    if len(fill) != 4 or fill[3] != 255 or fill != nodes[shaft]['shape'].get('fill'):
        raise ValueError('gusset and shaft must share an opaque fill')
    compressed, loaded_gusset = list(compressed), list(loaded_gusset)
    keys, visible = _tracks(load, graph.duration)
    bridge_keys = keys
    if gusset_load is not None:
        bridge_keys, visible = _tracks(gusset_load, graph.duration)

    retained = Template()
    extra = Template()
    shaft_outline = _driver(extra, f'{shaft}-edge-load', leg, nodes[outline]['order'], keys, socket='forearm')
    shaft_face = _driver(extra, f'{shaft}-face-load', leg, nodes[shaft]['order'], keys, socket='forearm')
    _panel(retained, outline, shaft_outline, 0, nodes[outline]['shape'], compressed)
    _panel(retained, shaft, shaft_face, 0, nodes[shaft]['shape'], compressed)
    for order, child in enumerate(children, 1):
        _panel(retained, child['id'], shaft_face, order, child['shape'], trim.get(child['id']))

    # Ink the bridge under the boot, then union its leather with the painted
    # vamp. The shin surface clears any hidden edge on the other side.
    boot_orders = [node['order'] for node in nodes.values() if node['parent'] == boot]
    under, over = f'{gusset_id}-edge-load', f'{gusset_id}-face-load'
    gusset_outline = _driver(extra, under, boot, min(boot_orders, default=0)-1, bridge_keys)
    gusset_face = _driver(extra, over, boot, max(boot_orders, default=0)+1, bridge_keys)
    for frame in (under, over):
        extra.set_keyframes(frame, 'opacity', visible)
    _panel(extra, f'{gusset_id}-outline', gusset_outline, 0, gusset, loaded_gusset)
    surface = {k: v for k, v in gusset.items() if k != 'stroke'}
    _panel(extra, gusset_id, gusset_face, 0, surface, loaded_gusset)
    for order, (name, (drawable, loaded)) in enumerate((creases or {}).items(), 1):
        _panel(extra, name, gusset_face, order, drawable, loaded)

    graph._insert(extra._nodes)
    nodes.update(retained._nodes)
