"""Build the opt-in v0.8.1 Vela footwear pilot, on the fixed camera plate."""

from trazempo.footwear import fit_footwear
from trazempo.graph import path, stroke
from trazempo.reach import SOLE_HEEL, SOLE_TOE
from trazempo.sole import fit_sole

if __package__:
    from .cast_v07 import build as build_cast
    from .cast_v07_art import INK
    from .character_rigs import CAST as PROFILES
    from .cartoon import rgba
else:
    from cast_v07 import build as build_cast
    from cast_v07_art import INK
    from character_rigs import CAST as PROFILES
    from cartoon import rgba


_VELA = next(profile for body, _, profile in PROFILES if body == 'tall')


def _cut(fill, start, *curves, edge=None, shin_length=None):
    """Cubic cut; shaft coordinates are across the shin and down from the ankle."""
    def point(x, y):
        return (x, y) if shin_length is None else (shin_length + y, -x)

    commands = [{'op': 'move_to', 'to': point(*start)}]
    for a, b, c, d, x, y in curves:
        commands.append({'op': 'cubic_to', 'control1': point(a, b),
                         'control2': point(c, d), 'to': point(x, y)})
    if fill is not None:
        commands.append({'op': 'close'})
    return path(commands, fill=rgba(fill) if fill else None,
                stroke=stroke(rgba(edge[0]), edge[1]) if edge else None)


def _fit(scene, actor, side):
    leg = actor.node_id(f'leg.{side}.target')
    boot = actor.node_id(f'leg.{side}.boot')
    shaft = f'{boot}-shaft'
    leather, gold, glow, lining = (('433454', 'e8bc83', '614961', '775b73')
                                   if side == 'near' else
                                   ('3c374f', 'a28880', '50455a', '695665'))
    length = _VELA.leg_lengths[1]

    # The opening cups the shin. Taper both walls near the ankle so the
    # rounded end stays inside the lower rather than swinging into the sole.
    sleeve = _cut(leather, (-14, -42),
                  (-6, -45, 6, -46, 14, -42),
                  (12, -30, 10, -18, 12, -8),
                  (14, -1, 7, 6, 1, 6),
                  (-7, 6, -11, 3, -11, -3),
                  (-11, -14, -13, -32, -14, -42),
                  edge=(INK, 2.7), shin_length=length)
    cuff = _cut(lining, (-12, -41),
                (-5, -43, 6, -44, 12, -41),
                (12, -40, 12, -39, 11.5, -38),
                (4, -41, -6, -40, -11.5, -38),
                (-12, -39, -12, -40, -12, -41), shin_length=length)
    inlay = _cut(gold, (10, -38.5),
                 (3, -41, -5, -40, -11, -37),
                 (-10, -27, -9, -13, -1, -7),
                 (-6, -15, -5, -28, -6, -35),
                 (-1, -37, 5, -38, 10, -38.5), shin_length=length)

    # The foot has its own roll. The upper edge drops from the ankle into a
    # rounded toe; the lower edge tucks under the existing sole and welt.
    lower = _cut(leather, (-21.5, 17.8),
                 (-22, 10, -18.5, 2, -12, -4.5),
                 (-6, -11, 1, -11, 8, -5),
                 (15, 0.5, 20, 4, 30, 6.5),
                 (40, 8, 47, 10, 46.5, 17),
                 (28, 18, -5, 18, -21.5, 17.8), edge=(INK, 2.7))
    instep = _cut(glow, (14, 5),
                  (21, 6.4, 34, 7, 41, 10.9),
                  (35, 9.5, 25, 9.9, 14, 5))
    vamp = _cut(None, (16, 8.5), (24, 11.9, 34, 12, 41, 13.25), edge=(gold, 1.7))
    fit_footwear(scene, leg=leg, boot=boot, sleeve_id=shaft, sleeve=sleeve,
                 lower_id=f'{boot}-vela-riding-boot', lower=lower,
                 sleeve_trim={f'{shaft}-cuff': cuff, f'{shaft}-inlay': inlay},
                 lower_trim={f'{boot}-boot-inlay': instep, f'{boot}-boot-vamp': vamp})


def _articulate(scene, motion, actor, side):
    role = f'leg.{side}'
    boot = actor.node_id(f'{role}.boot')

    def plants(mark):
        return [(c.start, c.end) for c in motion.contacts if c.role == f'{role}.{mark}']

    fit_sole(scene, boot=boot, heel=SOLE_HEEL, toe=SOLE_TOE, ball_x=26,
             layers=(f'{boot}-{part}' for part in ('sole', 'welt', 'vela-riding-boot', 'boot-inlay', 'boot-vamp')),
             heel_plants=plants('heel'), toe_plants=plants('toe'))


def build(*, flex=False):
    """Return Vela's fixed scene; opt in to T3 flex with ``flex=True`` (default is T2)."""
    scene, result, actor = build_cast('tall')
    for side in ('near', 'far'):
        _fit(scene, actor, side)
        if flex:
            _articulate(scene, result.motion, actor, side)
    return scene
