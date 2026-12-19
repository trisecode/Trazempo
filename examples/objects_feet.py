"""Planted footwear for the v0.11 object showcase and weight comparison."""

from trazempo.footwear import fit_footwear
from trazempo.reach import SOLE_HEEL, SOLE_TOE

if __package__:
    from .footwear_cast_v081 import _oro, _pip, _PALETTES
    from .footwear_v081 import _fit as _fit_vela
else:
    from footwear_cast_v081 import _oro, _pip, _PALETTES
    from footwear_v081 import _fit as _fit_vela


_SHOES = {'pip': (_pip, _PALETTES['short']), 'oro': (_oro, _PALETTES['broad'])}


def _fit_shoe(scene, actor, who, side, leg, boot, shaft, shin):
    if who == 'vela':
        _fit_vela(scene, actor, side)
        return
    painter, palette = _SHOES[who]
    sleeve, trims, lower_id, lower, lower_trims, _ = painter(boot, shin, palette[side])
    fit_footwear(scene, leg=leg, boot=boot, sleeve_id=shaft, sleeve=sleeve(0),
                 lower_id=f'{boot}-{lower_id}', lower=lower,
                 sleeve_trim={name: paint(0) for name, paint in trims.items()},
                 lower_trim={f'{boot}-{name}': art for name, art in lower_trims.items()})


def _table_posts(nodes):
    table = nodes.get('work-table-table')
    if table is None:
        return ()
    table_id = table['id']
    x = table['motion']['x'][0][1]
    posts = []
    for i in (0, 1):
        geometry = nodes[f'{table_id}-leg-{i}']['shape']['geometry']
        left = x + geometry['origin'][0]
        posts.append((left, left + geometry['size'][0]))
    return posts


def _clear_posts(ankle_x, root_x, scale, posts):
    # The front table posts crossed Pip's near toe and Oro's far toe.
    # Only move an overlapping shoe; leave room for its inked silhouette.
    margin = 6
    for left, right in posts:
        before = (left - margin - root_x) / scale - SOLE_TOE[0]
        after = (right + margin - root_x) / scale - SOLE_HEEL[0]
        if before < ankle_x < after:
            ankle_x = min((before, after), key=lambda x: abs(x - ankle_x))
    return ankle_x


def fit_feet(scene, actors):
    """Fit the planted cast after motion authoring and before the camera wrap.

    The v0.11 stage has a static floor, constant actor scales and paired root
    translation keys. Both soles stay flat throughout these takes; there is
    no toe-off, so the v0.8.1 sole hinge is unnecessary. Keep the initial
    stance where it clears the table and invert the root translation on the
    ankle controllers. Native leg IK bends the knees as the hips move and
    drives each shaft from the solved shin, independently of the flat lower.
    """
    if not actors:
        return
    nodes = {node['id']: node for node in scene.snapshot()['nodes']}
    floor_y = nodes['floor']['shape']['geometry']['origin'][1]
    posts = _table_posts(nodes)
    for who, actor in actors.items():
        root = nodes[actor.root_id]['motion']
        scale = root['scale'][0][1]
        # The solve frame is the actor root, NOT the hip. Reuse the paired
        # root curves rather than baking frame keys: the inverse translation
        # stays exact even between frames, including Pip's sit and rise.
        if ([(t, c) for t, _, c in root['x']] != [(t, c) for t, _, c in root['y']]):
            raise ValueError(f'{who}: expected paired root x/y keys for the foot plant')
        root_keys = [(phase * scene.duration, x, y, curve)
                     for (phase, x, curve), (_, y, _) in zip(root['x'], root['y'])]
        initial_root_x = root_keys[0][1]
        for side in ('near', 'far'):
            role = f'leg.{side}'
            leg, boot = (actor.node_id(f'{role}.{part}') for part in ('target', 'boot'))
            initial_ankle_x = _clear_posts(nodes[leg]['motion']['x'][0][1], initial_root_x, scale, posts)
            scene.set_leg_targets(leg, [
                (t, (initial_ankle_x + (initial_root_x - x) / scale,
                     (floor_y - y) / scale - SOLE_HEEL[1]), curve)
                for t, x, y, curve in root_keys
            ])
            shaft = f'{boot}-shaft'
            if shaft not in nodes:
                _fit_shoe(scene, actor, who, side, leg, boot, shaft, nodes[leg]['arm']['lengths'][1])
