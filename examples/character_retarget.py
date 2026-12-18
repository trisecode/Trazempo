"""Paint the same timed courier score on the short, tall, or broad profile."""

import argparse

from trazempo.graph import GraphError, SceneGraph, line, rect, stroke
from trazempo.motions import MotionScore
from trazempo.retarget import retarget_motion
from trazempo.rig import profile_character

if __package__:
    from .cartoon import rgba
    from .character_rigs import CAST, paint
else:
    from cartoon import rgba
    from character_rigs import CAST, paint

WIDTH, HEIGHT, FPS = 1440, 720, 24
ORIGIN, FLOOR = 180, 625
BODIES = tuple(name for name, _, _ in CAST)


def study_score():
    return MotionScore().repeat('walk', 2).retime('run', 36/FPS)


def build(body, score=None, *, painter=paint):
    """Return the scene, retarget report, and instance; painter roles remain available."""
    try:
        proportions = next(p for name, _, p in CAST if name == body)
    except StopIteration:
        raise ValueError(f'unknown retarget body: {body}') from None
    score = study_score() if score is None else score
    result = retarget_motion(score, proportions, origin_x=ORIGIN, floor_y=FLOOR)
    scene = SceneGraph(WIDTH, HEIGHT, duration=score.duration, fps=FPS)
    scene.shape('paper', rect((0, 0), (WIDTH, HEIGHT), fill=rgba('f6ebd9')), order=-4)
    scene.shape('ground', rect((0, FLOOR), (WIDTH, HEIGHT-FLOOR), fill=rgba('e8d8bd')), order=-3)
    rule = stroke(rgba('baa98c'), 1)
    scene.shape('horizon', line((0, FLOOR), (WIDTH, FLOOR), stroke=rule), order=-2)
    for x in range(20, WIDTH, 40):
        length = 14 if (x-ORIGIN) % 160 == 0 else 6
        scene.shape(f'mark-{x}', line((x, FLOOR+2), (x, FLOOR+length), stroke=rule), order=-1)
    actor = profile_character(proportions, paint=painter).instantiate(scene, 'courier')
    result.apply(actor)
    return scene, result, actor


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', help='new project directory for graph.json')
    parser.add_argument('--body', choices=BODIES, required=True, help='profile to paint')
    parser.add_argument('--validator', required=True, help='prebuilt validate_graph executable')
    args = parser.parse_args()
    try:
        scene, result, _ = build(args.body)
        scene.save(args.output, validator=args.validator)
    except (GraphError, OSError, ValueError) as error:
        parser.exit(1, f'error: {error}\n')
    print(f'Saved graph.json: {args.body}, {len(result.reused_actions)} reused actions, '
          f'{len(result.overrides)} curve overrides.')


if __name__ == '__main__':
    main()
