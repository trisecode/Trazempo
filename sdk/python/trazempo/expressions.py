"""Add eased profile expressions without rewriting a character's authored motion."""

from collections.abc import Sequence
from copy import deepcopy
from math import cos, radians, sin

from .character import CharacterInstance
from .graph import Template, ellipse, path

__all__ = ['EXPRESSIONS', 'expression_edits']

# Eye/lid (x, y, scale), brow (x, y, degrees), measured at feature centers.
_POSES = {
    'neutral': ((0, 0, 1), (0, 0, 0)),
    'joy': ((.3, -.6, .84), (-.5, -3, -6)),
    'sadness': ((-1.4, 1.7, .78), (-1, -2.3, -27)),
    'anger': ((1, -.6, .87), (1, 1.5, 25)),
    'surprise': ((.3, -.2, 1.29), (1, -5, 1)),
    'effort': ((.25, .35, .94), (-1.5, 3.2, 15)),
}
EXPRESSIONS = tuple(_POSES)

# Shorter lines stay inside the lip silhouette (including Oro's beard edge).
_LIP_CURVES = {
    'sadness': ((21.7, 3.7), (24, -.2), (29, -.6), (33.4, .8)),
    'anger': ((22.4, 1.65), (25, 1.25), (30, 1.25), (33.1, 1.65)),
    'effort': ((22.1, 2.55), (25.3, .2), (30, .9), (33.4, 2.35)),
}
_LIP_VARIANTS = (*_LIP_CURVES, 'surprise')


def _lip_art(outline):
    shapes = {name: path([{'op': 'move_to', 'to': back},
                          {'op': 'cubic_to', 'control1': c1, 'control2': c2, 'to': front}], stroke=outline)
              for name, (back, c1, c2, front) in _LIP_CURVES.items()}
    shapes['surprise'] = ellipse((24.3, -.75), (7.1, 5.8), stroke=outline)
    return shapes


def _install_lips(scene, nodes, namespace, original):
    shapes = _lip_art(original['shape']['stroke'])
    if namespace in nodes:
        layer = nodes[namespace]
        if (layer['parent'] == original['parent'] and layer['order'] == original['order']
                and all((node := nodes.get(f'{namespace}--{name}', {})).get('shape') == shape
                        and node['parent'] == namespace
                        and node.get('motion', {}).get('opacity') == [[0, 0, 'hold']]
                        for name, shape in shapes.items())):
            return
        raise ValueError(f'expression artwork namespace already in use: {namespace!r}')
    art = Template()
    for name, shape in shapes.items():
        art.shape(name, shape)
        art.set_keyframes(name, 'opacity', [(0, 0, 'hold')])
    scene.instantiate(art, namespace, parent=original['parent'], order=original['order'])


def _score(keys, duration):
    if type(duration) not in (int, float) or not 0 < duration < float('inf'):
        raise ValueError('scene duration must be finite and positive')
    if not isinstance(keys, Sequence) or isinstance(keys, (str, bytes)) or not 1 <= len(keys) <= 256:
        raise ValueError('expression requires 1 to 256 keys')
    result, last = [], -1
    for key in keys:
        if not isinstance(key, Sequence) or isinstance(key, (str, bytes)) or len(key) != 2:
            raise ValueError('expression keys must be (seconds, name) pairs')
        seconds, name = key
        if type(seconds) not in (int, float) or not (0 <= seconds <= duration and seconds / duration > last):
            raise ValueError('expression key times must strictly increase within the scene')
        if not isinstance(name, str) or name not in _POSES:
            raise ValueError(f'unknown expression: {name!r}')
        last = seconds / duration
        result.append((last, name))
    return result


def _deltas(name):
    (ex, ey, es), (bx, by, br) = _POSES[name]
    # Eye/lid have no graph pivot; center the pose around the drawing.
    eye = {'x': ex + 21.5 * (1-es), 'y': ey - 20 * (1-es), 'scale': es-1}
    lip = {'x': 0, 'y': 0, 'rotation': 0, 'scale': 0, 'opacity': -int(name in _LIP_VARIANTS)}
    if name == 'joy':
        # Preserve the wide, lifted smile by transforming the existing curve.
        c, s = cos(radians(18)), sin(radians(18))
        lip.update(x=26.5 - 1.28 * (27.5*c - 2*s), y=.2 - 1.28 * (27.5*s + 2*c),
                   rotation=18, scale=.28)
    variants = tuple({'opacity': int(name == variant)} for variant in _LIP_VARIANTS)
    return eye, eye, {'x': bx, 'y': by, 'rotation': br}, lip, *variants


def expression_edits(actor: CharacterInstance, keys, *, edits=()) -> list[dict]:
    """Return additive v3 sidecar entries for ``scene.save(..., edits=result)``.

    Keys are 1–256 strictly increasing ``(seconds, expression_name)`` pairs.
    Transitions ease between poses and endpoints hold. Pass an optional valid
    sidecar nodes list to retain existing deltas; channel collisions are errors.
    The scene gets invisible replacement lip drawings once when a score needs
    them; existing nodes and incoming edits are untouched. Only the sidecar
    crossfades the resting lip art. Blink, gaze and speech aperture stay on
    the original tracks; neutral adds no displacement or visible artwork.
    """
    scene = actor._scene
    score = _score(keys, scene.duration)
    merged = deepcopy(list(edits))
    if all(name == 'neutral' for _, name in score):
        return merged
    eye, lid, brow = (actor.node_id('face.' + role) for role in ('eye', 'lid', 'brow'))
    # The legacy painter binds the aperture as face.mouth, not the static lip.
    lip = f'{actor.root_id}--face-lip'
    nodes = {node['id']: node for node in scene.snapshot()['nodes']}
    if lip not in nodes or nodes[lip]['parent'] != nodes[brow]['parent']:
        raise ValueError('expression requires the profile face painter’s resting lip')
    namespace = f'{actor.root_id}_expr'
    bindings = (eye, lid, brow, lip, *(f'{namespace}--{name}' for name in _LIP_VARIANTS))
    authored = {entry['id']: entry['deltas'] for entry in merged}
    poses = [_deltas(name) for _, name in score]
    for node, samples in zip(bindings, zip(*poses)):
        tracks = {}
        for channel in samples[0]:
            values = [sample[channel] for sample in samples]
            if any(values):
                tracks[channel] = [[time, value, 'ease_in_out' if i < len(score)-1 else 'hold']
                                   for i, ((time, _), value) in enumerate(zip(score, values))]
        if not tracks:
            continue
        if node in authored:
            for channel in tracks:
                if channel in authored[node]:
                    raise ValueError(f'expression would overwrite {node}.{channel}')
            authored[node].update(tracks)
        else:
            merged.append({'id': node, 'deltas': tracks})
    if any(name in _LIP_VARIANTS for _, name in score):
        _install_lips(scene, nodes, namespace, nodes[lip])
    return merged
