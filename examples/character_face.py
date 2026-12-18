"""Animate a courier's face over the unedited T6 motion score."""

import argparse
from dataclasses import replace
from hashlib import sha256
from pathlib import Path
import re
from shutil import copytree
import subprocess
from tempfile import TemporaryDirectory

from trazempo.face import FaceStyle, apply_face, paint_profile_features
from trazempo.graph import GraphError, rect
from trazempo.rig import profile_character

if __package__:
    from .anatomy_contacts import _boot_art
    from .cartoon import contour, oval, rgba
    from .character_retarget import BODIES, FLOOR, FPS, HEIGHT, WIDTH, build as build_t6
    from .character_rigs import CAST, EDGE, _coat, _glove, _limb
else:
    from anatomy_contacts import _boot_art
    from cartoon import contour, oval, rgba
    from character_retarget import BODIES, FLOOR, FPS, HEIGHT, WIDTH, build as build_t6
    from character_rigs import CAST, EDGE, _coat, _glove, _limb

PANEL = 320
CANVAS = WIDTH + PANEL
TILE = 128
EVIDENCE = Path(__file__).resolve().parents[1] / 'target/v07/face'


def paint_courier(art, roles, proportions, *, style=None):
    """Keep the T3 outfit cut; draw a portrait with just one set of features."""
    for side in ('far', 'near'):
        for kind in ('arm', 'leg'):
            _limb(art, roles[f'{kind}.{side}.target'], proportions, kind, side == 'near')
        _glove(art, roles[f'arm.{side}.hand'], side == 'near')
        _boot_art(art, side, roles[f'leg.{side}.boot'])
    _coat(art, roles, proportions)

    def head(name, color, start, *segments, order=0, edge=None):
        return contour(art, name, color, start, *segments, parent=roles['head'], order=order, edge=edge)

    head('neck', 'ae7457', (-17, -36), (20, -33), (13, -22, 13, -11, 23, -4),
         (5, 10, -16, 7, -24, -2), (-16, -12, -16, -25, -17, -36), edge=EDGE)
    head('scarf', 'c18842', (-25, -7), (-10, -3, 5, 1, 20, -8), (25, 0),
         (15, 11, -12, 16, -28, 2), edge=EDGE, order=1)
    head('profile', 'dba07b', (-23, -39), (-34, -53, -35, -74, -13, -83),
         (6, -94, 33, -78, 33, -59), (33, -52, 40, -47, 43, -42),
         (47, -38, 41, -35, 36, -36), (39, -26, 34, -20, 28, -18),
         (20, -13, 6, -18, -1, -24), (-12, -25, -20, -32, -23, -39), edge=EDGE, order=2)
    head('cheek', 'c78668', (1, -47), (9, -36, 18, -35, 30, -36),
         (24, -24, 14, -22, 4, -27), (1, -34, -1, -39, 1, -47), order=3)
    head('hair', '44353d', (-24, -31), (-40, -45, -39, -74, -18, -77),
         (3, -80), (3, -64, -4, -61, -7, -51), (-13, -41, -6, -29, -24, -31), edge=EDGE, order=4)
    oval(art, 'ear', -5, -43, 7, 9, 'c48465', order=5, parent=roles['head'])
    head('ear-fold', None, (-7, -42), (-9, -50, 0, -50, -1, -42), edge=('895749', 1.5), order=6)
    oval(art, 'earring', -5, -36, 2.5, 3, 'e9c177', order=7, parent=roles['head'])
    head('cap', '86514d', (-34, -65), (-40, -83, -29, -94, -9, -94),
         (10, -95, 25, -89, 31, -83), (38, -83, 47, -83, 48, -78),
         (43, -74, 24, -75, 14, -75), (-3, -73, -17, -70, -34, -65), edge=EDGE, order=7)
    head('cap-light', None, (-31, -79), (-20, -90, 4, -90, 18, -85), edge=('ba7770', 2.5), order=8)
    return paint_profile_features(art, roles['face'], style=style)


def _panels(score):
    return {'blink': 18, 'gaze': 45,
            'effort': round(FPS * score.span('run')[0]) + 20,
            'surprise': round(FPS * score.span('brake')[0]) + 5}


def _perform(actor, score):
    blink, glance, effort, surprise = _panels(score).values()
    pull = round(FPS * score.span('punch')[0]) + 6

    def keys(*pairs):
        return [(frame/FPS, value) for frame, value in pairs]

    apply_face(actor,
               eye=keys((0, 1), (blink-3, 1), (blink-1, 0), (blink+1, 0), (blink+4, 1)),
               gaze=keys((0, (0, 0)), (glance-6, (0, 0)), (glance, (1, -1)), (glance+9, (0, 0)),
                         (effort, (.75, 0)), (surprise, (1, -1)), (surprise+12, (0, 0))),
               brow=keys((0, 0), (effort-12, 0), (effort, -1), (effort+10, -.75),
                         (surprise, 1), (surprise+10, 0), (pull-5, -.45), (pull, -1), (pull+12, 0)),
               mouth=keys((0, 0), (effort-12, 0), (effort, .62), (effort+10, .48),
                          (surprise, 1), (surprise+10, 0), (pull-5, 0), (pull, .7), (pull+12, 0)))


def build(body='short', *, animated=True):
    """Return the paired scene, T6 retarget result, lead and witness."""
    scene, result, actor = build_t6(body, painter=paint_courier)
    scene.width = CANVAS
    scene.shape('witness-paper', rect((WIDTH, 0), (PANEL, HEIGHT), fill=rgba('e5decf')), order=-4)
    scene.shape('witness-floor', rect((WIDTH, FLOOR), (PANEL, HEIGHT-FLOOR), fill=rgba('d6c9b8')), order=-3)
    scene.shape('witness-divider', rect((WIDTH, 0), (2, HEIGHT), fill=rgba('baa98c')), order=-1)
    proportions = next(p for name, _, p in CAST if name == body)
    witness_style = replace(FaceStyle(), iris=rgba('526446'), brow=rgba('593b41'))

    def paint_witness(art, roles, p):
        return paint_courier(art, roles, p, style=witness_style)

    neighbor = profile_character(proportions, paint=paint_witness).instantiate(scene, 'witness')
    scene.set_keyframes(neighbor.root_id, 'x', [(0, WIDTH+PANEL//2, 'hold')])
    scene.set_keyframes(neighbor.root_id, 'y', [(0, FLOOR-proportions.neutral_floor_y, 'hold')])
    if animated:
        _perform(actor, result.motion.score)
    return scene, result, actor, neighbor


def _run(command, **kwargs):
    result = subprocess.run(command, stderr=subprocess.PIPE, timeout=120, **kwargs)
    if result.returncode or result.stderr:
        raise RuntimeError(f'{command[0]}: exit {result.returncode}\n{result.stderr.decode(errors="replace")}')
    return result


def _node_index(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


def _check_graphs(base, active, actor, body, retarget):
    a, b = map(_node_index, (base, active))
    face_roles = ('eye', 'lid', 'brow', 'mouth', 'gaze')
    if a.keys() != b.keys() or {key for key in a if a[key] != b[key]} != {
            actor.node_id(f'face.{role}') for role in face_roles}:
        raise RuntimeError('expected only five lead feature nodes to change')
    if any({k: v for k, v in a[key].items() if k != 'motion'} !=
           {k: v for k, v in b[key].items() if k != 'motion'} for key in a):
        raise RuntimeError('changed geometry or paint between takes')
    old_scene, old_result, old_actor = build_t6(body, retarget.motion.score)
    if old_result != retarget:
        raise RuntimeError('changed T6 motion, timing or contacts')
    old = _node_index(old_scene)
    head = old_actor.node_id('head')
    body_nodes = {head}
    for key, node in old.items():
        parent = node['parent']
        while parent is not None and parent != head:
            parent = old[parent]['parent']
        if parent != head:
            body_nodes.add(key)
    if any(old[key] != b[key] for key in body_nodes):
        raise RuntimeError('changed a T6 body or staging node')
    return len(a), len(body_nodes)


def _color_pixels(image, rgba, width):
    return [((i//4) % width, (i//4) // width)
            for hit in re.finditer(re.escape(bytes(rgba)), image) if (i := hit.start()) % 4 == 0]


def _check_frame(before, after, frame, style):
    eye = _color_pixels(before, style.iris, CANVAS)
    if not eye:
        raise RuntimeError(f'frame {frame}: cannot locate the neutral iris')
    x = sum(px for px, _ in eye)//len(eye)
    y = sum(py for _, py in eye)//len(eye)
    # The search window is anchored in the reference image, not fitted to the diff.
    left, right, top, bottom = x-32, x+32, y-28, y+36
    stride = CANVAS*4
    if (not (0 <= left < right < WIDTH and 0 <= top < bottom < HEIGHT) or
            before[:top*stride] != after[:top*stride] or before[bottom*stride:] != after[bottom*stride:]):
        raise RuntimeError(f'frame {frame}: pixels changed outside the lead face window')
    changed = 0
    for row in range(top*stride, bottom*stride, stride):
        start, end = row+left*4, row+right*4
        if before[row:start] != after[row:start] or before[end:row+stride] != after[end:row+stride]:
            raise RuntimeError(f'frame {frame}: pixels changed outside the lead face window')
        changed += sum(before[i:i+4] != after[i:i+4] for i in range(start, end, 4))
    return x, y, changed


def _tile(image, x, y):
    left, top = x-78, y-53
    if not (0 <= left <= WIDTH-TILE and 0 <= top <= HEIGHT-TILE):
        raise RuntimeError('face close-up would clip the camera')
    return b''.join(image[i:i+TILE*4] for i in (((top+row)*CANVAS+left)*4 for row in range(TILE)))


def _panel_metrics(panels, style):
    details, mouth_area = [], {}
    for label, (frame, before, after, changes) in panels.items():
        colors = ('sclera', 'iris', 'lid', 'brow', 'mouth', 'tongue')
        a, b = ({name: set(_color_pixels(tile, getattr(style, name), TILE)) for name in colors}
                for tile in (before, after))
        new_brow = len(b['brow'] - a['brow'])
        mouth_area[label] = len(b['mouth'])
        if changes < 20 or not a['sclera'] or not a['iris'] or not a['brow']:
            raise RuntimeError(f'{label}: missing measurable face change or reference art')
        if label == 'blink' and (b['sclera'] or b['iris'] or len(b['lid'] - a['lid']) < 3):
            raise RuntimeError('blink: visible lid did not replace the open eye')
        if label == 'gaze':
            a_x = sum(x for x, _ in a['iris']) / len(a['iris'])
            if not b['iris'] or sum(x for x, _ in b['iris']) / len(b['iris']) - a_x < 2:
                raise RuntimeError('gaze: iris did not visibly move forward')
        if label in ('effort', 'surprise') and (new_brow < 5 or mouth_area[label] < len(a['mouth']) + 16 or
                                               not b['tongue']):
            raise RuntimeError(f'{label}: brow and mouth did not both visibly articulate')
        details.append(f'{label}, frame {frame}: {changes} changed pixels; '
                       + ', '.join(f'{name} {len(a[name])}->{len(b[name])}' for name in colors)
                       + f'; newly placed brow {new_brow}')
    if mouth_area['surprise'] <= mouth_area['effort'] + 24:
        raise RuntimeError('surprise: mouth did not open wider than effort')
    return details


def prove(output, body, validator, renderer):
    """Validate both graphs and compare native RGBA frames before publishing evidence."""
    if not output.resolve().is_relative_to(EVIDENCE):
        raise ValueError('proof output must be under target/v07/face')
    if output.exists():
        raise FileExistsError(output)
    neutral, result, actor, _ = build(body, animated=False)
    active, _, _, _ = build(body)
    graph_nodes, t6_nodes = _check_graphs(neutral, active, actor, body, result)
    indices = {frame: label for label, frame in _panels(result.motion.score).items()}
    frames = round(FPS*active.duration)
    frame_bytes = CANVAS*HEIGHT*4
    style = FaceStyle()
    with TemporaryDirectory(prefix='profile-face-') as scratch:
        work = Path(scratch)
        staged = work/'evidence'
        staged.mkdir()
        metrics = [f'{body}: {CANVAS}x{HEIGHT}, {frames} frames at {FPS} fps',
                   f'{graph_nodes} graph nodes; 5 changed lead feature nodes (tracks only).',
                   f'{t6_nodes} body/staging nodes identical to T6; retarget tracks and contacts identical.']
        for name, scene in (('neutral', neutral), ('moving', active)):
            project = scene.save(staged/name, validator=validator)
            _run((Path(validator).resolve(), project), stdout=subprocess.PIPE)
            with (work/f'{name}.rgba').open('xb') as rgba_file:
                _run((Path(renderer).resolve(), project), stdout=rgba_file)
                if rgba_file.tell() != frames*frame_bytes:
                    raise RuntimeError(f'{name}: renderer emitted {rgba_file.tell()} bytes, expected {frames*frame_bytes}')
            graph = (project/'graph.json').read_bytes()
            metrics.append(f'{name}: validator and graph-frames exit 0; {frames*frame_bytes:,} RGBA bytes; '
                           f'graph SHA-256 {sha256(graph).hexdigest()}')

        panels, changed_frames, body_poses = {}, 0, set()
        with (work/'neutral.rgba').open('rb') as reference, (work/'moving.rgba').open('rb') as expressive:
            for frame in range(frames):
                a, b = reference.read(frame_bytes), expressive.read(frame_bytes)
                if a == b:
                    continue
                x, y, changed = _check_frame(a, b, frame, style)
                changed_frames += 1
                if frame in indices:
                    panels[indices[frame]] = frame, _tile(a, x, y), _tile(b, x, y), changed
                    body_poses.add(sha256(a[(FLOOR-115)*CANVAS*4:]).digest())
        if panels.keys() != set(indices.values()) or len(body_poses) != len(indices):
            raise RuntimeError('expected distinct moving body poses and face changes in all selected panels')
        metrics.append(f'{changed_frames}/{frames} frames changed; 0 changed RGBA pixels outside the lead '
                       'face window in any frame (including witness panel and body).')
        metrics.extend(_panel_metrics(panels, style))
        tiles = b''.join(panel[take] for take in (1, 2) for panel in panels.values())
        sheet = staged/'closeups.png'
        _run(('ffmpeg', '-nostdin', '-v', 'error', '-n', '-f', 'rawvideo', '-pixel_format', 'rgba',
              '-video_size', f'{TILE}x{TILE}', '-framerate', str(FPS), '-i', 'pipe:0', '-vf',
              f'scale={2*TILE}:{2*TILE}:flags=neighbor,tile={len(panels)}x2:padding=3:margin=3:color=0x293943',
              '-frames:v', '1', '-update', '1', sheet), input=tiles, stdout=subprocess.PIPE)
        metrics.append('FFmpeg exit 0; closeups.png rows: neutral, moving; columns: ' + ', '.join(panels))
        (staged/'metrics.txt').write_text('\n'.join(metrics) + '\n', encoding='utf-8')
        copytree(staged, output)
    print('\n'.join(metrics))
    print(f'Evidence: {output}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, help='new graph directory, or proof directory under target/v07/face')
    parser.add_argument('--body', choices=BODIES, default='short', help='T3 profile to paint (default: short)')
    parser.add_argument('--validator', required=True, help='prebuilt validate_graph executable')
    parser.add_argument('--proof', action='store_true', help='compare neutral and moving takes and render a close-up sheet')
    parser.add_argument('--renderer', help='prebuilt graph-frames executable, required for --proof')
    args = parser.parse_args()
    if args.proof != bool(args.renderer):
        parser.error('--proof and --renderer must be used together')
    try:
        if args.proof:
            prove(args.output, args.body, args.validator, args.renderer)
        else:
            scene, _, _, _ = build(args.body)
            scene.save(args.output, validator=args.validator)
            print('Saved graph.json.')
    except (GraphError, OSError, RuntimeError, ValueError, subprocess.TimeoutExpired) as error:
        parser.exit(1, f'error: {error}\n')


if __name__ == '__main__':
    main()
