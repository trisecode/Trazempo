"""Author one editable 1080p24 Pip/Vela take from local narration excerpts."""

import argparse
from dataclasses import dataclass
from functools import partial
import json
import os
from pathlib import Path
from shutil import copytree
from tempfile import TemporaryDirectory
import wave

from trazempo.alignment import align_spanish
from trazempo.articulation import apply_articulation
from trazempo.audio import AudioTimeline, PreparedAudio, write_audio_project
from trazempo.audio_assets import prepare_audio_asset
from trazempo.dialogue import Dialogue, DialogueBinding
from trazempo.expressions import expression_edits
from trazempo.face import apply_face
from trazempo.graph import GraphError, SceneGraph, rect
from trazempo.rig import profile_character
from trazempo.visemes import apply_visemes

from .cartoon import contour, oval, rgba
from .cast_v07_art import paint
from .dialogue_reference import FPS, HEIGHT, T6_PROFILES, WIDTH
from .dialogue_voices import VOICE_FIXTURES, VoiceFixture

ROOT = Path(__file__).resolve().parents[1]
FRAMES = 132
PIP, VELA, _ = VOICE_FIXTURES


@dataclass(frozen=True)
class Line:
    actor: str
    id: str
    voice: VoiceFixture
    frame: int
    text: str
    source: tuple[int, int]
    pauses: tuple[tuple[int, int], ...]


LINES = (
    Line('pip', 'pip-start', PIP, 8, 'La carrera empieza.', (0, 60480), ((57120, 60480),)),
    Line('vela', 'vela-rhythm', VELA, 51, 'Cada pisada marca el ritmo.', (72000, 152640),
         ((72000, 73920), (148320, 152640))),
    Line('pip', 'pip-shoes', PIP, 81, 'Zapatillas ligeras.', (162240, 230400),
         ((162240, 164160), (229440, 230400))),
)


def _station(scene):
    """Twilight at the track pavilion; subdued values keep the faces in front."""
    stage = scene.group('twilight-pavilion', order=-1)

    def block(id_, origin, size, color, order):
        scene.shape(id_, rect(origin, size, fill=rgba(color)), parent=stage, order=order)

    def draw(id_, color, start, *segments, order, edge=None):
        contour(scene, id_, color, start, *segments, edge=edge, parent=stage, order=order)

    block('indigo-plaster', (0, 0), (WIDTH, HEIGHT), '26343f', 0)
    arch = ((190, 310), (184, -44, 1736, -44, 1730, 310), (1730, 817), (190, 817))
    draw('outer-window', '344d56', *arch, edge=('547176', 5), order=1)
    sky = scene.group('glass', parent=stage, order=2)
    for i, (w, h, color) in enumerate(((630, 646, '3b5960'), (456, 510, '466769'),
                                       (302, 375, '527674'), (170, 259, '628480'))):
        oval(scene, f'atmosphere-{i}', 966, 453, w, h / 2, color, parent=sky, order=i)
    oval(scene, 'amber-sun', 966, 365, 52, 52, 'd6a776', parent=sky, order=6)
    draw('distant-slope', '415b63', (190, 625), (482, 553, 570, 630, 751, 594),
         (1101, 523, 1228, 692, 1730, 569), (1730, 817), (190, 817), order=3)
    draw('further-track', '596f71', (190, 748), (569, 707, 899, 737, 1122, 672),
         (1319, 648, 1598, 710, 1730, 663), (1730, 820), (190, 820), order=4)
    for i, x in enumerate((274, 520, 1400, 1646)):
        block(f'mullion-{i}', (x, 208 if i in (0, 3) else 116), (8, 625), '354d56', 5)
    for i, (x, y) in enumerate(((390, 570), (474, 584), (817, 622), (1120, 606), (1470, 585), (1545, 607))):
        oval(scene, f'far-lamp-{i}', x, y, 5, 3, 'd6a776', parent=stage, order=5)
    block('window-sill', (169, 803), (1582, 18), '82908a', 6)
    block('deep-rail', (0, 840), (WIDTH, 240), '2d404b', 7)
    for side, x in enumerate((91, 1829)):
        block(f'copper-line-{side}', (x, 66), (3, 753), '876d61', 8)
        oval(scene, f'rail-light-{side}', x + 1, 782, 12, 12, 'be926f', parent=stage, order=9)


def _flip_commands(commands, axis):
    for command in commands:
        for key in command.keys() & {'to', 'control', 'control1', 'control2'}:
            point = list(command[key])
            point[axis] *= -1
            command[key] = point


def _face_left(scene, actor, edits):
    """Reflect the owned v3 subtree in place; v3 has no negative X scale."""
    # Do this after the SDK installs face art. Socket-local +X still points
    # along the reflected bone, so attached art and deform points reflect Y.
    prefix = actor.root_id
    nodes = {id_: node for id_, node in scene._nodes.items() if id_.startswith((prefix + '--', prefix + '_'))}

    def axis(id_):
        if id_ not in nodes:
            return 0
        node = nodes[id_]
        source = nodes.get(node.get('visual_link'), node)
        return 1 if 'socket' in source else axis(node['parent'])

    def flip(point, coord):
        point = list(point)
        point[coord] *= -1
        return point

    def tracks(motion, coord):
        for channel in (('x', 'y')[coord], 'rotation'):
            if channel in motion:
                motion[channel] = [(t, -v, curve) for t, v, curve in motion[channel]]

    for id_, node in nodes.items():
        coord = axis(id_)
        tracks(node.get('motion', {}), coord)
        if 'pivot' in node:
            node['pivot'] = flip(node['pivot'], coord)
        if arm := node.get('arm'):
            arm['shoulder'] = flip(arm['shoulder'], coord)
            arm['bend'] = 'counterclockwise' if arm['bend'] == 'clockwise' else 'clockwise'
        if 'shape' not in node:
            continue
        geo = node['shape']['geometry']
        if geo['kind'] == 'path':
            _flip_commands(geo['commands'], 1 if 'deform' in node else coord)
            if bend := node.get('deform', {}).get('bend'):
                _flip_commands(bend['commands'], 1)
        elif geo['kind'] == 'line':
            for key in ('from', 'to'):
                geo[key] = flip(geo[key], coord)
        else:  # V3 rectangles and ellipses use top-left bounds, not a center.
            geo['origin'] = flip(geo['origin'], coord)
            geo['origin'][coord] -= geo['size'][coord]
    for edit in edits:
        tracks(edit['deltas'], axis(edit['id']))


def _seconds(keys):
    return [(frame / FPS, value) for frame, value in keys]


def _actor(scene, body, name, x, anchor, scale, acting, score, audio, without):
    p = next(p for body_id, _, p in T6_PROFILES if body_id == body)
    actor = profile_character(p, paint=partial(paint, who=name, rear_arm=True)).instantiate(scene, name)
    turns, gaze, blinks, expressions = acting
    eye = [(0, 1)] + [(frame + dt, value) for frame in blinks for dt, value in ((0, 1), (2, 0), (4, 1))]
    apply_face(actor, gaze=_seconds(gaze), eye=_seconds(eye))
    scene.set_keyframes(actor.node_id('head'), 'rotation', [(t, v, 'ease_in_out') for t, v in _seconds(turns)])
    edits = expression_edits(actor, _seconds(expressions))
    apply_articulation(actor, score, audio, profile=name)
    if without == name:
        apply_visemes(actor, [(0, 'rest')], profile=name)
    if name == 'vela':
        _face_left(scene, actor, edits)
    for channel, value in (('x', x), ('y', anchor + scale * p.torso_length), ('scale', scale)):
        scene.set_keyframes(name, channel, [(0, value, 'hold')])
    return edits


_PIP_ACTING = (
    [(0, -1), (11, -3.5), (23, 1.5), (37, -1), (53, 1.5), (69, -1),
     (81, -4), (97, 2), (115, -1.5), (131, -.5)],
    [(0, (.76, -.36)), (40, (.72, -.32)), (58, (.15, .55)), (70, (.93, -.24)), (131, (.76, -.36))],
    [13, 44, 99],
    [(0, 'neutral'), (9, 'joy'), (34, 'joy'), (53, 'neutral'), (75, 'neutral'),
     (88, 'joy'), (131, 'joy')],
)
_VELA_ACTING = (
    [(0, -.5), (20, -1.75), (31, -4), (40, 2.6), (49, -1.6), (70, .5),
     (84, -2), (95, -5), (108, 1.8), (131, -.5)],
    [(0, (.78, .36)), (29, (.84, .46)), (47, (.93, .29)), (80, (.72, .25)),
     (88, (.32, .60)), (101, (.94, .32)), (131, (.76, .36))],
    [22, 42, 72, 112],
    [(0, 'neutral'), (25, 'neutral'), (36, 'joy'), (78, 'joy'), (89, 'effort'),
     (97, 'effort'), (110, 'joy'), (131, 'joy')],
)


def build_exchange(assets, *, root=ROOT, without=None):
    """Return (scene, graph edits, audio timeline, dialogue) for the montage."""
    audio = AudioTimeline()
    for asset in assets:
        audio.add_asset(asset)
    for actor, gain in (('pip', 1.25), ('vela', .78)):
        track = f'voice-{actor}'
        audio.add_track(track, 'voice')
        audio.set_track_mix(track, gain=gain, **({'mute': True} if actor == without else {}))
    bindings = []
    for line in LINES:
        left, right = line.source
        with wave.open(str(root / line.voice.source_wav), 'rb') as source:
            if (source.getframerate(), source.getnchannels(), source.getsampwidth()) != (48000, 2, 2):
                raise ValueError(f'{line.id}: expected 48 kHz stereo PCM16')
            source.setpos(left)
            pcm = source.readframes(right - left)
        audio.add_clip(line.id, f'voice-{line.actor}', line.voice.asset_id, frame=line.frame, fps=FPS,
                       source_start=left, source_end=right)
        audio.set_clip_fades(line.id, fade_in=240, fade_out=240)
        marks = align_spanish(line.text, pcm, source_start=left, pauses=line.pauses).marks
        bindings.append(DialogueBinding(line.actor, line.id, line.text, marks))
    score = Dialogue(bindings)
    scene = SceneGraph(WIDTH, HEIGHT, duration=FRAMES / FPS, fps=FPS)
    _station(scene)
    edits = _actor(scene, PIP.character_id, 'pip', 578, 808, 5.4, _PIP_ACTING, score, audio, without)
    edits += _actor(scene, VELA.character_id, 'vela', 1358, 791, 5.25, _VELA_ACTING, score, audio, without)
    return scene, edits, audio, Dialogue([b for b in score.bindings if b.character_id != without])


def write_exchange(output, *, validator, without=None):
    """Write a new editable project; never change the original WAVs."""
    if output.exists() or output.is_symlink():
        raise FileExistsError(f'output already exists: {output.resolve()}')
    with TemporaryDirectory(prefix='trazempo-exchange-') as directory:
        scratch = Path(directory)
        assets, bundles = [], {}
        for voice in (PIP, VELA):
            bundle = scratch / voice.asset_id
            record = prepare_audio_asset(ROOT / voice.source_wav, bundle, asset_id=voice.asset_id)
            assets.append(PreparedAudio(record.id, record.prepared_sha256, record.sample_frames))
            bundles[record.id] = bundle
        scene, edits, audio, dialogue = build_exchange(assets, without=without)
        graph = scene.save(scratch / 'graph', validator=validator, edits=edits)
        project = write_audio_project(graph, scratch / 'exchange', timeline=audio, prepared_from=bundles)
        (project / 'dialogue.json').write_text(json.dumps(dialogue.snapshot(), indent=2) + '\n', encoding='utf-8')
        copytree(project, output)
    return output.resolve()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, help='fresh directory for graph, dialogue and voice assets')
    parser.add_argument('--without', choices=('pip', 'vela'), help='make a control with this actor’s speech disabled')
    args = parser.parse_args()
    validator = os.environ.get('TRAZEMPO_GRAPH')
    if not validator:
        parser.error('source target/v08/env.sh to select validate_graph')
    try:
        output = write_exchange(args.output, validator=validator, without=args.without)
    except (GraphError, OSError, ValueError) as error:
        parser.exit(1, f'error: {error}\n')
    print(f'Saved {output}')


if __name__ == '__main__':
    main()
