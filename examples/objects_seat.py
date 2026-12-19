"""Render one sit-and-stand take of Oro at the reference bench (v0.11 T6).

    source target/v08/env.sh
    python3 -B examples/objects_seat.py target/v011/seat

Writes an editable project and a six-moment contact sheet (standing, descent,
seated, hold, rise, standing again). The root carries the hips onto the seat
while both ankle targets are re-keyed against the moving root, so the feet
stay planted at one world point with the heels on the floor.
"""

import argparse
import os
from functools import partial
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from trazempo.graph import SceneGraph, rect
from trazempo.rig import profile_character
from trazempo.seats import sit_and_stand, stand_x_for

if __package__:
    from .cast_v07 import CAST, FPS, HEIGHT, T6_PROFILES, WIDTH
    from .cast_v07_art import paint
    from .cartoon import rgba
    from .objects_reference import FLOOR, _props
else:
    from cast_v07 import CAST, FPS, HEIGHT, T6_PROFILES, WIDTH
    from cast_v07_art import paint
    from cartoon import rgba
    from objects_reference import FLOOR, _props

BODY, SCALE = 'broad', 1.8
TIMES = {'start': 0.6, 'seated': 1.4, 'rise': 2.2, 'end': 3.0}
MOMENTS = (0.0, 1.0, 1.6, 2.0, 2.6, 3.1)


def build():
    scene = SceneGraph(WIDTH, HEIGHT, duration=3.2, fps=FPS)
    scene.shape('backdrop', rect((0, 0), (WIDTH, FLOOR), fill=rgba('cdd4d7')), order=-3)
    landmarks = _props(scene, include_box=False)
    proportions = next(p for name, _, p in T6_PROFILES if name == BODY)
    who = CAST[BODY].name.lower()
    actor = profile_character(proportions, paint=partial(paint, who=who, rear_arm=True)).instantiate(scene, who)
    seat = landmarks['bench_seat']
    root_at = (stand_x_for(seat, proportions, SCALE), FLOOR - SCALE * sum(proportions.leg_lengths))
    sit_and_stand(scene, actor, seat, proportions, TIMES, root_at, SCALE)
    return scene


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    if args.output.exists():
        parser.exit(1, f'error: output already exists: {args.output}\n')
    scene = build()
    with TemporaryDirectory(prefix='trazempo-seat-') as scratch:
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
    print(f'seat take written to {args.output}')


if __name__ == '__main__':
    main()
