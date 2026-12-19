"""Render one shared-grip handoff from Pip to Oro (v0.11 T7).

    source target/v08/env.sh
    python3 -B examples/objects_handoff.py target/v011/handoff

Writes an editable project and a six-moment contact sheet (approach, grip,
carry to the exchange, shared grip after the transfer, receiver carry,
released). Pip lifts the reference box off the table, both wrists share the
same single prop node through [share0, share1], control transfers exactly
once at transfer, and Oro sets the box down on the table to his right. The
box is one prop node throughout and contact is continuous at every boundary.
"""

import argparse
import os
from functools import partial
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from trazempo.graph import SceneGraph, rect
from trazempo.handoff import hand_over
from trazempo.props import PropDefinition
from trazempo.rig import profile_character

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

TIMES = {'reach': 0.4, 'grip': 0.8, 'share0': 1.2, 'transfer': 1.5,
         'share1': 1.9, 'rest': 2.4, 'end': 3.0}
MOMENTS = (0.0, 0.8, 1.35, 1.7, 2.15, 2.9)
# Pip stands left of the table and Oro right of it; the box starts flush with
# the table's left edge and rests flush with its right edge.
GIVER_AT = (1150.0, 600.0)
RECEIVER_AT = (1350.0, 600.0)
STANDS = (('short', 1080.0, 2.0), ('broad', 1440.0, 1.8))
SCALE = 2.0


def build():
    scene = SceneGraph(WIDTH, HEIGHT, duration=3.2, fps=FPS)
    scene.shape('backdrop', rect((0, 0), (WIDTH, FLOOR), fill=rgba('cdd4d7')), order=-3)
    _props(scene, include_box=False)
    proportions = {name: p for name, _, p in T6_PROFILES}
    actors = {}
    for body, x, scale in STANDS:
        who = CAST[body].name.lower()
        actor = profile_character(proportions[body],
                                  paint=partial(paint, who=who, rear_arm=True)).instantiate(scene, who)
        hip = FLOOR - scale * sum(proportions[body].leg_lengths)
        for channel, value in (('x', x), ('y', hip), ('scale', scale)):
            scene.set_keyframes(actor.root_id, channel, [(0, value, 'hold')])
        actors[body] = actor
    box = PropDefinition('box', width=160, height=140).instantiate(scene, 'handoff', at=GIVER_AT)
    hand_over(scene, actors['short'], actors['broad'], box,
              proportions['short'], proportions['broad'], TIMES,
              giver_at=GIVER_AT, receiver_at=RECEIVER_AT, scale=SCALE)
    return scene


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    if args.output.exists():
        parser.exit(1, f'error: output already exists: {args.output}\n')
    scene = build()
    with TemporaryDirectory(prefix='trazempo-handoff-') as scratch:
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
    print(f'handoff take written to {args.output}')


if __name__ == '__main__':
    main()
