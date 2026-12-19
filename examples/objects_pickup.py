"""Render one pick-carry-place cycle of the reference box (v0.11 T3).

    source target/v08/env.sh
    python3 -B examples/objects_pickup.py target/v011/pickup

Writes an editable project and a six-moment contact sheet (rest, grip, lift,
carry, place, released). The wrist and the prop share one path, so contact is
continuous at every phase boundary.
"""

import argparse
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from trazempo.manipulation import pick_and_place
from trazempo.props import PropDefinition

if __package__:
    from .objects_reference import FLOOR, KEY_MOMENTS, _props, _STAND
    from .cast_v07 import FPS, HEIGHT, WIDTH
else:
    from objects_reference import FLOOR, KEY_MOMENTS, _props, _STAND
    from cast_v07 import FPS, HEIGHT, WIDTH

from trazempo.graph import SceneGraph, rect
from trazempo.rig import profile_character
if __package__:
    from .cast_v07 import CAST, T6_PROFILES
    from .cast_v07_art import paint
    from .cartoon import rgba
else:
    from cast_v07 import CAST, T6_PROFILES
    from cast_v07_art import paint
    from cartoon import rgba

TIMES = {'reach': 0.4, 'grip': 0.8, 'lift': 1.2, 'place': 2.0, 'release': 2.4, 'end': 3.0}
MOMENTS = (0.0, 0.8, 1.2, 1.6, 2.4, 2.9)


def build():
    scene = SceneGraph(WIDTH, HEIGHT, duration=3.2, fps=FPS)
    scene.shape('backdrop', rect((0, 0), (WIDTH, FLOOR), fill=rgba('cdd4d7')), order=-3)
    _props(scene, include_box=False)
    proportions = next(p for name, _, p in T6_PROFILES if name == 'short')
    actor = profile_character(proportions, paint=lambda *a: paint(*a, who='pip', rear_arm=True)).instantiate(scene, 'pip')
    x, scale = _STAND['short']
    hip = FLOOR - scale * sum(proportions.leg_lengths)
    for channel, value in (('x', 1060.0), ('y', hip), ('scale', scale)):
        scene.set_keyframes(actor.root_id, channel, [(0, value, 'hold')])
    box = PropDefinition('box', width=160, height=140).instantiate(scene, 'carry', at=(1250.0, 600.0))
    pick_and_place(scene, actor, box, proportions, rest=(1250.0, 600.0), place=(1120.0, 600.0),
                   times=TIMES, lift=140.0)
    return scene


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    if args.output.exists():
        parser.exit(1, f'error: output already exists: {args.output}\n')
    scene = build()
    with TemporaryDirectory(prefix='trazempo-pickup-') as scratch:
        staged = Path(scratch)
        project = scene.save(staged / 'project', validator=os.environ['TRAZEMPO_GRAPH'])
        frames = subprocess.run([os.environ['TRAZEMPO_GRAPH_FRAMES'], project],
                                stdout=subprocess.PIPE, check=True, timeout=120).stdout
        size = WIDTH * HEIGHT * 4
        picked = b''.join(frames[round(t * FPS) * size:(round(t * FPS) + 1) * size] for t in MOMENTS)
        subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-n', '-f', 'rawvideo', '-pixel_format', 'rgba',
                        '-video_size', f'{WIDTH}x{HEIGHT}', '-framerate', str(FPS), '-i', 'pipe:0', '-vf',
                        'scale=640:360:flags=area,tile=3x2:padding=4:margin=4:color=0x293943',
                        '-frames:v', '1', '-update', '1', staged / 'contact-sheet.png'],
                       input=picked, check=True, timeout=60)
        args.output.mkdir(parents=True)
        os.replace(project, args.output / 'project')
        os.replace(staged / 'contact-sheet.png', args.output / 'contact-sheet.png')
    print(f'pickup take written to {args.output}')


if __name__ == '__main__':
    main()