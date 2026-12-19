"""Render a light-vs-heavy two-hand carry of the reference box (v0.11 T4).

    source target/v08/env.sh
    python3 -B examples/objects_weight.py target/v011/weight

Writes two editable projects (one take per weight) and one side-by-side
contact sheet: the same box on the same table, lifted by both hands with the
light profile in the left column and the heavy profile on the right. The
heavy take coils deeper, leaves the table later, rises slower and brakes
longer before the release, while both soles stay planted.
"""

import argparse
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from trazempo.graph import SceneGraph, rect
from trazempo.props import PropDefinition
from trazempo.rig import profile_character
from trazempo.weight import apply_two_hand_carry

if __package__:
    from .objects_reference import FLOOR, _props
    from .cast_v07 import FPS, HEIGHT, T6_PROFILES, WIDTH
    from .cast_v07_art import paint
    from .cartoon import rgba
else:
    from objects_reference import FLOOR, _props
    from cast_v07 import FPS, HEIGHT, T6_PROFILES, WIDTH
    from cast_v07_art import paint
    from cartoon import rgba

TIMES = {'reach': 0.4, 'grip': 0.8, 'lift': 1.2, 'place': 2.0, 'release': 2.4, 'end': 3.0}
MOMENTS = (1.05, 1.3, 2.1, 2.9)
REST = (1270.0, 600.0)
PLACE = (1280.0, 600.0)
LIFT = 60.0


def build(weight):
    """Stage one two-hand take of the reference box with the given weight."""
    scene = SceneGraph(WIDTH, HEIGHT, duration=3.2, fps=FPS)
    scene.shape('backdrop', rect((0, 0), (WIDTH, FLOOR), fill=rgba('cdd4d7')), order=-3)
    _props(scene, include_box=False)
    proportions = next(p for name, _, p in T6_PROFILES if name == 'short')
    actor = profile_character(proportions,
                              paint=lambda *a: paint(*a, who='pip', rear_arm=True)).instantiate(scene, 'pip')
    hip = FLOOR - 2.0 * sum(proportions.leg_lengths)
    for channel, value in (('x', 1060.0), ('y', hip), ('scale', 2.0)):
        scene.set_keyframes(actor.root_id, channel, [(0, value, 'hold')])
    box = PropDefinition('box', width=100).instantiate(scene, 'crate', at=REST)
    apply_two_hand_carry(scene, actor, box, proportions, times=TIMES, rest=REST,
                         place=PLACE, lift=LIFT, weight=weight)
    return scene


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    if args.output.exists():
        parser.exit(1, f'error: output already exists: {args.output}\n')
    size = WIDTH * HEIGHT * 4
    with TemporaryDirectory(prefix='trazempo-weight-') as scratch:
        staged = Path(scratch)
        takes = {}
        published = []
        for weight in ('light', 'heavy'):
            scene = build(weight)
            project = scene.save(staged / f'project-{weight}',
                                 validator=os.environ['TRAZEMPO_GRAPH'])
            takes[weight] = subprocess.run([os.environ['TRAZEMPO_GRAPH_FRAMES'], project],
                                           stdout=subprocess.PIPE, check=True,
                                           timeout=120).stdout
            published.append((weight, project))
        picked = b''.join(
            takes[weight][round(t * FPS) * size:(round(t * FPS) + 1) * size]
            for t in MOMENTS for weight in ('light', 'heavy'))
        # rows read light | heavy at the same moment
        subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-n', '-f', 'rawvideo',
                        '-pixel_format', 'rgba', '-video_size', f'{WIDTH}x{HEIGHT}',
                        '-framerate', str(FPS), '-i', 'pipe:0', '-vf',
                        'scale=640:360:flags=area,tile=2x4:padding=4:margin=4:color=0x293943',
                        '-frames:v', '1', '-update', '1', staged / 'contact-sheet.png'],
                       input=picked, check=True, timeout=60)
        args.output.mkdir(parents=True)
        for weight, project in published:
            os.replace(project, args.output / f'project-{weight}')
        os.replace(staged / 'contact-sheet.png', args.output / 'contact-sheet.png')
    print(f'weight takes written to {args.output}')


if __name__ == '__main__':
    main()
