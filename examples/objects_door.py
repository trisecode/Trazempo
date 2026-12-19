"""Render one door-opening take of the reference stage (v0.11 T5).

    source target/v08/env.sh
    python3 -B examples/objects_door.py target/v011/door

Writes an editable project and a six-moment contact sheet (rest, contact,
grip, swing, full open, released). The door group rotates on its hinge while
Vela's near wrist rides the handle arc exactly; the run also reports the
worst reach usage, the contact error at the sampled frames and the leaf
clearance against the actor box at the final angle.
"""

import argparse
from functools import partial
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from trazempo.doors import actor_bbox, leaf_margin, open_door
from trazempo.graph import SceneGraph, rect
from trazempo.manipulation import sample_keys
from trazempo.props import PropDefinition, PropInstance
from trazempo.rig import profile_character

if __package__:
    from .cast_v07 import FPS, HEIGHT, T6_PROFILES, WIDTH
    from .cast_v07_art import paint
    from .cartoon import rgba
    from .objects_reference import FLOOR, _props, _STAND
else:
    from cast_v07 import FPS, HEIGHT, T6_PROFILES, WIDTH
    from cast_v07_art import paint
    from cartoon import rgba
    from objects_reference import FLOOR, _props, _STAND

from math import cos, hypot, radians, sin

TIMES = {'reach': 0.4, 'contact': 0.8, 'open': 1.0, 'release': 2.2, 'end': 2.8}
ANGLE = -12.0
MOMENTS = (0.0, 0.8, 1.0, 1.6, 2.2, 2.9)


def _door_view(landmarks):
    """A PropInstance view of the door group painted by objects_reference._props."""
    return PropInstance(PropDefinition('door', width=150, height=780,
                                       handle_radius=landmarks['door_handle_radius'],
                                       handle_height=landmarks['door_handle_height']),
                        'door', tuple(landmarks['door_hinge']))


def _handle_world(hinge, grip, degrees):
    c, s = cos(radians(degrees)), sin(radians(degrees))
    return (hinge[0] + grip[0] * c - grip[1] * s, hinge[1] + grip[0] * s + grip[1] * c)


def build():
    """Stage the reference take, open the door for Vela and report the checks."""
    scene = SceneGraph(WIDTH, HEIGHT, duration=3.2, fps=FPS)
    scene.shape('backdrop', rect((0, 0), (WIDTH, FLOOR), fill=rgba('cdd4d7')), order=-3)
    landmarks = _props(scene)
    door = _door_view(landmarks)
    proportions = next(p for name, _, p in T6_PROFILES if name == 'tall')
    actor = profile_character(proportions,
                              paint=partial(paint, who='vela', rear_arm=True)).instantiate(scene, 'vela')
    scale = _STAND['tall'][1]
    hip = FLOOR - scale * sum(proportions.leg_lengths)
    for channel, value in (('x', 530.0), ('y', hip), ('scale', scale)):
        scene.set_keyframes(actor.root_id, channel, [(0, value, 'hold')])
    plan = open_door(scene, actor, door, proportions, TIMES, ANGLE)

    motion = next(n for n in scene.snapshot()['nodes'] if n['id'] == actor.root_id)['motion']
    rx, ry = motion['x'][0][1], motion['y'][0][1]
    shoulder = (rx + scale * 0.08 * proportions.torso_width,
                ry - scale * 0.86 * proportions.torso_length)
    grip = door.grips['handle']
    reach = max(hypot(wx - shoulder[0], wy - shoulder[1]) / scale
                for _, (wx, wy), _ in plan['wrist'])
    target = next(n for n in scene.snapshot()['nodes']
                  if n['id'] == actor.node_id('arm.near.target'))['motion']
    error = 0.0
    for t, _world, _ in plan['wrist']:
        if TIMES['open'] <= t <= TIMES['release']:
            x = sample_keys([(s * scene.duration, v, c) for s, v, c in target['x']], t)
            y = sample_keys([(s * scene.duration, v, c) for s, v, c in target['y']], t)
            wrist = (rx + scale * (0.08 * proportions.torso_width + x),
                     ry + scale * (-0.86 * proportions.torso_length + y))
            span = TIMES['release'] - TIMES['open']
            theta = ANGLE * ((t - TIMES['open']) / span)
            expected = _handle_world(door.at, grip, theta)
            error = max(error, hypot(wrist[0] - expected[0], wrist[1] - expected[1]))
    margin = leaf_margin(door, ANGLE, actor_bbox(scene, actor, proportions))
    print(f'reach worst {reach:.1f} of {sum(proportions.arm_lengths):.0f} px; '
          f'contact error {error:.3f} px over '
          f'{sum(1 for t, *_ in plan["wrist"] if TIMES["open"] <= t <= TIMES["release"])} frames; '
          f'leaf margin {margin:.1f} px at {ANGLE:g} deg')
    return scene


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    if args.output.exists():
        parser.exit(1, f'error: output already exists: {args.output}\n')
    scene = build()
    with TemporaryDirectory(prefix='trazempo-door-') as scratch:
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
    print(f'door take written to {args.output}')


if __name__ == '__main__':
    main()
