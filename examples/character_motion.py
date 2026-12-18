"""The printmaker's courier walks, runs, brakes, squats, rises, punches and recovers."""

import argparse

from trazempo.graph import GraphError, SceneGraph, line, rect, stroke
from trazempo.motions import MotionScore, compile_motion
from trazempo.rig import ProfileProportions, profile_character

if __package__:
    from .cartoon import rgba
    from .character_rigs import paint
else:
    from cartoon import rgba
    from character_rigs import paint

WIDTH, HEIGHT, FPS = 1280, 700, 24
ORIGIN, FLOOR = 180, 625
STUDIES = ('default', 'repeat-walk', 'retime-run')


def build(study='default'):
    """Return the painted scene, compiled motion and instance used by the native proof."""
    score = MotionScore()
    if study == 'repeat-walk':
        score = score.repeat('walk', 2)
    elif study == 'retime-run':
        score = score.retime('run', 36/FPS)
    elif study != 'default':
        raise ValueError(f'unknown motion study: {study}')
    proportions = ProfileProportions()
    motion = compile_motion(score, proportions, origin_x=ORIGIN, floor_y=FLOOR)

    scene = SceneGraph(WIDTH, HEIGHT, duration=score.duration, fps=FPS)
    scene.shape('paper', rect((0, 0), (WIDTH, HEIGHT), fill=rgba('f6ebd9')), order=-4)
    scene.shape('ground', rect((0, FLOOR), (WIDTH, HEIGHT-FLOOR), fill=rgba('e8d8bd')), order=-3)
    scene.shape('horizon', line((0, FLOOR), (WIDTH, FLOOR), stroke=stroke(rgba('baa98c'), 1)), order=-2)
    for x in range(20, WIDTH, 40):
        end = FLOOR + (14 if (x-ORIGIN) % 160 == 0 else 6)
        scene.shape(f'mark-{x}', line((x, FLOOR+2), (x, end), stroke=stroke(rgba('baa98c'), 1)), order=-1)

    actor = profile_character(proportions, paint=paint).instantiate(scene, 'courier')
    motion.apply(actor)
    return scene, motion, actor


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', help='new project directory for graph.json')
    parser.add_argument('--validator', required=True, help='prebuilt validate_graph executable')
    parser.add_argument('--study', choices=STUDIES, default='default', help='score variation (default: %(default)s)')
    args = parser.parse_args()
    try:
        scene, _, _ = build(args.study)
        scene.save(args.output, validator=args.validator)
    except (GraphError, OSError, ValueError) as error:
        parser.exit(1, f'error: {error}\n')
    print('Saved graph.json.')


if __name__ == '__main__':
    main()
