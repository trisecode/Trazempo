"""Author the corrected Vela entrance with five A2 gloves, using graph v3 only.

This example consumes the local, approved A2 catalog, not arbitrary SVG. The
caller validates and saves a new project. It never writes to either input.
"""

import hashlib
import json
import math
import xml.etree.ElementTree as ET
from copy import deepcopy


# The hand axes point along the fingers. A2 artwork is in screen coordinates.
VIEWS = {
    'rest': ('relaxed profile', -76),
    'reach': ('reaching in profile', 2),
    'grip': ('lateral pull', 0),
    'release': ('opening in profile', 3),
    'wave': ('palm to camera', 70),
}
HAND = 'vela--near_hand'
SCALE = 0.4


def _drawing(root, entries, style, state):
    projection, _ = VIEWS[state]
    selector = dict(actor='Vela', kind='hand', style=style, side='left',
                    view=projection + ' / left-facing', state=state)
    matches = [e for e in entries if all(e.get(k) == v for k, v in selector.items())]
    if len(matches) != 1:
        raise ValueError(f'Expected one Vela {style} left hand: {state}')
    entry, = matches
    path = (root / entry['path']).resolve()
    if not path.is_relative_to(root.resolve()) or path.suffix != '.svg' or not path.is_file():
        raise ValueError(f'Missing local drawing: {state}')
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != entry['sha256']:
        raise ValueError(f'Changed A2 drawing: {state}')
    svg = ET.fromstring(raw)
    groups = ['palm-behind', 'thumb-and-fingers'] if state == 'grip' else ['hand']
    if (svg.get('viewBox') != '0 0 256 256' or [g.get('id') for g in svg] != groups + ['cuff']
            or any(not len(g) for g in svg)):
        raise ValueError(f'Unexpected A2 layers: {state}')
    return entry, svg


def _commands(data, origin, degrees, scale, *, door_space=False):
    # A2 hand tiles use whitespace-separated absolute paths with implicit repeats.
    tags = {'M': ('move_to', 'to'), 'L': ('line_to', 'to'),
            'Q': ('quad_to', 'control', 'to'), 'C': ('cubic_to', 'control1', 'control2', 'to'),
            'Z': ('close',)}
    tokens = data.split()[::-1]
    angle = math.radians(degrees)
    cos, sin = math.cos(angle), math.sin(angle)
    tag = None
    while tokens:
        if tokens[-1].isalpha():
            tag = tokens.pop()
        elif tag == 'M':
            tag = 'L'
        elif tag in (None, 'Z'):
            raise ValueError('Invalid coordinate after close or before move')
        if tag not in tags:
            raise ValueError(f'Unsupported A2 command: {tag}')
        op, *fields = tags[tag]
        command = {'op': op}
        for field in fields:
            x = (float(tokens.pop()) - origin[0]) * scale
            if not door_space:  # Vela faces left; the door does not inherit her reflection.
                x = -x
            y = (float(tokens.pop()) - origin[1]) * scale
            command[field] = [round(x*cos - y*sin, 4), round(x*sin + y*cos, 4)]
        yield command


def _paint(path, scale):
    def rgba(value):
        return [*bytes.fromhex(value[1:]), 255]

    paint = {}
    if path.get('fill') != 'none':
        paint['fill'] = rgba(path.get('fill'))
    if path.get('stroke') != 'none':
        paint['stroke'] = {'color': rgba(path.get('stroke')),
                           'width': float(path.get('stroke-width')) * scale}
    return paint


def _sleeve(nodes, contact):
    # The solver targets the handle centre, not the physical edge of the cuff.
    # Retract distal forearm points only, on both ends of the bend interpolation.
    for part in ('shell', 'light'):
        original = nodes['vela--near_arm-' + part]
        sleeve = deepcopy(original)
        sleeve['id'] = 'a3-sleeve-' + part
        original.setdefault('motion', {})['opacity'] = [[t, 1-v, c] for t, v, c in contact]
        sleeve.setdefault('motion', {})['opacity'] = deepcopy(contact)
        deform = sleeve['deform']
        for commands in (sleeve['shape']['geometry']['commands'], deform['bend']['commands']):
            anchors = iter(deform['anchors'])
            for command in commands:
                for key in ('control1', 'control2', 'control', 'to'):
                    if key in command and next(anchors) == 'forearm':
                        point = command[key]
                        point[0] = min(point[0], 89)
        yield sleeve


def cartoon_take(graph, contacts, catalog_dir):
    """Return a detached graph for Vela's left-facing, 240-frame shot 02."""
    result = deepcopy(graph)
    nodes = {n['id']: n for n in result['nodes']}
    if ((graph['version'], graph['fps'], graph['duration']) != (3, 24, 10)
            or nodes['vela']['facing'] != {'initial': 'left', 'turns': []}
            or nodes[HAND].get('socket') != 'wrist' or any(k.startswith('a3-') for k in nodes)):
        raise ValueError('Expected an unmodified left-facing Vela shot 02')
    door, = [c for c in contacts if c['id'] == 'door-handle']
    handle = nodes['front-door-door-handle']
    if ((door['actor_id'], door['hand'], door['prop_id'], door['grip']) !=
            ('vela', 'near', handle['parent'], 'handle') or any(door.get('offset', []))
            or (door['t0'] * 24, door['t1'] * 24) != (39, 80)):
        raise ValueError('Expected the corrected Vela contact interval and handle')
    schedule = [(0, 'rest'), (24, 'reach'), (39, 'grip'), (80, 'release'),
                (90, 'wave'), (142, 'release'), (160, 'rest')]

    def visibility(key):
        return [[frame/240, int(state == key), 'hold'] for frame, state in schedule]

    entries = json.loads((catalog_dir / 'Catalog.json').read_text())['entries']
    style = (nodes['vela'].get('style') or {}).get('preset', 'cartoon')
    drawings = {k: _drawing(catalog_dir, entries, style, k) for k in VIEWS}
    grip = drawings['grip'][0]
    guide = grip['guide_contact']
    wrist = grip['pivots']['wrist']
    # Keep the existing palm track as the blend into and out of the grip.
    palm_x = nodes['vela--near_palm']['motion']['x']
    length = palm_x[0][1]
    shift = [[t, round((x/length-1) * SCALE * (wrist[0]-guide[0]), 5), c] for t,x,c in palm_x]
    for name in ('fist', 'knuckles', 'cuff', 'cuff-seam'):
        nodes[HAND + '-' + name].setdefault('motion', {})['opacity'] = [[0, 0, 'hold']]
    result['nodes'].extend(_sleeve(nodes, visibility('grip')))
    rect = handle['shape']['geometry']
    center = [a + b/2 for a, b in zip(rect['origin'], rect['size'])]
    for state, (entry, svg) in drawings.items():
        order = 0
        for group in svg:
            name = group.get('id')
            for layer, path in enumerate(group):
                motion = {'opacity': visibility(state), 'x': deepcopy(shift)}
                parent, depth = HAND, 4 + order
                origin, scale, angle = entry['pivots']['wrist'], SCALE, VIEWS[state][1]
                if name == 'palm-behind':
                    # During locked contact the rear palm travels with the door.
                    # The real handle stays in its original subtree, above this palm.
                    parent, depth = handle['parent'], handle['order'] - 1
                    origin, scale = guide, SCALE * nodes['vela']['motion']['scale'][0][1]
                    motion = {'opacity': visibility(state), 'x': [[0, center[0], 'hold']],
                              'y': [[0, center[1], 'hold']]}
                commands = list(_commands(path.get('d'), origin, angle, scale,
                                          door_space=name == 'palm-behind'))
                paint = _paint(path, scale)
                # The first path is the outer silhouette. Reflect the warm door light
                # on its edge without recoloring the creases, cuff or rear palm.
                if style == 'anime' and layer == 0 and (state, name) in (
                        ('grip', 'thumb-and-fingers'), ('release', 'hand')):
                    paint['fill'] = [135, 81, 106, 255]
                    paint['stroke'] = {'color': [255, 216, 177, 255], 'width': 1.8}
                shape = {'geometry': {'kind': 'path', 'commands': commands}, **paint}
                result['nodes'].append(dict(id=f'a3-hand-{state}-{name}-{order}', parent=parent,
                                            order=depth, shape=shape, motion=motion))
                order += 1
    return result
