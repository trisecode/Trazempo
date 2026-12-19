"""Build the opt-in v0.8.1 Vela footwear pilot, on the fixed camera plate."""

from trazempo.folds import fit_ankle_folds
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
_PALETTES = {'near': ('433454', 'e8bc83', '614961', '775b73'),
             'far': ('3c374f', 'a28880', '50455a', '695665')}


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
    leather, gold, glow, lining = _PALETTES[side]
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


def _ankle_load(score, side, *, bridge=False):
    """Fit the pressure envelope to the planted landing, descent and recovery."""
    brake, squat, rise = (score.span(action) for action in ('brake', 'squat', 'rise'))
    if side == 'near':
        landing = ((0., 0.), (.14, 0.), (.43, .59), (.60, .58))
        initial = .08
    else:
        # The trailing shin is less inclined when it lands than at the
        # bottom of the squat. Keep the round lip deeper inside the shaft.
        landing = ((0., 0.), (.29, 0.), (.46, .20), (.60, .34)) if bridge else (
                   (0., 0.), (.29, 0.), (.46, .39), (.60, .58))
        initial = .15
    keys = ((brake, landing), (squat, ((0., initial), (.24, .30), (.52, .72), (.76, .94))),
            (rise, ((0., 1.), (.25, .87), (.55, .49), (.78, .16), (1., 0.))))
    return [(a+(b-a)*u, load) for (a, b), phase in keys for u, load in phase]


def _fold(scene, motion, actor, side):
    boot = actor.node_id(f'leg.{side}.boot')
    shaft = f'{boot}-shaft'
    gusset = f'{boot}-gusset'
    leather, gold, _, _ = _PALETTES[side]
    length = _VELA.leg_lengths[1]

    def commands(drawable):
        return drawable['geometry']['commands']

    # Pull the front throat six pixels up the shin and three toward its axis,
    # holding the cuff and heel-side leather. Bunch the bottom of the inlay
    # by the same load rather than drawing a stationary wrinkle over it.
    sleeve = _cut(leather, (-14, -42),
                  (-6, -45, 6, -46, 14, -42),
                  (12, -30, 8, -22, 9, -14),
                  (11, -6, 7, 3, 1, 6),
                  (-7, 6, -11, 3, -11, -3),
                  (-11, -14, -13, -32, -14, -42), shin_length=length)
    inlay = _cut(gold, (10, -38.5),
                 (3, -41, -5, -40, -11, -37),
                 (-10, -27, -9, -18, -2, -13),
                 (-6, -20, -5, -29, -6, -35),
                 (-1, -37, 5, -38, 10, -38.5), shin_length=length)
    tucked = _cut(leather, (3, -4),
                  (5, -5, 8, -4, 9, -2), (10, 0, 11, 2, 12, 3),
                  (9, 6, 6, 6, 3, 5), (2, 4, 1, -2, 3, -4), edge=(INK, 2.7))
    if side == 'near':
        pressed = _cut(leather, (5, -10),
                       (9, -11, 12, -8, 15, -4), (19, 0.5, 24, 3, 30, 6.8),
                       (24, 8.3, 14, 8.5, 7, 5), (3, 3, 3, -7, 5, -10))
        crease = _cut('392c49', (10, -4), (14, -4, 18, -.5, 23, 3.6),
                      (18, 1.8, 14, -1.7, 10, -4))
        ridge = _cut('604a64', (15, 0), (19, 1, 22, 3.3, 27, 5.6),
                     (22, 4.6, 18, 2.1, 15, 0))
    else:
        tucked = _cut(leather, (4, -6),
                      (4, -5, 5, -3, 7, -1), (8, 1, 10, 2, 12, 3),
                      (9, 6, 6, 6, 3, 5), (2, 4, 1, -2, 4, -6), edge=(INK, 2.7))
        # Enter under the shaft tangent, turn inward, then curve back out
        # into the vamp. A straight bridge would only move the V-notch.
        pressed = _cut(leather, (41, -6.6),
                       (37.8, -5.5, 34.5, -4.1, 34.6, -1.3), (34.6, 2.6, 39, 6.3, 43, 10.3),
                       (32, 10.8, 17, 11, 8, 6), (3, 2, 11, -18, 41, -6.6))
        crease = _cut('322d44', (13, -3.8), (19, -3.8, 23.5, -.1, 29, 4.8),
                      (23, 2.4, 18, -.6, 13, -3.8))
        ridge = _cut('55495f', (20, .8), (24, 1.7, 28.5, 4.3, 34, 7.7),
                     (28.6, 6.6, 23.8, 3.4, 20, .8))

    def folded(drawable):
        color = bytes(drawable['fill'][:3]).hex()
        return _cut(color, (7, 1), (7, 1, 7, 1, 7, 1), (7, 1, 7, 1, 7, 1)), commands(drawable)

    fit_ankle_folds(scene, boot=boot, shaft=shaft, compressed=commands(sleeve),
                    trim={f'{shaft}-inlay': commands(inlay)}, gusset_id=gusset,
                    gusset=tucked, loaded_gusset=commands(pressed), load=_ankle_load(motion.score, side),
                    gusset_load=_ankle_load(motion.score, side, bridge=True) if side == 'far' else None,
                    creases={f'{gusset}-crease': folded(crease), f'{gusset}-ridge': folded(ridge)})


def fit_vela(scene, motion, actor, *, flex=False, folds=False):
    """Install Vela's existing pilot on a cast scene before camera composition."""
    for side in ('near', 'far'):
        _fit(scene, actor, side)
        if flex or folds:
            _articulate(scene, motion, actor, side)
        if folds:
            _fold(scene, motion, actor, side)


def build(*, flex=False, folds=False):
    """Return T2 by default, T3 with ``flex=True``, or T4 with ``folds=True``."""
    scene, result, actor = build_cast('tall')
    fit_vela(scene, result.motion, actor, flex=flex, folds=folds)
    return scene
