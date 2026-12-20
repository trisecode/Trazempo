"""Paint a detached El paquete equivocado shot without retiming it."""

from trazempo.character import _style

from .style_cast import dress


def paint_shot(graph, preset, *, actors=None):
    """Apply the set treatment, allowing each cast member to use a different preset."""
    setting = _style(preset, False)
    if setting is None:
        raise ValueError('a scene preset is required')
    cast = {node['id']: preset for node in graph['nodes'] if node['id'] in ('pip', 'vela', 'oro')}
    if actors is not None:
        if not set(actors) <= cast.keys():
            raise ValueError('actor not in this shot')
        cast.update(actors)
    shot = dress(graph, cast)
    for node in shot['nodes']:
        name = node['id']
        if name in cast and cast[name] == 'cartoon' and name not in (actors or {}):
            node['style']['texture'] = True
        # Foreground links inherit the source actor, never the set. Titles and
        # captions keep both their original ink and their contrast plates.
        if ('shape' not in node or '--' in name or 'visual_link' in node or
                name.startswith(('caption', 'title', 'end-', 'floor', 'sky', 'cream-sky'))):
            continue
        if name.startswith(('front-door-door-handle', 'copper-', 'brass-', 'tool-', 'spanner-', 'bin-pull')):
            role = 'metal'
        elif name.startswith(('duck-eye', 'duck-bill-line', 'duck-cheek')):
            role = 'detail'
        else:
            role = 'prop'
        node['paint_role'] = role
        node['style'] = setting.copy()
    return shot
