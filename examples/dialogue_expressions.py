"""Build and prove six profile expressions on Pip, Vela and Oro (offline)."""

import argparse
from contextlib import contextmanager
from pathlib import Path
import os
import re
from shutil import copytree
import subprocess
from tempfile import TemporaryDirectory, TemporaryFile

from trazempo.expressions import EXPRESSIONS, expression_edits
from trazempo.face import apply_face
from trazempo.graph import GraphError

if __package__:
    from .dialogue_reference import CAST, FPS, HEIGHT, WIDTH, build as portrait
else:
    from dialogue_reference import CAST, FPS, HEIGHT, WIDTH, build as portrait

POSE_FRAMES = (0, 12, 22, 32, 42, 52)
_FRAME_COUNT = POSE_FRAMES[-1] + 1
_FRAME_BYTES = WIDTH * HEIGHT * 4
# Frame-aligned upper/lower split between the lid and the fully open
# aperture in all three reference close-ups. Compare the whole lower image.
_LOWER_FACE = 630 * WIDTH * 4
_CROP = (380, 40, 1040, 860)


def _seconds(pairs):
    return [(frame / FPS, value) for frame, value in pairs]


def build(body, *, blink=True):
    """Return (scene, actor, expression edits) for an editable 1080p24 take."""
    scene, actor = portrait(body, _FRAME_COUNT / FPS)
    apply_face(actor, mouth=_seconds([(0, 0), (4, .30), (7, .90), (9, .56), (12, 0)]),
               gaze=_seconds([(0, (0, 0)), (14, (0, 0)), (17, (-.8, .65)), (22, (0, 0))]),
               eye=_seconds([(0, 1), (5, 1), (7, 0), (9, 0), (11, 1)]) if blink else None)
    # Flat beats have repeated pose keys; the gaps are eased transitions.
    score = [(0, 'neutral'), (2, 'neutral')]
    for sample, name in zip(POSE_FRAMES[1:], EXPRESSIONS[1:]):
        score.extend(((sample - 1, name), (sample + 1, name)))
    return scene, actor, expression_edits(actor, _seconds(score))


@contextmanager
def _render(project, renderer, count):
    with TemporaryFile() as raw:
        subprocess.run([renderer, project], stdout=raw, check=True, timeout=120)
        if raw.tell() != count * _FRAME_BYTES:
            raise RuntimeError(f'{project}: expected {count} native RGBA frames')
        yield raw


def _frame(raw, index):
    raw.seek(index * _FRAME_BYTES)
    return raw.read(_FRAME_BYTES)


def _crop(frame):
    x, y, width, height = _CROP
    starts = ((row * WIDTH + x) * 4 for row in range(y, y + height))
    return b''.join(frame[start:start + width * 4] for start in starts)


def _blink_proof(active, witness, tongue):
    tongue_areas = []
    for index in range(_FRAME_COUNT):
        blink, steady = _frame(active, index), _frame(witness, index)
        if (blink != steady) != (6 <= index <= 10) or blink[_LOWER_FACE:] != steady[_LOWER_FACE:]:
            raise RuntimeError(f'frame {index}: blink must change only the upper face on frames 6–10')
        if 7 <= index <= 9:
            tongue_areas.append(blink[_LOWER_FACE:].count(tongue))
    if min(tongue_areas) <= 0 or len(set(tongue_areas)) != 3:
        raise RuntimeError('visible tongue area must change on every fully closed-eye frame')
    return tongue_areas


def _readability(anchors, lip, sclera):
    neutral, _, sadness, anger, surprise, effort = anchors
    # Exact stroke pixels in the mouth-only rectangle shared by the three
    # reference crops; tongue and aperture are closed at the selected poses.
    pattern = re.compile(re.escape(lip))
    stride = _CROP[2] * 4

    def ink(frame):
        points = [(hit.start() // 4, row) for row in range(615, 735)
                  for hit in pattern.finditer(frame, row * stride + 620 * 4, row * stride + 830 * 4)
                  if hit.start() % 4 == 0]
        if not points:
            raise RuntimeError('no lip ink in the native mouth crop')
        return [(x % _CROP[2], y) for x, y in points]

    def extent(values):
        values = list(values)
        return max(values) - min(values) + 1

    frown = ink(sadness)
    left, width = min(x for x, _ in frown), extent(x for x, _ in frown)
    back = [y for x, y in frown if x < left + width / 4]
    front = [y for x, y in frown if x >= left + 3 * width / 4]
    drop = sum(back) / len(back) - sum(front) / len(front)
    flat_height = extent(y for _, y in ink(anger))
    rest_height = extent(y for _, y in ink(neutral))
    ring = ink(surprise)
    oval = extent(x for x, _ in ring), extent(y for _, y in ring)
    eye_ratio = effort.count(sclera) / neutral.count(sclera)
    result = (f'sad back/front drop {drop:.1f}px; anger/rest lip height {flat_height}/{rest_height}px; '
              f'surprise lip {oval[0]}×{oval[1]}px; effort/neutral sclera {eye_ratio:.0%}')
    if drop < 6 or flat_height > .85 * rest_height or min(oval) < 30 or eye_ratio < .8:
        raise RuntimeError(f'pose readability threshold missed: {result}')
    return result


def _cast_row(body, staged, scratch, validator, renderer):
    scene, actor, edits = build(body)
    witness, _, witness_edits = build(body, blink=False)
    take = staged / actor.root_id
    take.mkdir()
    active = scene.save(take / 'blink', validator=validator, edits=edits)
    steady = witness.save(take / 'no-blink', validator=validator, edits=witness_edits)
    reference, _ = portrait(body, 1 / FPS)
    neutral = reference.save(scratch / actor.root_id, validator=validator)
    features = {node['id']: node['shape'] for node in scene.snapshot()['nodes'] if 'shape' in node}
    tongue = bytes(features[f'{actor.root_id}--face-tongue']['fill'])
    lip = bytes(features[f'{actor.root_id}--face-lip']['stroke']['color'])
    sclera = bytes(features[f'{actor.root_id}--face-sclera']['fill'])
    with (_render(active, renderer, _FRAME_COUNT) as raw,
          _render(steady, renderer, _FRAME_COUNT) as control,
          _render(neutral, renderer, 1) as baseline):
        if _frame(raw, 0) != _frame(baseline, 0):
            raise RuntimeError(f'{actor.root_id}: neutral exposure differs from the reference')
        anchors = [_crop(_frame(raw, frame)) for frame in POSE_FRAMES]
        if len(set(anchors)) != len(EXPRESSIONS):
            raise RuntimeError(f'{actor.root_id}: expected six distinct rendered expressions')
        for i, start in enumerate(POSE_FRAMES[:-1]):
            if _crop(_frame(raw, start + 6)) in anchors[i:i+2]:
                raise RuntimeError(f'{actor.root_id}: missing intermediate pose after frame {start}')
        counts = _blink_proof(raw, control, tongue)
        readability = _readability(anchors, lip, sclera)
    return anchors, (f'{actor.root_id}: neutral pixel-identical; lower face equal across {_FRAME_COUNT} frames; '
                     f'tongue pixels at closed-eye frames 7–9: {counts}\n  {readability}')


def write_proof(output, *, validator, renderer):
    """Write a new bundle containing paired editable projects and a 3×6 sheet."""
    output = Path(output)
    if output.exists() or output.is_symlink():
        raise FileExistsError(f'output already exists: {output}')
    with TemporaryDirectory(prefix='trazempo-dialogue-expressions-') as directory:
        scratch = Path(directory)
        staged = scratch / 'expressions'
        staged.mkdir()
        tiles, metrics = [], []
        for body in CAST:
            row, metric = _cast_row(body, staged, scratch, validator, renderer)
            tiles.extend(row)
            metrics.append(metric)
        subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-n', '-f', 'rawvideo',
                        '-pixel_format', 'rgba', '-video_size', f'{_CROP[2]}x{_CROP[3]}',
                        '-framerate', str(FPS), '-i', 'pipe:0', '-vf',
                        'scale=416:344:flags=area,tile=6x3:padding=4:margin=4:color=0x293943',
                        '-frames:v', '1', '-update', '1', staged / 'contact-sheet.png'],
                       input=b''.join(tiles), check=True, timeout=120)
        (staged / 'metrics.txt').write_text('\n'.join(metrics) + '\n', encoding='utf-8')
        copytree(staged, output)
    return output / 'contact-sheet.png'


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     epilog='Set TRAZEMPO_GRAPH and TRAZEMPO_GRAPH_FRAMES via target/v08/env.sh.')
    parser.add_argument('output', type=Path, help='fresh directory for graphs, metrics and contact-sheet.png')
    args = parser.parse_args()
    validator = os.environ.get('TRAZEMPO_GRAPH')
    renderer = os.environ.get('TRAZEMPO_GRAPH_FRAMES')
    if not validator or not renderer:
        parser.error('source target/v08/env.sh to select the offline validator and renderer')
    try:
        sheet = write_proof(args.output, validator=validator, renderer=renderer)
    except (GraphError, OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f'error: {error}\n')
    print(f'Saved {sheet} and paired blink evidence')


if __name__ == '__main__':
    main()
