"""Build the v0.11 reference stage: table, handled box, hinged door and bench.

From the repository root, with the cached native tools:

    umask 077
    source target/v08/env.sh
    python3 -B examples/objects_reference.py target/v011/reference

The bundle holds one editable 1080p24 project, a landmarks.json with the
contact points and key moments, and a contact sheet of the first exposure.
Props are plain graph groups with stable IDs so later tasks can attach
grips, arcs and seats without repainting the stage.
"""

import argparse
from functools import partial
import json
import os
from pathlib import Path
from shutil import copytree
import subprocess
from tempfile import TemporaryDirectory

from trazempo.graph import SceneGraph, rect
from trazempo.rig import profile_character

if __package__:
    from .cartoon import rgba
    from .cast_v07 import CAST, FPS, HEIGHT, T6_PROFILES, WIDTH
    from .cast_v07_art import paint
else:
    from cartoon import rgba
    from cast_v07 import CAST, FPS, HEIGHT, T6_PROFILES, WIDTH
    from cast_v07_art import paint

FLOOR = 980
DURATION = 4.0
# Standing hip height is the summed leg length at the chosen root scale.
_STAND = {'short': (1000, 2.0), 'tall': (430, 1.6), 'broad': (760, 1.8)}
KEY_MOMENTS = (
    ('reach', 0.5), ('grip', 1.0), ('lift', 1.5), ('carry', 2.0),
    ('place', 2.5), ('door', 3.0), ('sit', 3.5),
)


def _props(scene, include_box=True):
    """Add the four props and return their world-space contact landmarks."""
    scene.shape('floor', rect((0, FLOOR), (WIDTH, HEIGHT - FLOOR), fill=rgba('8a949c')), order=-2)
    scene.group('table')
    for channel, value in (('x', 1250), ('y', FLOOR)):
        scene.set_keyframes('table', channel, [(0, value, 'hold')])
    scene.shape('table-top', rect((-180, -380), (360, 20), fill=rgba('6d5844')), parent='table')
    for i, x in enumerate((-160, 140)):
        scene.shape(f'table-leg-{i}', rect((x, -360), (20, 360), fill=rgba('57452f')), parent='table')
    if include_box:
        scene.group('box', parent='table')
        for channel, value in (('x', 0), ('y', -380)):
            scene.set_keyframes('box', channel, [(0, value, 'hold')])
        scene.shape('box-body', rect((-80, -140), (160, 140), fill=rgba('b08954')), parent='box')
        scene.shape('box-lid', rect((-84, -150), (168, 10), fill=rgba('8f6c3f')), parent='box')
        for side, x in (('left', -80), ('right', 80)):
            scene.shape(f'box-handle-{side}', rect((x - 9, -78), (18, 16), fill=rgba('4c3a26')), parent='box')
    scene.group('door')
    for channel, value in (('x', 300), ('y', FLOOR)):
        scene.set_keyframes('door', channel, [(0, value, 'hold')])
    scene.shape('door-leaf', rect((0, -780), (150, 780), fill=rgba('7d6a55')), parent='door')
    scene.shape('door-handle', rect((122, -428), (16, 16), fill=rgba('d9c27a')), parent='door')
    scene.group('bench')
    for channel, value in (('x', 700), ('y', FLOOR)):
        scene.set_keyframes('bench', channel, [(0, value, 'hold')])
    scene.shape('bench-seat', rect((-140, -220), (280, 20), fill=rgba('6d5844')), parent='bench')
    for i, x in enumerate((-120, 100)):
        scene.shape(f'bench-leg-{i}', rect((x, -200), (20, 200), fill=rgba('57452f')), parent='bench')
    return {
        'floor': FLOOR,
        'table_top': [1250, FLOOR - 380],
        'box_handles': [[1250 - 80, FLOOR - 380 - 70], [1250 + 80, FLOOR - 380 - 70]],
        'door_hinge': [300, FLOOR],
        'door_handle_rest': [300 + 130, FLOOR - 420],
        'door_handle_radius': 130,
        'door_handle_height': 420,
        'bench_seat': [700, FLOOR - 220],
        'key_moments': {name: t for name, t in KEY_MOMENTS},
    }


def build(duration=DURATION):
    """Return ``(scene, landmarks)`` for the neutral reference stage."""
    scene = SceneGraph(WIDTH, HEIGHT, duration=duration, fps=FPS)
    scene.shape('backdrop', rect((0, 0), (WIDTH, FLOOR), fill=rgba('cdd4d7')), order=-3)
    landmarks = _props(scene)
    for body, (x, scale) in _STAND.items():
        proportions = next(p for name, _, p in T6_PROFILES if name == body)
        who = CAST[body].name.lower()
        actor = profile_character(proportions, paint=partial(paint, who=who, rear_arm=True)).instantiate(scene, who)
        hip = FLOOR - scale * sum(proportions.leg_lengths)
        for channel, value in (('x', x), ('y', hip), ('scale', scale)):
            scene.set_keyframes(actor.root_id, channel, [(0, value, 'hold')])
    return scene, landmarks


def write_reference(output, *, validator, renderer):
    """Stage the validated project, landmarks and contact sheet in a new directory."""
    output = Path(output)
    if output.exists() or output.is_symlink():
        raise FileExistsError(f'output already exists: {output}')
    scene, landmarks = build()
    with TemporaryDirectory(prefix='trazempo-objects-reference-') as scratch:
        staged = Path(scratch) / 'reference'
        staged.mkdir()
        scene.save(staged / 'project', validator=validator)
        preview = build(duration=1 / FPS)[0].save(staged / 'preview', validator=validator)
        frames = subprocess.run([renderer, preview], stdout=subprocess.PIPE, check=True, timeout=60).stdout
        size = WIDTH * HEIGHT * 4
        if len(frames) != size:
            raise RuntimeError('expected a single neutral exposure')
        subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-n', '-f', 'rawvideo', '-pixel_format', 'rgba',
                        '-video_size', f'{WIDTH}x{HEIGHT}', '-framerate', str(FPS), '-i', 'pipe:0',
                        '-frames:v', '1', '-update', '1', staged / 'contact-sheet.png'],
                       input=frames, check=True, timeout=60)
        (staged / 'landmarks.json').write_text(json.dumps(landmarks, indent=2) + '\n')
        copytree(staged, output)
    return output / 'contact-sheet.png'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output')
    args = parser.parse_args()
    sheet = write_reference(args.output,
                            validator=os.environ['TRAZEMPO_GRAPH'],
                            renderer=os.environ['TRAZEMPO_GRAPH_FRAMES'])
    print(f'reference stage written to {args.output}: {sheet}')


if __name__ == '__main__':
    main()