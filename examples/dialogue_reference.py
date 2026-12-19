"""Build editable neutral dialogue close-ups of Pip, Vela and Oro.

From the repository root, with the cached native tools and FFmpeg:

    umask 077
    source target/v08/env.sh
    python3 -B examples/dialogue_reference.py target/v010/portraits/reference

The fresh output bundle contains a two-exposure graph project per performer
and a contact sheet of their first exposures (left to right: Pip, Vela, Oro).
For a longer take, pass the desired duration in seconds to ``build`` and use
``trazempo.face.apply_face`` on the returned actor's independent controls.
"""

import argparse
from functools import partial
import os
from pathlib import Path
from shutil import copytree
import subprocess
from tempfile import TemporaryDirectory

from trazempo.face import apply_face
from trazempo.graph import GraphError, SceneGraph, rect
from trazempo.rig import profile_character

if __package__:
    from .cartoon import rgba
    from .cast_v07 import CAST, FPS, HEIGHT, T6_PROFILES, WIDTH
    from .cast_v07_art import paint
else:
    from cartoon import rgba
    from cast_v07 import CAST, FPS, HEIGHT, T6_PROFILES, WIDTH
    from cast_v07_art import paint

# Keep the complete head in frame and align the eyelines; only the shoulders
# may meet the lower edge. Scaling at the root leaves face edits in cast-study units.
_FRAMING = {'short': (918, 6.8), 'tall': (890, 6.1), 'broad': (918, 6.7)}
_REFERENCE_FRAMES = 2


def build(body, duration):
    """Return ``(scene, actor)`` at 1080p24 for short/Pip, tall/Vela or broad/Oro.

    Duration is in seconds. Pose and framing hold throughout the take; edit
    the returned instance via its ``face.*`` roles without repainting it.
    """
    if body not in CAST:
        raise ValueError(f'unknown cast body: {body}')
    who = CAST[body].name.lower()
    proportions = next(p for name, _, p in T6_PROFILES if name == body)
    scene = SceneGraph(WIDTH, HEIGHT, duration=duration, fps=FPS)
    scene.shape('portrait-backdrop', rect((0, 0), (WIDTH, HEIGHT), fill=rgba('cdd4d7')), order=-1)
    actor = profile_character(proportions, paint=partial(paint, who=who, rear_arm=True)).instantiate(scene, who)
    head_y, scale = _FRAMING[body]
    # The rig root is at the hips, one torso length below the head anchor.
    for channel, value in (('x', 915), ('y', head_y + scale * proportions.torso_length), ('scale', scale)):
        scene.set_keyframes(actor.root_id, channel, [(0, value, 'hold')])
    apply_face(actor, eye=[(0, 1)], brow=[(0, 0)], mouth=[(0, 0)], gaze=[(0, (0, 0))])
    return scene, actor


def _reference_frame(project, renderer):
    rgba_frames = subprocess.run([renderer, project], stdout=subprocess.PIPE,
                                 check=True, timeout=60).stdout
    size = WIDTH * HEIGHT * 4
    if len(rgba_frames) != _REFERENCE_FRAMES * size:
        raise RuntimeError(f'{project.parent.name}: expected {_REFERENCE_FRAMES} native RGBA exposures')
    first = rgba_frames[:size]
    if any(rgba_frames[start:start+size] != first for start in range(size, len(rgba_frames), size)):
        raise RuntimeError(f'{project.parent.name}: neutral portrait changed between exposures')
    return first


def write_reference(output, *, validator, renderer):
    """Stage the validated projects and rendered contact sheet in a new directory."""
    output = Path(output)
    if output.exists() or output.is_symlink():
        raise FileExistsError(f'output already exists: {output}')
    with TemporaryDirectory(prefix='trazempo-dialogue-reference-') as scratch:
        staged = Path(scratch) / 'portraits'
        frames = []
        for body in CAST:
            scene, actor = build(body, _REFERENCE_FRAMES / FPS)
            take = staged / actor.root_id
            take.mkdir(parents=True)
            project = scene.save(take / 'project', validator=validator)
            frames.append(_reference_frame(project, renderer))
        subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-n', '-f', 'rawvideo', '-pixel_format', 'rgba',
                        '-video_size', f'{WIDTH}x{HEIGHT}', '-framerate', str(FPS), '-i', 'pipe:0', '-vf',
                        f'scale=640:360:flags=area,tile={len(frames)}x1:padding=4:margin=4:color=0x293943',
                        '-frames:v', '1', '-update', '1', staged / 'contact-sheet.png'],
                       input=b''.join(frames), check=True, timeout=60)
        copytree(staged, output)
    return output / 'contact-sheet.png'


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0],
                                     epilog='Contact sheet, left to right: Pip, Vela, Oro.')
    parser.add_argument('output', type=Path, help='new directory for three graph projects and contact-sheet.png')
    parser.add_argument('--validator', type=Path, default=os.environ.get('TRAZEMPO_GRAPH'),
                        help='prebuilt validate_graph executable (default: TRAZEMPO_GRAPH)')
    parser.add_argument('--renderer', type=Path, default=os.environ.get('TRAZEMPO_GRAPH_FRAMES'),
                        help='prebuilt graph-frames executable (default: TRAZEMPO_GRAPH_FRAMES)')
    args = parser.parse_args()
    if args.validator is None or args.renderer is None:
        parser.error('provide --validator and --renderer, or source target/v08/env.sh')
    try:
        sheet = write_reference(args.output, validator=args.validator, renderer=args.renderer)
    except (GraphError, OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f'error: {error}\n')
    print(f'Saved {len(CAST)} neutral 1080p24 portraits and {sheet}')


if __name__ == '__main__':
    main()
