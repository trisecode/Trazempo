"""Assign paint roles to the production cast, including alternate portraits."""

from copy import deepcopy

from trazempo.character import _style


def _role(part):
    if part.endswith(('-sole', '-welt')):
        return 'ground'
    if any(mark in part for mark in ('earplug', 'ear-stud', 'brass', 'buckle', 'steel-toe',
                                     'toe-plate', 'rivet', 'hardware', 'cuirass', 'anvil')):
        return 'metal'
    if part.startswith('face-') or any(mark in part for mark in (
            '-iris', '-glint', '-eye', '-brow', '-mouth', '-nose', '-ridge', '-seam', '-outline', '-freckle', '-stitch', '-nick')):
        return 'detail'
    if any(mark in part for mark in ('plait', 'braided-crown', 'silver-temple', 'quiff',
                                     'copper-sweep', 'brush-cut', 'beard', 'forelock')):
        return 'hair'
    if part.endswith(('-profile', '-face', '-neck', '-cheek-plane', '-cheek', '-jaw-light')) or '-ear' in part:
        return 'skin'
    if any(mark in part for mark in ('gold', 'pin', 'pendant', 'filigree')):
        return 'metal'
    return 'cloth'


def dress(graph, cast, *, texture=False):
    """Return a detached graph. Only tag the explicitly selected actors' paint."""
    result = deepcopy(graph)
    nodes = {n['id']: n for n in result['nodes']}
    for actor, preset in cast.items():
        style = _style(preset, texture)
        if actor not in nodes or actor + '--hip' not in nodes or style is None:
            raise ValueError(f'expected a cast member and preset for {actor!r}')
        nodes[actor]['style'] = style
        for name, node in nodes.items():
            if name.startswith(actor + '--') and 'shape' in node:
                node['paint_role'] = _role(name[len(actor) + 2:])
    return result
