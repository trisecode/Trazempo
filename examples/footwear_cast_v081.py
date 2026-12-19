"""Opt in to the fitted cast on v0.8's fixed and effects camera plates."""

from pathlib import Path

from trazempo.folds import fit_ankle_folds
from trazempo.footwear import fit_footwear
from trazempo.reach import SOLE_HEEL, SOLE_TOE
from trazempo.shoe_materials import REINFORCED_LEATHER, SPRING_KNIT
from trazempo.sole import fit_sole

if __package__:
    from .camera_v08 import choreograph, compose
    from .cast_v07 import BODIES, build as build_original
    from .cast_v07_art import INK
    from .footwear_v081 import _ankle_load, _cut, fit_vela
else:
    from camera_v08 import choreograph, compose
    from cast_v07 import BODIES, build as build_original
    from cast_v07_art import INK
    from footwear_v081 import _ankle_load, _cut, fit_vela

__all__ = ['build', 'write_cast']

_PALETTES = {
    'short': {'near': ('286f70', 'fac77c', 'c8574e', '226062', '378487'),
              'far': ('2c4d58', 'a98a71', '944951', '263f49', '3d626e')},
    'broad': {'near': ('77513a', 'e3a76a', '9c704f', '634432', '8d6548'),
              'far': ('543e38', 'ac7651', '795748', '483531', '684d42')},
}


def _commands(drawable):
    return drawable['geometry']['commands']


def _pip(boot, length, palette):
    material = SPRING_KNIT
    h, c = material.cuff_height, material.compression
    leather, flash, wrap, _, _ = palette

    def sleeve(load):
        return _cut(leather, (-14, -h),
                    (-6, -h-1.8, 6, -h-2.2, 14, -h),
                    (13, -14, 11.5-load, -8-load*c, 11-load, -4-load*c),
                    (11-load, 1, 7, 5.7, 0, 5.7),
                    (-8, 5.5, -11, 1.2, -11, -3), (-11, -8, -13, -14, -14, -h),
                    edge=(INK, 2.7), shin_length=length)

    def band(load):
        return _cut(wrap, (-12.8, -h+1.7),
                    (-5, -h, 6, -h-.1, 12.5, -h+1.6),
                    (12.2, -h+3, 11.5-load, -h+6, 10.8-load, -h+7.8-load),
                    (4, -h+6.8-load, -5, -h+7.2, -11.5, -h+8.5),
                    (-12., -h+6.8, -12.7, -h+3.6, -12.8, -h+1.7), shin_length=length)

    lower = _cut(leather, (-21.4, 17.8),
                 (-22.3, 12, -20.3, 5, -16, 0), (-10, -7, 2, -8, 10, -3.5),
                 (18, 1.5, 22, 4.2, 31, 6.3), (41, 6.2, 46.4, 9.3, 46.6, 17.5),
                 (29, 18.1, -5, 17.9, -21.4, 17.8), edge=(INK, 2.7))
    # Below the shaft overlap: keep the lightning stripe uninterrupted as
    # the knit collar leans independently of the foot.
    speed = _cut(flash, (-18, 7.8), (-6, 7.1, 6, 6.6, 12, 6.8), (21, 7.8, 33, 10.2, 41, 12.4),
                 (33, 12.8, 21, 11.3, 11, 10.2), (0, 10.3, -10, 12.1, -19, 14.1),
                 (-19, 12.1, -18.6, 9.2, -18, 7.8))
    return sleeve, {f'{boot}-ankle-wrap': band}, 'pip-spring-shoe', lower, {'speed-flash': speed}, ()


def _oro(boot, length, palette):
    material = REINFORCED_LEATHER
    h, c = material.cuff_height, material.compression
    leather, metal, facing, _, _ = palette

    def sleeve(load):
        return _cut(leather, (-18.6, -h),
                    (-8, -h-2.8, 9, -h-3.6, 18.6, -h),
                    (17.1, -22, 15.7-load, -14-load*c, 15.5-load, -8-load*c),
                    (15.7-load, -1.8, 10.4, 5, 2, 5.6),
                    (-9.5, 6, -15, 2.5, -15, -4), (-15.1, -13, -17, -23, -18.6, -h),
                    edge=(INK, 2.7), shin_length=length)

    def collar(load):
        return _cut(facing, (-16.7, -h+1.4),
                    (-8, -h-.9, 9, -h-1.8, 16.6, -h+1.4),
                    (16.2, -h+2.5, 16, -h+3.1, 15.8, -h+3.6),
                    (8, -h+.7, -7, -h+1.3, -16.1, -h+3.5),
                    (-16.2, -h+2.8, -16.6, -h+2, -16.7, -h+1.4), shin_length=length)

    def hardware(i):
        def bar(load):
            y = -h+7+i*5.7-load*c*i/2
            x = 14.3-load*i/2
            return _cut(None, (-1.4+i*.8, y+.6), (4, y+.3, 9, y-.7, x, y-.9),
                        edge=(metal, 2.6), shin_length=length)
        return bar

    trims = {f'{boot}-shaft-facing': collar,
             **{f'{boot}-boot-hardware-{i}': hardware(i) for i in range(3)}}
    lower = _cut(leather, (-21.5, 17.8),
                 (-22.1, 10, -19.2, 1.2, -13.5, -4.9), (-8, -9.4, 2, -10, 10, -5),
                 (16, -1.6, 22, 3.1, 31, 4.1), (39, 2.9, 47.3, 3.4, 46.6, 17.5),
                 (28, 18, -5, 18, -21.5, 17.8), edge=(INK, 2.7))
    heel = _cut('3c3b3f', (-20.9, 15.8),
                (-20.4, 10.8, -19, 5, -15.1, 1.7), (-12.7, .5, -10.7, .1, -9.6, 3.1),
                (-9, 6.4, -9, 12, -9.3, 15.4), (-13, 16, -17.5, 16.1, -20.9, 15.8))
    shine = _cut(facing, (30, 10.2), (33, 7.9, 39, 6.5, 43.6, 8.1),
                 (40.8, 7.8, 35.1, 8.4, 30, 10.2))
    return sleeve, trims, 'oro-steel-toe', lower, {'heel-piece': heel, 'toe-plate-shine': shine}, (
        'toe-plate', 'toe-plate-shine')


def _gusset(scene, motion, boot, shaft, sleeve, trims, palette, side, *, soft):
    leather, _, _, shadow, light = palette
    name = f'{boot}-gusset'
    tucked = _cut(leather, (4, -3),
                  (5, -4.5, 8, -3.5, 9, -2), (10, 0, 11, 2, 12, 3),
                  (9, 6, 6, 6, 3, 5), (2, 4, 1, -1, 4, -3), edge=(INK, 2.7))
    if soft:
        pressed = _cut(leather, (6, -9),
                       (10, -9, 12, -6, 15, -3), (17.5, .1, 22, 1.9, 27, 5.6),
                       (23, 6.9, 15, 6.5, 7, 4), (4, 3.5, 3.4, -6, 6, -9))
        crease = _cut(shadow, (9, -3), (13, -3.8, 17, -.8, 20, 2.9),
                      (16, 1.6, 12, -1.4, 9, -3))
        ridge = _cut(light, (13, -.4), (16, 0, 19, 2, 22, 4.3),
                     (18.4, 3, 15, 1.8, 13, -.4))
    else:
        pressed = _cut(leather, (8, -10),
                       (13, -11, 17, -7, 20, -3.5), (22, -.7, 24.2, 3, 29, 5.6),
                       (24, 7, 14, 8.5, 7, 6), (4, 3.2, 4.2, -7.5, 8, -10))
        crease = _cut(shadow, (10, -4), (14, -3.7, 18, -1, 22, 2.2),
                      (17.7, .6, 13.5, -1.8, 10, -4))
        ridge = _cut(light, (15, -.2), (18, .5, 21.4, 2.5, 24, 4.5),
                     (20.1, 3.7, 17.3, 2, 15, -.2))
    neutral = ((7, 1), (7, 1, 7, 1, 7, 1), (7, 1, 7, 1, 7, 1))
    fit_ankle_folds(scene, boot=boot, shaft=shaft, compressed=_commands(sleeve(1)),
                    gusset_id=name, gusset=tucked, loaded_gusset=_commands(pressed),
                    load=_ankle_load(motion.score, side), trim={k: _commands(f(1)) for k, f in trims.items()},
                    creases={f'{name}-crease': (_cut(shadow, *neutral), _commands(crease)),
                             f'{name}-ridge': (_cut(light, *neutral), _commands(ridge))})


def _fit(scene, motion, actor, body, side):
    role = f'leg.{side}'
    boot, leg = (actor.node_id(f'{role}.{part}') for part in ('boot', 'target'))
    shaft = f'{boot}-shaft'
    soft = body == 'short'
    material, painter = (SPRING_KNIT, _pip) if soft else (REINFORCED_LEATHER, _oro)
    palette = _PALETTES[body][side]
    sleeve, trims, lower_id, lower, lower_trim, cap = painter(boot, motion.proportions.leg_lengths[1], palette)
    fit_footwear(scene, leg=leg, boot=boot, sleeve_id=shaft, sleeve=sleeve(0),
                 lower_id=f'{boot}-{lower_id}', lower=lower, sleeve_trim={k: f(0) for k, f in trims.items()},
                 lower_trim={f'{boot}-{name}': art for name, art in lower_trim.items()})

    def plants(mark):
        return [(c.start, c.end) for c in motion.contacts if c.role == f'{role}.{mark}']

    fit_sole(scene, boot=boot, heel=SOLE_HEEL, toe=SOLE_TOE, ball_x=26,
             layers=(f'{boot}-{part}' for part in ('sole', 'welt', lower_id, *(k for k in lower_trim if k not in cap))),
             rigid_layers=(f'{boot}-{k}' for k in cap), heel_plants=plants('heel'), toe_plants=plants('toe'),
             flexibility=material.flexibility, release=material.release)
    _gusset(scene, motion, boot, shaft, sleeve, trims, palette, side, soft=soft)


def build(body):
    """Return fixed/effects SceneGraphs for short (Pip), tall (Vela), or broad (Oro)."""
    plate, result, actor = build_original(body)
    if body == 'tall':
        fit_vela(plate, result.motion, actor, folds=True)
    else:
        for side in ('near', 'far'):
            _fit(plate, result.motion, actor, body, side)
    plan = choreograph(result.motion, fps=plate.fps, viewport=(plate.width, plate.height))
    _, effects = compose(plate, plan)
    return {'fixed': plate, 'effects': effects}


def write_cast(output, *, validator):
    """Validate and save all six projects below a fresh output directory."""
    root = Path(output)
    root.mkdir(parents=True, exist_ok=False)
    projects = {}
    for body in BODIES:
        for take, scene in build(body).items():
            project = root/body/take/'project'
            project.parent.mkdir(parents=True)
            projects[body, take] = scene.save(project, validator=validator)
    return projects
