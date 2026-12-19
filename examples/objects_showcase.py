"""Compose v0.11 T9: 'La última entrega' — one continuous 25 s 1080p24 shot.

    source target/v08/env.sh
    python3 -B examples/objects_showcase.py exports/trazempo-v011

Pip heaves a heavy box off the workbench, Vela opens the front door, Pip
hands the box to Oro through one shared grip, Oro squares it on the table
and Pip sinks onto the bench, spent. One editable project carries all three
cast members through the v0.11 prop, manipulation, weight, door, seat and
handoff helpers inside disjoint helper windows, a Camera2D follow shot with
a parallax wall and impact Cues, and two short Spanish lines voiced from
the prepared narration fragments with a corrected dialogue score.

Writes an exclusive export bundle: the editable project with generated grip
contacts, the full-fidelity take, a light/heavy weight comparison, a slow
detail cut, a poster frame, a metrics manifest and a README. Re-running
against a finished bundle verifies its digests instead of rewriting anything.
"""

import argparse
import hashlib
import json
import math
import os
import shutil
import struct
import subprocess
import sys
import threading
from array import array
from copy import deepcopy
from fractions import Fraction
from functools import partial
from pathlib import Path
from tempfile import TemporaryDirectory

from trazempo.alignment import align_spanish
from trazempo.articulation import apply_articulation, apply_visemes
from trazempo.audio import AudioTimeline, PreparedAudio, write_audio_project
from trazempo.audio_assets import prepare_audio_asset
from trazempo.camera_effects import Cue, apply_effects
from trazempo.camera_follow import follow_camera
from trazempo.camera_layers import ParallaxLayer, apply_parallax
from trazempo.dialogue import Dialogue, DialogueBinding, VisemeMark
from trazempo.doors import open_door
from trazempo.expressions import expression_edits
from trazempo.face import apply_face
from trazempo.graph import GraphError, SceneGraph, rect
from trazempo.handoff import hand_over
from trazempo.manipulation import pick_and_place, sample_keys
from trazempo.props import PropDefinition, PropInstance
from trazempo.rig import _radius as _elbow_radius, profile_character
from trazempo.seats import SOLE_DROP, sit_and_stand, stand_x_for
from trazempo.weight import apply_two_hand_carry

if __package__:
    from .cartoon import rgba
    from .cast_v07 import CAST, FPS, HEIGHT, T6_PROFILES, WIDTH
    from .cast_v07_art import paint
    from .dialogue_voices import VOICE_FIXTURES
    from .objects_feet import fit_feet
    from .objects_hands import fit_hands
else:
    from cartoon import rgba
    from cast_v07 import CAST, FPS, HEIGHT, T6_PROFILES, WIDTH
    from cast_v07_art import paint
    from dialogue_voices import VOICE_FIXTURES
    from objects_feet import fit_feet
    from objects_hands import fit_hands

RATE = 48_000
STEP = 2_000                       # audio samples per 24 fps frame
DURATION = 25.0
FRAMES = 600
TAKE_SAMPLES = 1_200_000
FLOOR = 980.0

# Stage layout in world pixels. The workbench seat is the surface Pip lifts
# from and later sits on; the table is Oro's destination; the door stands at
# the far left. The backdrop and floor bands extend past the stage so the
# travelling camera with its 1.5:1 parallax wall never reveals an edge.
BENCH_SEAT = (900.0, 720.0)        # seat surface point under the seated hips
TABLE_AT = (1250.0, FLOOR)
DOOR_AT = (300.0, FLOOR)
VELA_X = 530.0
ORO_X = 1440.0
BOX_REST = (950.0, 720.0)          # box root on the workbench seat
HANDOFF_RECEIVER = (1150.0, 600.0)
ORO_PLACE = (1250.0, 600.0)
LIFT = 120.0
DOOR_ANGLE = -12.0
BOX_WIDTH, BOX_HEIGHT = 100, 140

WEIGHT_T0 = 0.4
DOOR_T0 = 8.4
HANDOFF_T0 = 12.8
PLACE_T0 = 18.8
SIT_T0 = 21.8
BRIDGE_T0 = 20.8

WEIGHT_PHASES = {'reach': 0.5, 'grip': 1.0, 'lift': 3.4, 'place': 5.6,
                 'release': 6.9, 'end': 7.6}
DOOR_PHASES = {'reach': 0.4, 'contact': 0.8, 'open': 1.0, 'release': 2.2, 'end': 2.8}
HANDOFF_PHASES = {'reach': 0.4, 'grip': 0.8, 'share0': 1.4, 'transfer': 1.8,
                  'share1': 2.4, 'rest': 3.8, 'end': 5.6}
PLACE_PHASES = {'reach': 0.3, 'grip': 0.6, 'lift': 1.1, 'place': 1.8,
                'release': 2.2, 'end': 2.6}
SIT_PHASES = {'start': 0.5, 'seated': 1.3, 'rise': 2.4, 'end': 3.2}


def _shift(t0, phases):
    """Helper phase offsets in seconds become absolute scene times."""
    return {name: t0 + value for name, value in phases.items()}


# Absolute scene times. Every helper owns a disjoint window, so the merged
# score stays continuous by construction at each boundary.
_W_TIMES = _shift(WEIGHT_T0, WEIGHT_PHASES)
_D_TIMES = _shift(DOOR_T0, DOOR_PHASES)
_H_TIMES = _shift(HANDOFF_T0, HANDOFF_PHASES)
_P_TIMES = _shift(PLACE_T0, PLACE_PHASES)
_S_TIMES = _shift(SIT_T0, SIT_PHASES)

# Camera beats: (second, focus, zoom). Positions are sampled at two keys per
# second with one-second smoothstep transitions between beats.
_CAMERA_BEATS = (
    (0.0, (930.0, 500.0), 1.02),
    (4.0, (965.0, 500.0), 1.05),
    (9.0, (740.0, 500.0), 1.03),
    (11.0, (740.0, 500.0), 1.03),
    (14.0, (1050.0, 500.0), 1.04),
    (19.0, (1100.0, 500.0), 1.05),
    (22.0, (925.0, 500.0), 1.02),
    (DURATION, (925.0, 500.0), 1.02),
)
_CAMERA_BOUNDS = (-1000.0, -300.0, 2900.0, 1400.0)
_CAMERA_TRANSITION = 1.0
_CAMERA_REFERENCE = (WIDTH / 2, HEIGHT / 2)
_PARALLAX_RATIO = 1.5

DUST_CUE = dict(start=504, frames=15, intensity=0.9,
                origin=(ORO_PLACE[0], ORO_PLACE[1]))
SHAKE_CUE = dict(start=504, frames=12, intensity=0.8)

# Two lines, each one prepared narration fragment. Source samples are 48 kHz
# coordinates inside the fixture recording; the frame is the timeline start.
LINES = (
    dict(who='pip', clip_id='pip-line', text='La carrera empieza.', frame=10,
         asset='narracion_prueba_narrador', source=(0, 60_480),
         pauses=((57_120, 60_480),)),
    dict(who='oro', clip_id='oro-line', text='Cada pisada marca el ritmo.', frame=396,
         asset='narracion_prueba_varon_grave', source=(77_760, 187_200),
         pauses=((77_760, 85_200), (184_800, 187_200))),
)
_MBP_WINDOW = 12_000               # hand closure correction search radius

_AMBIENCE = 'ambiente_exterior_02'
_MUSIC = 'musica_cinematografica'
_SFX = (
    ('heave-1', 'esfuerzo_01', 84, None),
    ('heave-2', 'esfuerzo_02', 120, None),
    ('bench-set', 'impacto_01', 168, None),
    ('receive', 'impacto_02', 398, None),
    ('table-set', 'impacto_01', 504, None),
    ('sit-cloth', 'roce_ropa_01', 544, None),
    ('exhausted', 'respiracion_01', 556, (0, 88_000)),
)
_GAINS = {'ambience': 0.30, 'music': 0.13, 'effects': 0.48, 'voice': 0.67}

POSTER_FRAME = 350
DETAIL_WINDOWS = ((120, 150), (218, 247), (338, 380), (494, 556))
TAKE = 'take.mp4'
WEIGHT_TAKE = 'weight-compare.mp4'
SLOW_TAKE = 'slow-details.mp4'
POSTER = 'poster.jpg'
METRICS = 'metrics.json'
README = 'README.md'
PROJECT_DIR = 'project'
CONTACTS = f'{PROJECT_DIR}/contacts.json'
_LEGACY_OUTPUTS = (PROJECT_DIR, TAKE, WEIGHT_TAKE, SLOW_TAKE, POSTER, METRICS, README)
BUNDLE_OUTPUTS = (*_LEGACY_OUTPUTS, CONTACTS)

TAP_WIDTH, TAP_HEIGHT = 960, 540
TAP_SCALE = 2                      # native 1920x1080 downsampled 2x per axis
PSNR_TARGET_DB = 34.0
_RAW_IN = ['-f', 'rawvideo', '-pixel_format', 'rgba',
           '-video_size', f'{WIDTH}x{HEIGHT}', '-framerate', str(FPS)]
_TAP_IN = ['-f', 'rawvideo', '-pixel_format', 'rgba',
           '-video_size', f'{TAP_WIDTH}x{TAP_HEIGHT}', '-framerate', str(FPS)]
_COLOR = ['-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709',
          '-color_range', 'tv']
_VIDEO = ['-c:v', 'libx264', '-preset', 'fast', '-crf', '12', '-threads', '4',
          '-pix_fmt', 'yuv420p', *_COLOR, '-fps_mode', 'passthrough',
          '-video_track_timescale', str(RATE), '-movie_timescale', str(RATE)]
_AAC = ['-c:a', 'aac', '-b:a', '192k', '-ar', str(RATE), '-ac', '2', '-movflags', '+faststart']
_FF = ['-nostdin', '-v', 'error', '-xerror', '-n', '-threads', '4']
_PROFILES = {name: p for name, _, p in T6_PROFILES}
_WHO_BODY = {CAST[body].name.lower(): body for body, _, _ in T6_PROFILES}


# --------------------------------------------------------------------- time

def _camera_keys():
    """Sample the beat plan into follow_camera positions (2 keys per second)."""
    count = int(round(DURATION / 0.5))
    positions, zooms = [], []
    for index in range(count):
        t = index * 0.5
        anchor = _CAMERA_BEATS[-1]
        for beat, nxt in zip(_CAMERA_BEATS, _CAMERA_BEATS[1:]):
            if beat[0] <= t < nxt[0]:
                anchor = beat
                if t >= nxt[0] - _CAMERA_TRANSITION and nxt[0] > beat[0]:
                    u = (t - (nxt[0] - _CAMERA_TRANSITION)) / _CAMERA_TRANSITION
                    s = u * u * (3 - 2 * u)
                    anchor = (t, tuple(a + s * (b - a) for a, b in zip(beat[1], nxt[1])),
                              beat[2] + s * (nxt[2] - beat[2]))
                break
        positions.append((round(anchor[1][0], 3), round(anchor[1][1], 3)))
        zooms.append(round(anchor[2], 4))
    return positions, zooms


def _camera_state(t):
    """Linear-interpolated (focus, zoom) matching the authored camera keys."""
    positions, zooms = _camera_keys()
    index = min(int(t / 0.5), len(positions) - 2)
    u = t / 0.5 - index
    focus = tuple(a + u * (b - a) for a, b in zip(positions[index], positions[index + 1]))
    zoom = zooms[index] + u * (zooms[index + 1] - zooms[index])
    return focus, zoom


def _camera():
    positions, zooms = _camera_keys()
    camera = follow_camera(positions, fps=2, viewport=(WIDTH, HEIGHT),
                           bounds=_CAMERA_BOUNDS, smoothing=1.0, zoom=zooms)
    report = dict(keys=len(positions), bounds=list(_CAMERA_BOUNDS),
                  transition_s=_CAMERA_TRANSITION,
                  focus_x_range=[min(x for x, _ in positions), max(x for x, _ in positions)],
                  zoom_range=[min(zooms), max(zooms)])
    return camera, report


def compose(scene, camera):
    """Wrap the scene in the camera, the parallax wall and the impact cues."""
    wrapped = apply_parallax(scene, camera, reference_center=_CAMERA_REFERENCE,
                             layers=[ParallaxLayer('bg-wall', ('backdrop',), _PARALLAX_RATIO)])
    return apply_effects(wrapped, dust=Cue(**DUST_CUE), shake=Cue(**SHAKE_CUE))


# ------------------------------------------------------------------- splice

class _Splice:
    """Compose helper windows into one scene with continuous shared tracks.

    ``window(t0, run)`` snapshots the scene, runs the helper, then keeps every
    previously authored key before the window start, drops the helper's keys
    before the start, prepends a hold key at t=0 when a track would begin
    mid-scene, and asserts that the merged value at the boundary equals the
    pre-window value. Hand rotation tracks are exempt: the helpers' pose
    changes are instant by design. Snapshot keys are normalized (seconds /
    duration) and are converted back to seconds before any comparison.
    """

    def __init__(self, scene):
        self.scene = scene
        self.boundaries = []

    def _tracks(self):
        duration = self.scene.duration
        return {node['id']: {channel: [(key[0] * duration, key[1], key[2])
                                       for key in keys]
                             for channel, keys in node.get('motion', {}).items()
                             if isinstance(keys, list) and keys}
                for node in self.scene.snapshot()['nodes']}

    def window(self, t0, run):
        before = self._tracks()
        result = run()
        after = self._tracks()
        for node_id, motion in after.items():
            old = before.get(node_id, {})
            for channel, keys in motion.items():
                previous = old.get(channel)
                if previous == keys:
                    continue
                if node_id.endswith('_hand') and channel == 'rotation':
                    continue
                base = [(t, value, curve) for t, value, curve in previous or [] if t <= t0]
                incoming = [(t, value, curve) for t, value, curve in keys if t >= t0]
                if base and incoming and incoming[0][0] == t0:
                    # A helper keying exactly at the window start must start
                    # from the pose the scene is already in.
                    gap = abs(sample_keys(previous, t0) - incoming[0][1])
                    if gap > 1e-6:
                        raise ValueError(f'{node_id}.{channel}: boundary gap {gap} at {t0}s')
                merged = base + incoming
                if not any(t == 0 for t, _, _ in merged):
                    merged.insert(0, (0.0, sample_keys(merged, 0.0), 'hold'))
                deduped = []
                for key in merged:
                    if deduped and deduped[-1][0] == key[0]:
                        if deduped[-1][1:] != key[1:]:
                            raise ValueError(
                                f'{node_id}.{channel}: conflicting keys at {key[0]}s')
                        continue
                    deduped.append(tuple(key))
                self.scene.set_keyframes(node_id, channel, deduped)
                if base and previous is not None:
                    self.boundaries.append(dict(
                        t=t0, node=node_id, channel=channel,
                        gap=abs(sample_keys(previous, t0) - sample_keys(deduped, t0))))
        return result


# -------------------------------------------------------------------- stage

def _stage():
    scene = SceneGraph(WIDTH, HEIGHT, duration=DURATION, fps=FPS)
    scene.shape('backdrop', rect((-2000, -900), (5600, 2800), fill=rgba('cdd4d7')), order=-3)
    scene.shape('floor', rect((0, FLOOR), (WIDTH, HEIGHT - FLOOR), fill=rgba('8a949c')), order=-2)
    scene.shape('floor-left', rect((-2000, FLOOR), (2000, HEIGHT - FLOOR),
                                   fill=rgba('8a949c')), order=-2)
    scene.shape('floor-right', rect((WIDTH, FLOOR), (1400, HEIGHT - FLOOR),
                                    fill=rgba('8a949c')), order=-2)
    return scene


def _props(scene):
    table = PropDefinition('table', width=360, height=380, depth=20).instantiate(
        scene, 'work-table', at=TABLE_AT)
    door = PropDefinition('door', width=150, height=780, handle_radius=130,
                          handle_height=420).instantiate(scene, 'front-door', at=DOOR_AT)
    bench = PropDefinition('bench', width=280, height=260, depth=20).instantiate(
        scene, 'workbench', at=(900.0, FLOOR), order=-1)
    return table, door, bench


def _actor(scene, body, x, scale):
    who = CAST[body].name.lower()
    proportions = _PROFILES[body]
    actor = profile_character(proportions,
                              paint=partial(paint, who=who, rear_arm=True)).instantiate(scene, who)
    hip = FLOOR - scale * sum(proportions.leg_lengths)
    for channel, value in (('x', x), ('y', hip), ('scale', scale)):
        scene.set_keyframes(actor.root_id, channel, [(0, value, 'hold')])
    return actor


def _box_prop(scene):
    return PropDefinition('box', width=BOX_WIDTH, height=BOX_HEIGHT).instantiate(
        scene, 'parcel', at=BOX_REST, order=1)


def _box_prop_view(scene):
    """A PropInstance view onto the box already instantiated in ``scene``."""
    definition = PropDefinition('box', width=BOX_WIDTH, height=BOX_HEIGHT)
    return PropInstance(definition, 'parcel-box', tuple(BOX_REST))


def _door_prop_view(scene):
    """A PropInstance view onto the front door already instantiated."""
    definition = PropDefinition('door', width=150, height=780, handle_radius=130,
                                handle_height=420)
    return PropInstance(definition, 'front-door-door', tuple(DOOR_AT))


def _fit_cast(scene, actors):
    fit_feet(scene, actors)
    fit_hands(scene, actors)
    # The parcel is in front of the body but behind the two handling sleeves.
    # Link the original controls and move just the paint: one rig, one glove.
    for who in ('pip', 'oro'):
        if who not in actors:
            continue
        hand = actors[who].node_id('arm.near.hand')
        chain = []
        source = hand
        while source:
            chain.append(source)
            source = scene._nodes[source].get('parent')
        mount = None
        for source in reversed(chain):
            mount = scene.group(f'front-{source}', parent=mount, visual_link=source,
                                order=2 if mount is None else scene._nodes[source]['order'])
            if source in chain[:2]:
                for node in scene._nodes.values():
                    if node.get('parent') == source and 'shape' in node:
                        node['parent'] = mount


def build_weight_scene(weight):
    """One 8 s stage with just Pip and the box, for the weight comparison."""
    scene = SceneGraph(WIDTH, HEIGHT, duration=8.0, fps=FPS)
    scene.shape('backdrop', rect((-2000, -900), (5600, 2800), fill=rgba('cdd4d7')), order=-3)
    scene.shape('floor', rect((0, FLOOR), (WIDTH, HEIGHT - FLOOR), fill=rgba('8a949c')), order=-2)
    scene.shape('floor-left', rect((-2000, FLOOR), (2000, HEIGHT - FLOOR),
                                   fill=rgba('8a949c')), order=-2)
    scene.shape('floor-right', rect((WIDTH, FLOOR), (1400, HEIGHT - FLOOR),
                                    fill=rgba('8a949c')), order=-2)
    _props(scene)
    pip = _actor(scene, 'short', stand_x_for(BENCH_SEAT, _PROFILES['short'], 2.0), 2.0)
    box = _box_prop(scene)
    apply_two_hand_carry(scene, pip, box, _PROFILES['short'], times=WEIGHT_PHASES,
                         rest=BOX_REST, place=BOX_REST, lift=LIFT, weight=weight)
    _fit_cast(scene, {'pip': pip})
    return scene


def build_showcase(score, timeline, control=False):
    """Build the whole 25 s scene; return (scene, edits, report, actors)."""
    scene = _stage()
    _table, door, _bench = _props(scene)
    box = _box_prop(scene)
    pip_x = stand_x_for(BENCH_SEAT, _PROFILES['short'], 2.0)
    vela = _actor(scene, 'tall', VELA_X, 1.6)
    pip = _actor(scene, 'short', pip_x, 2.0)
    oro = _actor(scene, 'broad', ORO_X, 1.8)
    actors = {'pip': pip, 'vela': vela, 'oro': oro}
    report = {'standing_root_x': pip_x, 'bench_seat': list(BENCH_SEAT),
              'box_rest': list(BOX_REST), 'control': control}

    # Expression keys come first so the articulation can install its banks.
    effort = [(0.0, 'neutral'), (_W_TIMES['grip'], 'effort'),
              (_W_TIMES['release'], 'effort'), (_W_TIMES['end'], 'neutral')]
    edits = expression_edits(pip, effort)
    edits += expression_edits(vela, [(0.0, 'neutral')])
    edits += expression_edits(oro, [(0.0, 'neutral')])
    apply_face(pip, gaze=[(0.0, (0.35, 0.05))],
               eye=[(0.0, 1.0), (1.6, 1.0), (1.6 + 2 / FPS, 0.0), (1.6 + 4 / FPS, 1.0),
                    (7.4, 1.0), (7.4 + 2 / FPS, 0.0), (7.4 + 4 / FPS, 1.0)])
    apply_face(vela, gaze=[(0.0, (0.2, 0.0))],
               eye=[(0.0, 1.0), (9.1, 1.0), (9.1 + 2 / FPS, 0.0), (9.1 + 4 / FPS, 1.0)])
    apply_face(oro, gaze=[(0.0, (-0.3, 0.05))],
               eye=[(0.0, 1.0), (14.0, 1.0), (14.0 + 2 / FPS, 0.0), (14.0 + 4 / FPS, 1.0)])
    for who in ('pip', 'oro'):
        apply_articulation(actors[who], score, timeline, profile=who)
    if control:
        for who in ('pip', 'oro'):
            apply_visemes(actors[who], [(0.0, 'MBP')], profile=who)

    # Helper windows in disjoint time order. The leg bridge eases the rig's
    # neutral ankle targets onto the seat helper's straight-leg standing pose
    # before the sit window runs.
    splice = _Splice(scene)

    weight_plan = splice.window(WEIGHT_T0, lambda: apply_two_hand_carry(
        scene, pip, box, _PROFILES['short'], times=_W_TIMES, rest=BOX_REST,
        place=BOX_REST, lift=LIFT, weight='heavy'))
    report['weight_beats'] = weight_plan['beats']

    door_plan = splice.window(DOOR_T0, lambda: open_door(
        scene, vela, door, _PROFILES['tall'], _D_TIMES, DOOR_ANGLE))
    report['door'] = {'angle': DOOR_ANGLE, 'rotation': door_plan['door']}

    handoff_plan = splice.window(HANDOFF_T0, lambda: hand_over(
        scene, pip, oro, box, _PROFILES['short'], _PROFILES['broad'],
        _H_TIMES, BOX_REST, HANDOFF_RECEIVER, 2.0))
    report['handoff'] = {'exchange': list(handoff_plan['exchange'])}

    splice.window(PLACE_T0, lambda: pick_and_place(
        scene, oro, box, _PROFILES['broad'], grip='right',
        rest=HANDOFF_RECEIVER, place=ORO_PLACE,
        times=_P_TIMES, lift=LIFT, side='near'))
    report['place'] = {'rest': list(HANDOFF_RECEIVER), 'place': list(ORO_PLACE), 'lift': LIFT}

    splice.window(BRIDGE_T0, lambda: _leg_bridge(scene, pip))
    report['leg_bridge'] = {'from': 'rig neutral', 'to': 'straight-leg standing',
                            'window_s': [BRIDGE_T0, SIT_T0]}

    sit_plan = splice.window(SIT_T0, lambda: sit_and_stand(
        scene, pip, BENCH_SEAT, _PROFILES['short'], _S_TIMES,
        (pip_x, FLOOR - 2.0 * sum(_PROFILES['short'].leg_lengths)), 2.0))
    report['sit'] = {key: (list(value) if isinstance(value, tuple) else value)
                     for key, value in sit_plan.items()
                     if key in ('seat', 'floor', 'standing_root', 'seated_root')}
    _fit_cast(scene, actors)
    return scene, edits, report, actors


def _leg_bridge(scene, pip):
    """Ease Pip's knees onto the seat helper's straight-leg standing pose.

    The carry helper holds the rig's neutral (slightly bent) ankle targets,
    while ``sit_and_stand`` derives its standing pose from a straight-leg
    floor: ankle world y = floor − scale·SOLE_DROP with floor = root y +
    scale·sum(leg lengths). The bridge makes that transition continuous
    before the sit window, using exactly the helper's standing targets.
    """
    proportions = _PROFILES['short']
    scale = 2.0
    root_y = FLOOR - scale * sum(proportions.leg_lengths)
    ankle_y = FLOOR - scale * SOLE_DROP
    stance = proportions.neutral_targets()
    straight = {side: (stance[f'leg.{side}.target'][0], (ankle_y - root_y) / scale)
                for side in ('near', 'far')}
    tracks = _seconds_tracks(scene)
    for side in ('near', 'far'):
        node_id = pip.node_id(f'leg.{side}.target')
        x_keys = tracks[node_id]['x']
        y_keys = tracks[node_id]['y']
        if [key[0] for key in x_keys] != [key[0] for key in y_keys]:
            raise ValueError(f'{node_id}: leg target tracks disagree')
        base = [(x_key[0], (x_key[1], y_key[1]), x_key[2])
                for x_key, y_key in zip(x_keys, y_keys)]
        current = (stance[f'leg.{side}.target'][0],
                   _sample(tracks, node_id, 'y', BRIDGE_T0))
        scene.set_leg_targets(node_id, base + [
            (BRIDGE_T0, current, 'linear'), (SIT_T0, straight[side], 'linear')])


# ------------------------------------------------------------------ dialogue

def _read_pcm(path, source):
    """Slice one stereo PCM16 wav range as little-endian bytes.

    The RIFF header is parsed directly because ``examples/wave.py`` shadows
    the standard library module on the project's PYTHONPATH.
    """
    start, end = source
    data = path.read_bytes()
    if data[:4] != b'RIFF' or data[8:12] != b'WAVE':
        raise ValueError(f'{path}: not a RIFF/WAVE file')
    fmt = body = None
    pos = 12
    while pos + 8 <= len(data):
        chunk_id, size = data[pos:pos + 4], int.from_bytes(data[pos + 4:pos + 8], 'little')
        chunk = data[pos + 8:pos + 8 + size]
        if chunk_id == b'fmt ':
            fmt = chunk
        elif chunk_id == b'data':
            body = chunk
        pos += 8 + size + (size % 2)
    if fmt is None or body is None:
        raise ValueError(f'{path}: missing fmt/data chunk')
    tag, channels, rate, _rate_b, _block, bits = struct.unpack('<HHIIHH', fmt[:16])
    if (tag, channels, rate, bits) != (1, 2, RATE, 16):
        raise ValueError(f'{path}: expected 48 kHz stereo PCM16')
    frames = len(body) // 4
    if not 0 <= start < end <= frames:
        raise ValueError(f'{path}: slice {source} outside {frames} frames')
    pcm = body[start * 4:end * 4]
    if len(pcm) != (end - start) * 4:
        raise ValueError(f'{path}: short read')
    return pcm


def _corrected_marks(marks, fixture, source):
    """Snap automatic MBP marks onto the fixture's hand-measured closures."""
    start, end = source
    corrections = []
    for closure in fixture.closures:
        if not start <= closure.sample < end:
            continue
        candidates = [mark for mark in marks if mark.viseme == 'MBP'
                      and abs(mark.source_sample - closure.sample) <= _MBP_WINDOW]
        if candidates:
            mark = min(candidates, key=lambda m: (abs(m.source_sample - closure.sample), m.id))
            corrections.append(dict(word=closure.word, phones=closure.phones,
                                    automatic=mark.source_sample, closure=closure.sample,
                                    moved=True, mark_id=mark.id))
            marks = [VisemeMark(mark.id, closure.sample, mark.viseme) if other is mark
                     else other for other in marks]
        else:
            fresh = VisemeMark(f'hand-{closure.word}', closure.sample, 'MBP')
            marks = [*marks, fresh]
            corrections.append(dict(word=closure.word, phones=closure.phones,
                                    automatic=None, closure=closure.sample,
                                    moved=False, mark_id=fresh.id))
    marks = sorted(marks, key=lambda m: (m.source_sample, m.id))
    samples = [mark.source_sample for mark in marks]
    if len(set(samples)) != len(samples):
        raise ValueError('corrected marks must have unique source samples')
    return tuple(marks), corrections


_LINE_FIXTURES = {'pip': 'short', 'oro': 'broad'}


def _score(audios=Path('audios')):
    """Build the corrected dialogue score plus its honesty report."""
    manifest = {entry['ruta'].split('/')[-1][:-4]: entry
                for entry in json.loads((audios / 'manifest.json').read_text())['archivos']}
    bindings, rows = [], []
    for line in LINES:
        fixture = next(f for f in VOICE_FIXTURES if f.character_id == _LINE_FIXTURES[line['who']])
        if fixture.asset_id != line['asset']:
            raise ValueError(f"{line['who']}: fixture asset is {fixture.asset_id}")
        declared = manifest[line['asset']]['sample_frames']
        if not line['source'][1] <= declared:
            raise ValueError(f"{line['asset']}: slice beyond {declared} frames")
        pcm = _read_pcm(audios / 'narracion' / f"{line['asset']}.wav", line['source'])
        alignment = align_spanish(line['text'], pcm, source_start=line['source'][0],
                                  pauses=line['pauses'])
        marks, corrections = _corrected_marks(list(alignment.marks), fixture, line['source'])
        bindings.append(DialogueBinding(line['who'], line['clip_id'], line['text'], marks))
        offset = line['frame'] * STEP - line['source'][0]
        for correction in corrections:
            automatic_offset = None if correction['automatic'] is None else round(
                (correction['automatic'] + offset) / STEP
                - (correction['closure'] + offset) / STEP, 3)
            rows.append(dict(word=correction['word'], who=line['who'],
                             clip_id=line['clip_id'], phones=correction['phones'],
                             automatic_sample=correction['automatic'],
                             closure_sample=correction['closure'],
                             automatic_offset_frames=automatic_offset,
                             corrected_timeline_frame=round(
                                 (correction['closure'] + offset) / STEP, 2),
                             moved=correction['moved']))
    return Dialogue(tuple(bindings)), rows


# -------------------------------------------------------------------- audio

def _timeline(scratch, audios=Path('audios')):
    """Prepare every asset and lay out the 25 s AudioTimeline."""
    manifest = {entry['ruta'].split('/')[-1][:-4]: entry
                for entry in json.loads((audios / 'manifest.json').read_text())['archivos']}
    prepared, records = {}, {}
    wanted = [_AMBIENCE, _MUSIC, *(asset for _, asset, _, _ in _SFX),
              *(line['asset'] for line in LINES)]
    for asset in dict.fromkeys(wanted):
        source = audios / manifest[asset]['ruta']
        bundle = scratch / f'prepared-{asset}'
        record = prepare_audio_asset(source, bundle, asset_id=asset)
        if record.sample_frames != manifest[asset]['sample_frames']:
            raise ValueError(f'{asset}: prepared length {record.sample_frames}')
        prepared[asset] = bundle
        records[asset] = record
    timeline = AudioTimeline()
    for track, kind in (('ambience', 'ambience'), ('music', 'music'),
                        ('effects', 'effects'), ('voice', 'voice')):
        timeline.add_track(track, kind)
        timeline.set_track_mix(track, gain=_GAINS[kind])
    for asset, record in records.items():
        timeline.add_asset(PreparedAudio(record.id, record.prepared_sha256,
                                         record.sample_frames))
    timeline.add_clip('ambience-bed', 'ambience', _AMBIENCE, frame=0, fps=FPS,
                      source_end=TAKE_SAMPLES)
    timeline.set_clip_fades('ambience-bed', fade_in=4800, fade_out=12_000)
    timeline.add_clip('music-bed', 'music', _MUSIC, frame=0, fps=FPS,
                      source_end=TAKE_SAMPLES)
    timeline.set_clip_fades('music-bed', fade_in=9600, fade_out=24_000)
    rows = []
    for clip_id, asset, frame, source in _SFX:
        start, end = source or (0, records[asset].sample_frames)
        timeline.add_clip(clip_id, 'effects', asset, frame=frame, fps=FPS,
                          source_start=start, source_end=end)
        fade_in = 480 if asset.startswith(('impacto', 'roce')) else 240
        timeline.set_clip_fades(clip_id, fade_in=fade_in, fade_out=480)
        rows.append(dict(clip=clip_id, asset=asset, frame=frame,
                         samples=end - start, gain=_GAINS['effects']))
    for line in LINES:
        start, end = line['source']
        timeline.add_clip(line['clip_id'], 'voice', line['asset'], frame=line['frame'],
                          fps=FPS, source_start=start, source_end=end)
        timeline.set_clip_fades(line['clip_id'], fade_in=240, fade_out=600)
        rows.append(dict(clip=line['clip_id'], asset=line['asset'], frame=line['frame'],
                         samples=end - start, gain=_GAINS['voice']))
    return timeline, rows


# ------------------------------------------------------------ acting/contact

def _seconds_tracks(scene):
    """Snapshot motions converted back to seconds for sampling and splicing."""
    duration = scene.duration
    return {node['id']: {channel: [(key[0] * duration, key[1], key[2]) for key in keys]
                         for channel, keys in node.get('motion', {}).items()
                         if isinstance(keys, list) and keys}
            for node in scene.snapshot()['nodes']}


def _sample(tracks, node_id, channel, t, default=None):
    keys = tracks.get(node_id, {}).get(channel)
    if not keys:
        return default
    return sample_keys(keys, t)


def _root_state(tracks, actor, t):
    return (_sample(tracks, actor.root_id, 'x', t, 0.0),
            _sample(tracks, actor.root_id, 'y', t, 0.0),
            _sample(tracks, actor.root_id, 'scale', t, 1.0))


def _shoulder_local(proportions, side):
    return ((0.08 if side == 'near' else 0.26) * proportions.torso_width,
            -0.86 * proportions.torso_length)


def _target_from_world(point, root, scale, shoulder, lean=0.0, hip_y=0.0):
    """The helpers' world-to-shoulder-local conversion under lean and hips."""
    ux = (point[0] - root[0]) / scale
    uy = (point[1] - root[1]) / scale - hip_y
    if lean:
        c, s = math.cos(math.radians(lean)), math.sin(math.radians(lean))
        ux, uy = ux * c + uy * s, -ux * s + uy * c
    return (ux - shoulder[0], uy - shoulder[1])


def _wrist_target(tracks, actor, side, t):
    node_id = actor.node_id(f'arm.{side}.target')
    return (_sample(tracks, node_id, 'x', t), _sample(tracks, node_id, 'y', t))


def _contact_targets(tracks, actor, who, side, prop, grip, lean, hip, t):
    rx, ry, scale = _root_state(tracks, actor, t)
    angle = _sample(tracks, prop.root_id, 'rotation', t, 0.0) or 0.0
    c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
    gx, gy = prop.grips[grip]
    grip_world = (_sample(tracks, prop.root_id, 'x', t) + gx * c - gy * s,
                  _sample(tracks, prop.root_id, 'y', t) + gx * s + gy * c)
    expected = _target_from_world(
        grip_world, (rx, ry), scale, _shoulder_local(_PROFILES[_WHO_BODY[who]], side),
        lean(t) if callable(lean) else lean, hip(t) if callable(hip) else hip)
    return expected, _wrist_target(tracks, actor, side, t), scale


def contact_report(tracks, actors, windows, *, tolerance=1.0):
    """Verify wrist-to-grip contact against the merged prop path.

    Each window maps (label, who, side, prop, grip, t0, t1, lean, hip) where
    lean and hip are callables of time. The expected shoulder-local target is
    re-derived from the prop root sampled on the merged track (rotated by the
    prop's own rotation track, which carries the door swing); the keyed wrist
    target must match within ``tolerance`` world pixels.
    """
    rows = []
    for label, who, side, prop, grip, t0, t1, lean, hip in windows:
        actor = actors[who]
        worst = 0.0
        steps = max(2, int((t1 - t0) * FPS))
        for i in range(steps + 1):
            t = t0 + (t1 - t0) * i / steps
            expected, actual, scale = _contact_targets(
                tracks, actor, who, side, prop, grip, lean, hip, t)
            worst = max(worst, math.hypot(actual[0] - expected[0],
                                          actual[1] - expected[1]) * scale)
        rows.append(dict(window=label, actor=who, grip=grip,
                         from_frame=round(t0 * FPS), to_frame=round(t1 * FPS),
                         worst_px=round(worst, 6), within=worst <= tolerance))
    return rows


def _lean_of(tracks, actor, node_role):
    node_id = actor.node_id(node_role)
    return lambda t: _sample(tracks, node_id, 'rotation', t, 0.0) or 0.0


def _hip_of(tracks, actor):
    node_id = actor.node_id('hip')
    return lambda t: _sample(tracks, node_id, 'y', t, 0.0) or 0.0


def _support_report(tracks, box, checkpoints, tolerance=0.5):
    """The box root must hold the named height at each checkpoint frame."""
    rows = []
    for frame, label, surface in checkpoints:
        y = _sample(tracks, box.root_id, 'y', frame / FPS)
        rows.append(dict(frame=frame, surface=label, expected_y=surface, box_root_y=y,
                         gap=round(abs(y - surface), 6),
                         holds=abs(y - surface) <= tolerance))
    return rows


def _support_checkpoints():
    """Checkpoint frames where the box root must hold a named surface height."""
    return [
        (20, 'bench', BENCH_SEAT[1]), (182, 'bench', BENCH_SEAT[1]),
        (320, 'bench', BENCH_SEAT[1]), (132, 'lifted-apex', BENCH_SEAT[1] - LIFT),
        (448, 'table', HANDOFF_RECEIVER[1]), (520, 'table', ORO_PLACE[1]),
        (590, 'table', ORO_PLACE[1])]


def _contact_windows(tracks, actors):
    """Grip windows re-derived from the merged scene, shared by tests and export."""
    box = _box_prop_view(None)
    door = _door_prop_view(None)
    pip = actors['pip']
    return [
        ('carry-grip', 'pip', 'near', box, 'right', _W_TIMES['grip'], _W_TIMES['release'],
         _lean_of(tracks, pip, 'torso'), _hip_of(tracks, pip)),
        ('carry-grip-far', 'pip', 'far', box, 'left', _W_TIMES['grip'], _W_TIMES['release'],
         _lean_of(tracks, pip, 'torso'), _hip_of(tracks, pip)),
        ('door-handle', 'vela', 'near', door, 'handle', _D_TIMES['contact'],
         _D_TIMES['release'], 0.0, 0.0),
        ('handoff-giver', 'pip', 'near', box, 'left', _H_TIMES['share0'], _H_TIMES['share1'],
         0.0, 0.0),
        ('handoff-receiver', 'oro', 'near', box, 'right', _H_TIMES['share0'], _H_TIMES['share1'],
         0.0, 0.0),
        ('table-grip', 'oro', 'near', box, 'right', _P_TIMES['grip'], _P_TIMES['release'],
         0.0, 0.0),
    ]


def _contacts_document(scene, tracks, actors, windows):
    """Viewer v1 sidecar: generated wrist contacts and sampled IK clearance."""
    nodes = {node['id']: node for node in scene.snapshot()['nodes']}
    rows = []
    for label, who, side, prop, grip, t0, t1, lean, hip in windows:
        actor = actors[who]
        arm_id = actor.node_id(f'arm.{side}.target')
        arm = nodes[arm_id]['arm']
        inner, outer = (_elbow_radius(arm['lengths'], angle) for angle in arm['joint_limits'])
        # Include exact contact boundaries and wrist keys in addition to the
        # scene-clock frames so that off-frame authored beats count as well.
        samples = {t0, t1, *(f / scene.fps for f in
                             range(math.ceil(t0 * scene.fps), math.floor(t1 * scene.fps) + 1))}
        samples.update(t for axis in 'xy' for t, _, _ in tracks[arm_id][axis] if t0 <= t <= t1)
        margin = math.inf
        for t in samples:
            expected, actual, scale = _contact_targets(
                tracks, actor, who, side, prop, grip, lean, hip, t)
            for wrist in (expected, actual):
                distance = math.hypot(wrist[0] - arm['shoulder'][0], wrist[1] - arm['shoulder'][1])
                margin = min(margin, scale * min(distance - inner, outer - distance))
        rows.append(dict(id=label, actor_id=actor.root_id, hand=side, prop_id=prop.root_id,
                         grip=grip, t0=t0, t1=t1, offset=[0, 0], reach_margin=max(0.0, margin)))
    return dict(version=1, contacts=rows)


# -------------------------------------------------------------- measurement

def _face_center(tracks, actor, who, t):
    """World position of one actor's face node origin at time t."""
    proportions = _PROFILES[_WHO_BODY[who]]
    rx, ry, scale = _root_state(tracks, actor, t)
    hip_y = _sample(tracks, actor.node_id('hip'), 'y', t, 0.0) or 0.0
    lean = _sample(tracks, actor.node_id('torso'), 'rotation', t, 0.0) or 0.0
    head_rot = _sample(tracks, actor.node_id('head'), 'rotation', t, 0.0) or 0.0

    def rotate(deg, point):
        c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
        return (point[0] * c - point[1] * s, point[0] * s + point[1] * c)

    head_local = rotate(lean, (0.0, -proportions.torso_length))
    face_local = rotate(lean + head_rot, (0.0, -32.0))
    return (rx + scale * (head_local[0] + face_local[0]),
            ry + scale * (hip_y + head_local[1] + face_local[1]))


def _face_box(tracks, actor, who, t, focus, zoom):
    """Native-resolution ROI covering one painted mouth for the whole take."""
    center = _face_center(tracks, actor, who, t)
    _, _, scale = _root_state(tracks, actor, t)
    lean = _sample(tracks, actor.node_id('torso'), 'rotation', t, 0.0) or 0.0
    c, s = math.cos(math.radians(lean)), math.sin(math.radians(lean))
    corners = []
    for fx, fy in ((-10.0, -48.0), (58.0, -48.0), (58.0, 32.0), (-10.0, 32.0)):
        world = (center[0] + scale * (fx * c - fy * s),
                 center[1] + scale * (fx * s + fy * c))
        screen = ((world[0] - focus[0]) * zoom + WIDTH / 2,
                  (world[1] - focus[1]) * zoom + HEIGHT / 2)
        corners.append((screen[0] / TAP_SCALE, screen[1] / TAP_SCALE))
    xs, ys = zip(*corners)
    pad = 6.0
    return (max(0, int(min(xs) - pad)), max(0, int(min(ys) - pad)),
            min(TAP_WIDTH, int(max(xs) + pad)), min(TAP_HEIGHT, int(max(ys) + pad)))


def _runs(values):
    """Half-open (start, end) runs of truthy values."""
    out, start = [], None
    for index, value in enumerate(values):
        if value and start is None:
            start = index
        elif not value and start is not None:
            out.append((start, index))
            start = None
    if start is not None:
        out.append((start, len(values)))
    return out


def _mbp_expectations(tracks, actors):
    """Authored MBP opacity intervals per character, in frames."""
    rows = {}
    for who, actor in actors.items():
        keys = tracks.get(f'{who}_viseme--MBP', {}).get('opacity', [])
        spans = []
        for index, (seconds, value, _) in enumerate(keys):
            if int(value) == 1:
                end = keys[index + 1][0] if index + 1 < len(keys) else DURATION
                spans.append((round(seconds * FPS), round(end * FPS)))
        rows[who] = spans
    return rows


def _mouth_measurement(native_tap, control_tap, decoded_tap, tracks, actors):
    """Classify closed-mouth runs against the forced-MBP control take.

    The ROI is per frame, not a padded union across the take: the moving
    camera sweeps one actor's union box across the other actors' faces, and
    their viseme motion then dominates the sum and hides every hold. Each
    frame uses that frame's own camera state, so only the actor's own mouth
    can enter its mask.
    """
    report = {}
    native_frames = _frame_iter(native_tap)
    control_frames = _frame_iter(control_tap)
    decoded_frames = _frame_iter(decoded_tap)
    stride = TAP_WIDTH * 4
    distances = {who: ([], []) for who in actors}
    boxes = {who: [] for who in actors}
    for index, (frame, control, decoded) in enumerate(
            zip(native_frames, control_frames, decoded_frames)):
        focus, zoom = _camera_state(index / FPS)
        for who, actor in actors.items():
            box = _face_box(tracks, actor, who, index / FPS, focus, zoom)
            boxes[who].append(box)
            x0, y0, x1, y1 = box
            native_gray, control_gray, decoded_gray, mask = [], [], [], []
            for y in range(y0, y1):
                row_f = frame[y * stride + x0 * 4:y * stride + x1 * 4]
                row_c = control[y * stride + x0 * 4:y * stride + x1 * 4]
                row_d = decoded[y * stride + x0 * 4:y * stride + x1 * 4]
                for i in range(0, len(row_f), 4):
                    for row, store in ((row_f, native_gray), (row_c, control_gray),
                                       (row_d, decoded_gray)):
                        r, g, b = row[i], row[i + 1], row[i + 2]
                        store.append((47 * r + 157 * g + 16 * b + 128) >> 8)
                    mask.append(max(abs(row_f[i + c] - row_c[i + c]) for c in range(4)) > 0)
            distances[who][0].append(sum(abs(a - b) for a, b, on in
                                         zip(native_gray, control_gray, mask) if on))
            distances[who][1].append(sum(abs(a - b) for a, b, on in
                                         zip(decoded_gray, control_gray, mask) if on))
    for who, (native, decoded) in distances.items():
        nonzero = [d for d in native if d > 0]
        if not nonzero:
            raise RuntimeError(f'{who}: degenerate mouth reference (control == native everywhere)')
        threshold = min(nonzero) / 2
        closed_native = [d < threshold for d in native]
        closed_decoded = [d < threshold for d in decoded]
        union = (min(b[0] for b in boxes[who]), min(b[1] for b in boxes[who]),
                 max(b[2] for b in boxes[who]), max(b[3] for b in boxes[who]))
        report[who] = dict(roi=list(union), threshold=threshold,
                           native_closed_frames=sum(closed_native),
                           decoded_closed_frames=sum(closed_decoded),
                           native_runs=_runs(closed_native),
                           decoded_runs=_runs(closed_decoded),
                           min_native_separation=min(nonzero))
    return report


def _closure_measurement(mouth, expectations):
    """Match measured closed runs to the authored MBP hold intervals."""
    rows = []
    for who, spans in expectations.items():
        for expected in spans:
            expected_mid = (expected[0] + expected[1]) / 2
            candidates = sorted(
                (((run[0] + run[1]) / 2 - expected_mid, run)
                 for run in mouth[who]['decoded_runs']), key=lambda item: abs(item[0]))
            if not candidates:
                rows.append(dict(who=who, expected_frames=list(expected),
                                 measured_frames=None, error_frames=None, matched=False))
                continue
            (error, run), second = candidates[0], \
                candidates[1] if len(candidates) > 1 else (10_000.0, (0, 0))
            rows.append(dict(who=who, expected_frames=list(expected), measured_frames=list(run),
                             error_frames=round(error, 2),
                             matched=abs(error) <= 1.5 and abs(error - second[0]) > 1.0))
    return rows


# ------------------------------------------------------------- clock/streams

def _probe(path, *args):
    result = subprocess.run(
        ['ffprobe', '-v', 'error', '-print_format', 'json', *args, str(path)],
        stdout=subprocess.PIPE, check=True, timeout=300)
    return json.loads(result.stdout)


def _clock_check(take):
    """Exact video PTS/durations and AAC priming/interval evidence."""
    streams = _probe(take, '-show_entries', 'stream=codec_type')['streams']
    if sorted(s['codec_type'] for s in streams) != ['audio', 'video']:
        raise ValueError(f'{take}: expected exactly one video and one audio stream')
    result = _probe(take, '-select_streams', 'v:0', '-show_streams', '-show_frames',
                    '-show_entries',
                    'stream=codec_name,width,height,pix_fmt,color_space,r_frame_rate,'
                    'avg_frame_rate,time_base,start_pts,duration_ts:frame=pts,duration,pkt_duration')
    video, = result['streams']
    base = Fraction(video['time_base'])
    errors = []
    if (video['r_frame_rate'], video['avg_frame_rate']) != (f'{FPS}/1',) * 2:
        errors.append(f"rate {video['r_frame_rate']}/{video['avg_frame_rate']}")
    if video['start_pts'] != 0 or video['duration_ts'] * base != Fraction(FRAMES, FPS):
        errors.append(f"duration {video['duration_ts']} * {base}")
    if len(result['frames']) != FRAMES:
        errors.append(f"frames {len(result['frames'])}")
    for i, frame in enumerate(result['frames']):
        if frame['pts'] * base != Fraction(i, FPS):
            errors.append(f'pts at frame {i}')
        if Fraction(frame.get('duration', frame.get('pkt_duration', 0))) * base != Fraction(1, FPS):
            errors.append(f'duration at frame {i}')
    audio_result = _probe(take, '-select_streams', 'a:0', '-show_streams', '-show_packets',
                          '-show_entries',
                          'stream=codec_name,sample_rate,channels,channel_layout,time_base,'
                          'start_pts,duration_ts:packet=pts,duration:packet_side_data='
                          'side_data_type,skip_samples,discard_padding')
    audio, = audio_result['streams']
    first, *payload = audio_result['packets']
    skip = next((s['skip_samples'] for s in first.get('side_data_list', [])
                 if s['side_data_type'] == 'Skip Samples'), 0)
    priming_ok = (first['pts'], first['duration'], skip) == (-1024, 1024, 1024)
    if not priming_ok:
        errors.append(f"aac priming {first['pts']}/{first['duration']}/{skip}")
    end = 0
    for packet in payload:
        duration = min(TAKE_SAMPLES - end, 1024)
        if not duration > 0 or (packet['pts'], packet['duration']) != (end, duration):
            errors.append(f'aac interval at sample {end}')
            break
        end += duration
    if end != TAKE_SAMPLES:
        errors.append(f'aac endpoint {end}')
    return dict(video=dict(codec=video['codec_name'], width=video['width'],
                           height=video['height'], pix_fmt=video['pix_fmt'],
                           color_space=video.get('color_space'), fps=FPS,
                           frames=FRAMES, time_base=str(base),
                           all_pts_and_durations_exact=not any('frame' in e or 'pts' in e
                                                              or 'duration' in e for e in errors)),
                audio=dict(codec=audio['codec_name'], sample_rate=audio['sample_rate'],
                           channels=audio['channels'], layout=audio.get('channel_layout'),
                           payload_packets=len(payload), end_sample=end,
                           skipped_priming_samples=skip, priming_ok=priming_ok),
                errors=errors[:8], exact=not errors)


# ------------------------------------------------------------------ waveform

def _pcm16(raw):
    values = array('h')
    values.frombytes(raw)
    if sys.byteorder != 'little':
        values.byteswap()
    return values


def _cosine(a, b):
    denom = math.sqrt(sum(x * x for x in a) * sum(y * y for y in b))
    return sum(x * y for x, y in zip(a, b)) / denom if denom else 0.0


def _lag(ref, got, start, stop, radius=4000):
    """Positive means the decoded waveform is late (v0.10 search protocol)."""
    lo, hi = max(start, radius), min(stop, len(ref) - radius)
    ref_base = ref[lo:hi]
    if not ref_base or math.sqrt(sum(x * x for x in ref_base) / len(ref_base)) < 3.28:
        return None

    def search(delays, stride):
        stride = max(1, int(stride) | 1)
        a = ref[lo:hi:stride]
        return sorted(((_cosine(a, got[lo + d:hi + d:stride]), d) for d in delays),
                      key=lambda pair: (-pair[0], abs(pair[1]), pair[1]))

    coarse = search(range(-radius, radius + 1, 8), (hi - lo) // 700)
    seeds = []
    for _, delay in coarse:
        if all(abs(delay - old) > 8 for old in seeds):
            seeds.append(delay)
            if len(seeds) == 3:
                break
    fine = {delay for seed in seeds
            for delay in range(max(-radius, seed - 8), min(radius, seed + 8) + 1)}
    value, delay = search(fine, (hi - lo) // 4000)[0]
    return dict(lag_samples=delay, lag_ms=round(1000 * delay / RATE, 6),
                peak_cosine=round(value, 8),
                zero_lag_full_interval_cosine=round(_cosine(ref[start:stop], got[start:stop]), 8))


def _waveform_check(take, reference):
    """Decode the AAC track and correlate it against the native mix."""
    decoded = subprocess.run(
        ['ffmpeg', *_FF, '-i', str(take), '-map', '0:a:0', '-f', 's16le', 'pipe:1'],
        stdout=subprocess.PIPE, check=True, timeout=600).stdout
    count = len(reference) // 4
    padded = len(decoded) // 4 - count
    if not 0 <= padded < 1024:
        raise ValueError(f'{take}: AAC decoder length differs by {padded} samples')
    ref, got = _pcm16(reference), _pcm16(decoded[:len(reference)])
    checks = {}
    for i, channel in enumerate(('left', 'right')):
        rows = {}
        for label, start, end in [('full', 0, count)] + \
                [(f'third_{j + 1}', count * j // 3, count * (j + 1) // 3) for j in range(3)]:
            value = _lag(ref[i::2], got[i::2], start, end)
            if value is None and label == 'full':
                raise ValueError(f'{take}: silent {channel} channel')
            if value and (value['peak_cosine'] < .90
                          or value['zero_lag_full_interval_cosine'] < .90
                          or abs(value['lag_samples']) > 48):
                raise ValueError(f'{take}: {channel}/{label} AAC mismatch: {value}')
            rows[label] = value
        checks[channel] = rows
    return dict(reference_pcm_samples=count, raw_decoded_samples=len(decoded) // 4,
                tail_samples_outside_track=padded, lag_search_radius_samples=4000,
                channel_intervals=checks)


# ------------------------------------------------------------------- fidelity

def _psnr_report(native_tap, decoded_tap, stats_path):
    """Per-frame paired PSNR between the rendered tap and the decoded tap.

    Both taps are converted to rgb24 before the metric: the H.264 yuv420p
    delivery does not carry the native render's alpha plane, and averaging
    the missing constant-255 channel into the score would report the absent
    channel, not picture fidelity (RGB planes sit at ~40-50 dB).
    """
    tap_size = ['-f', 'rawvideo', '-pixel_format', 'rgba',
                '-video_size', f'{TAP_WIDTH}x{TAP_HEIGHT}', '-framerate', str(FPS)]
    subprocess.run(
        ['ffmpeg', *_FF, *tap_size, '-i', str(native_tap), *tap_size, '-i', str(decoded_tap),
         '-filter_complex',
         f'[0:v]format=rgb24[a];[1:v]format=rgb24[b];'
         f'[a][b]psnr=stats_file={stats_path}:shortest=1',
         '-f', 'null', '-'], stdout=subprocess.DEVNULL, check=True, timeout=900)
    rows = []
    for line in stats_path.read_text().splitlines():
        fields = dict(part.split(':', 1) for part in line.split() if ':' in part)
        if 'psnr_avg' in fields:
            rows.append((int(fields['n']) - 1, float(fields['psnr_avg'].rstrip('dB'))))
    if len(rows) != FRAMES:
        raise ValueError(f'psnr rows {len(rows)} != {FRAMES}')
    worst = min(rows, key=lambda row: row[1])
    return dict(paired_frames=len(rows), min_psnr_db=round(worst[1], 3),
                worst_frame=worst[0], target_db=PSNR_TARGET_DB,
                target_met=worst[1] >= PSNR_TARGET_DB)


# --------------------------------------------------------------------- codec

def _read_exact(stream, size, what):
    chunks = []
    remaining = size
    while remaining:
        chunk = stream.read(min(remaining, 1 << 20))
        if not chunk:
            raise RuntimeError(f'short {what}: missing {remaining} of {size} bytes')
        chunks.append(chunk)
        remaining -= len(chunk)
    return b''.join(chunks)


def _render_frames(project, count, consumer, *, what='native frame'):
    """Stream the native renderer through ``consumer(frame, index)``.

    A drain thread empties the renderer's stderr so a chatty validator can
    never block the render by filling its pipe buffer.
    """
    frames = subprocess.Popen([os.environ['TRAZEMPO_GRAPH_FRAMES'], str(project)],
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    err_chunks = []

    def _drain(pipe):
        while True:
            chunk = pipe.read(65_536)
            if not chunk:
                break
            err_chunks.append(chunk)
        pipe.close()

    drain = threading.Thread(target=_drain, args=(frames.stderr,), daemon=True)
    drain.start()
    size = WIDTH * HEIGHT * 4
    try:
        for index in range(count):
            consumer(_read_exact(frames.stdout, size, what), index)
    finally:
        frames.stdout.close()
        code = frames.wait(timeout=300)
        drain.join(timeout=30)
        err = b''.join(err_chunks).decode(errors='replace')
        if code:
            raise RuntimeError(f'native renderer exited {code}: {err[-2000:]}')


def _render_mix(mixer, project, count):
    result = subprocess.run([str(mixer), str(project), str(count * STEP)],
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                            check=True, timeout=600)
    if len(result.stdout) != count * STEP * 4:
        raise ValueError(f'{project}: mix returned {len(result.stdout)} bytes')
    return result.stdout, result.stderr.decode().strip()


def _ffmpeg(args, what, scratch, *, timeout=1800):
    """Run one bounded file-to-file ffmpeg stage.

    Stderr goes to a scratch log (never an undrained pipe) and a failure
    surfaces the log tail. Stages run strictly one at a time.
    """
    log = scratch / f"ffmpeg-{what.replace(' ', '-')}.log"
    with log.open('wb') as handle:
        result = subprocess.run(['ffmpeg', *_FF, *args], stdout=subprocess.DEVNULL,
                                stderr=handle, timeout=timeout)
    if result.returncode:
        tail = log.read_text(errors='replace')[-2000:]
        raise RuntimeError(f'ffmpeg {what} failed ({result.returncode}): {tail}')
    print(f'    {what}: done', flush=True)


def _render_native_raw(project, count, destination, scratch, what):
    """Render native RGBA frames into one scratch file; no pipe fan-out."""
    handle = destination.open('wb')

    def consume(frame, index):
        handle.write(frame)
        if (index + 1) % 60 == 0:
            print(f'    {what}: {index + 1}/{count} frames', flush=True)

    try:
        _render_frames(project, count, consume, what=what)
    finally:
        handle.close()
    print(f'    {what}: wrote {destination.name}', flush=True)


def _wav_file(path, raw):
    """Write a 48 kHz stereo PCM16 RIFF file (44-byte canonical header)."""
    header = b'RIFF' + struct.pack('<I', 36 + len(raw)) + b'WAVE' + b'fmt ' + \
        struct.pack('<IHHIIHH', 16, 1, 2, RATE, RATE * 4, 4, 16) + \
        b'data' + struct.pack('<I', len(raw))
    with path.open('xb') as file:
        file.write(header + raw)


def _render_take_assets(project, scratch):
    """One native render pass into files: full take, detail windows, poster."""
    handles = [((start, end), (scratch / f'window-{start}-{end}.raw').open('wb'))
               for start, end in DETAIL_WINDOWS]
    poster = (scratch / 'poster-frame.raw').open('wb')
    full = (scratch / 'native-full.raw').open('wb')

    def consume(frame, index):
        full.write(frame)
        for (start, end), handle in handles:
            if start <= index < end:
                handle.write(frame)
        if index == POSTER_FRAME:
            poster.write(frame)
        if (index + 1) % 60 == 0:
            print(f'    native take: {index + 1}/{FRAMES} frames', flush=True)

    try:
        _render_frames(project, FRAMES, consume)
    finally:
        for _span, handle in handles:
            handle.close()
        poster.close()
        full.close()
    print(f'    native take: wrote {FRAMES} frames', flush=True)
    return ({f'{start}-{end}': Path(handle.name) for (start, end), handle in handles},
            Path(poster.name), Path(full.name))


def _encode_take(project, wav, destination, scratch):
    """Render the take once, file-to-file: full raw, then movie, then tap."""
    window_paths, poster_path, native_full = _render_take_assets(project, scratch)
    _ffmpeg([*_RAW_IN, '-i', str(native_full), '-i', str(wav),
             '-map', '0:v:0', '-map', '1:a:0', *_VIDEO, *_AAC, str(destination)],
            'take.mp4 encode', scratch)
    native_tap = scratch / 'native-tap.raw'
    _ffmpeg([*_RAW_IN, '-i', str(native_full),
             '-vf', f'scale={TAP_WIDTH}:{TAP_HEIGHT}:flags=area,format=rgba', '-f', 'rawvideo',
             '-pixel_format', 'rgba', str(native_tap)],
            'native tap downscale', scratch)
    return window_paths, poster_path, native_tap


def _render_control_tap(project, scratch):
    """Render the forced-MBP control take to its half-resolution tap."""
    control_full = scratch / 'control-full.raw'
    _render_native_raw(project, FRAMES, control_full, scratch, 'control take')
    tap = scratch / 'control-tap.raw'
    _ffmpeg([*_RAW_IN, '-i', str(control_full),
             '-vf', f'scale={TAP_WIDTH}:{TAP_HEIGHT}:flags=area,format=rgba', '-f', 'rawvideo',
             '-pixel_format', 'rgba', str(tap)],
            'control tap downscale', scratch)
    return tap


def _decode_tap(take, scratch):
    tap = scratch / 'decoded-tap.raw'
    _ffmpeg(['-i', str(take), '-map', '0:v:0', '-fps_mode', 'passthrough',
             '-vf', f'scale={TAP_WIDTH}:{TAP_HEIGHT}:flags=area,format=rgba', '-f', 'rawvideo',
             '-pixel_format', 'rgba', str(tap)],
            'decoded tap', scratch)
    return tap


def _frame_iter(tap_path, count=FRAMES):
    frame_bytes = TAP_WIDTH * TAP_HEIGHT * 4
    with tap_path.open('rb') as handle:
        for index in range(count):
            raw = handle.read(frame_bytes)
            if len(raw) != frame_bytes:
                raise RuntimeError(f'{tap_path}: short tap read at frame {index}')
            yield raw


def _weight_takes(scratch, destination):
    """Render light vs heavy carries side by side at half resolution."""
    panels = []
    for weight in ('light', 'heavy'):
        scene = build_weight_scene(weight)
        with TemporaryDirectory(prefix=f'trazempo-weight-{weight}-') as sub:
            project = scene.save(Path(sub) / 'project',
                                 validator=os.environ['TRAZEMPO_GRAPH'])
            full = scratch / f'weight-{weight}-full.raw'
            _render_native_raw(project, 8 * FPS, full, scratch, f'{weight} weight take')
            panel = scratch / f'weight-{weight}.raw'
            _ffmpeg([*_RAW_IN, '-i', str(full),
                     '-vf', f'scale={TAP_WIDTH}:{TAP_HEIGHT}:flags=area,format=rgba', '-f', 'rawvideo',
                     '-pixel_format', 'rgba', str(panel)],
                    f'{weight} weight downscale', scratch)
            panels.append(panel)
    _ffmpeg([*_TAP_IN, '-i', str(panels[0]),
             *_TAP_IN, '-i', str(panels[1]),
             '-filter_complex', '[0:v][1:v]hstack=inputs=2', *_VIDEO,
             str(destination)],
            'weight-compare encode', scratch)
    stream = _probe(destination, '-select_streams', 'v:0', '-show_streams')['streams'][0]
    return dict(codec=stream['codec_name'], width=stream['width'], height=stream['height'],
                panel_frames=8 * FPS, weights=['light', 'heavy'], fps=FPS,
                layout='light | heavy side by side, no audio')


def _encode_slow(window_paths, destination, scratch):
    """Concatenate the captured detail windows at half speed."""
    inputs, parts = [], []
    for index, (start, end) in enumerate(DETAIL_WINDOWS):
        inputs += *_RAW_IN, '-i', str(window_paths[f'{start}-{end}'])
        parts.append(f'[{index}:v]setpts=2*PTS[v{index}]')
    chain = ';'.join(parts) + ';' + ''.join(f'[v{i}]' for i in range(len(parts))) + \
        f'concat=n={len(parts)}:v=1:a=0[vout]'
    _ffmpeg([*inputs, '-filter_complex', chain,
             '-map', '[vout]', *_VIDEO, str(destination)],
            'slow-details encode', scratch)
    stream = _probe(destination, '-select_streams', 'v:0', '-show_streams')['streams'][0]
    return dict(codec=stream['codec_name'], windows=[list(w) for w in DETAIL_WINDOWS],
                source_frames=sum(end - start for start, end in DETAIL_WINDOWS),
                speed='0.5x', fps=FPS, no_audio=True)


def _encode_poster(poster_raw, destination, scratch):
    _ffmpeg([*_RAW_IN, '-i', str(poster_raw), '-frames:v', '1',
             '-update', '1', '-q:v', '2', str(destination)],
            'poster encode', scratch, timeout=300)


# ----------------------------------------------------------------- publishing

def _digest(path):
    sha = hashlib.sha256()
    with path.open('rb') as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b''):
            sha.update(chunk)
    return sha.hexdigest()


def _write_json(path, data):
    path.write_text(json.dumps(data, indent=2, sort_keys=True, default=str) + '\n')


def _already_delivered(output):
    """Re-verify a finished bundle instead of rewriting it."""
    metrics = json.loads((output / METRICS).read_text())
    version = metrics.get('version', 1)
    outputs = _LEGACY_OUTPUTS
    if version != 1 or CONTACTS in metrics.get('outputs', {}) or (output / CONTACTS).exists():
        validate_metrics(metrics)
        if version != 2:
            raise ValueError('metrics version 2 is required for a bundle with contacts.json')
        outputs = BUNDLE_OUTPUTS
    rows = {}
    for name in outputs:
        path = output / name
        if not path.exists():
            raise FileNotFoundError(f'{output}: delivered bundle is missing {name}')
        if name in metrics.get('outputs', {}):
            rows[name] = 'matches' if _digest(path) == metrics['outputs'][name] else 'CHANGED'
        else:
            rows[name] = 'present'
    bad = [name for name, state in rows.items() if state == 'CHANGED']
    if bad:
        raise ValueError(f'{output}: delivered digests no longer match metrics.json: {bad}')
    return metrics, rows


def publish(staged, output):
    """Copy the staged bundle into a fresh, exclusive output directory."""
    if output.exists() or output.is_symlink():
        raise FileExistsError(f'output already exists: {output}')
    shutil.copytree(staged, output)
    for relative in BUNDLE_OUTPUTS:
        if not (output / relative).exists():
            raise RuntimeError(f'publish missing {relative}')


def _prepared_from(scratch, bundles):
    return {asset: str(path) for asset, path in bundles.items()}


def _README(metrics):
    contacts = metrics['contacts']
    closures = metrics['closures']
    worst_contact = max(row['worst_px'] for row in contacts)
    worst_closure = max((abs(row['error_frames']) for row in closures
                         if row['error_frames'] is not None), default=0.0)
    return f"""# La última entrega (Trazempo v0.11, T9)

One continuous 25 second 1080p24 shot built with the v0.11 SDK helpers:

1. **0.4-8.0 s** — Pip heaves the heavy box off the workbench (two-hand carry).
2. **8.4-12.2 s** — Vela opens the front door.
3. **12.8-18.4 s** — Pip hands the box to Oro through one shared grip.
4. **18.8-21.4 s** — Oro squares it on the table (pick and place).
5. **21.8-25.0 s** — Pip sinks onto the bench, spent (sit and stand).

Two short Spanish lines come from the prepared narration fragments with a
corrected dialogue score. The camera is one Camera2D follow shot with a
1.5:1 parallax wall and dust/shake impact Cues.

## Contents

- `project/` — editable graph, expression edits, dialogue and audio, with
  `{CONTACTS}` for the six generated grip contacts and their sampled reach margins.
- `{TAKE}` — the full-fidelity take (H.264 1080p24 + AAC 48 kHz stereo).
- `{WEIGHT_TAKE}` — the same 8 s carry rendered with the light profile (left)
  and the heavy profile (right), side by side.
- `{SLOW_TAKE}` — four detail windows at half speed: heave, door contact,
  shared grip, table set-down and the sit.
- `{POSTER}` — full-resolution frame {POSTER_FRAME} (mid shared grip).
- `{METRICS}` — every number below, with method notes.

## Measured results

- Grip contacts: worst {_worst(worst_contact)} px across {len(contacts)} windows.
- Authored MBP closures matched in the decoded images: worst
  {worst_closure} frames off (target ≤ 1.5).
- PSNR (native vs decoded, 960x540 taps): {metrics['fidelity']['min_psnr_db']} dB
  worst frame (target ≥ {PSNR_TARGET_DB}).
- AAC waveform lag vs the native mix: {metrics['waveform']['channel_intervals']['left']['full']['lag_samples']} samples
  (target |lag| ≤ 48).
- Video clock: {FRAMES} frames with exact PTS/durations: {metrics['clock']['video']['all_pts_and_durations_exact']}.

## Verify

    source target/v08/env.sh
    python3 -B -m unittest examples.test_objects_showcase
    python3 -B examples/objects_showcase.py exports/trazempo-v011   # re-verifies

Re-running against this bundle checks the media and contact sidecar digests
and exits without rewriting anything.
"""


def _worst(value):
    return f'{value:.3f}'


# --------------------------------------------------------------------- export

# Metric contract: every top-level key the manifest must carry, the per-row
# fields of its list sections, and the digested outputs.
_METRIC_ROW_FIELDS = {
    'contacts': ('window', 'actor', 'grip', 'from_frame', 'to_frame', 'worst_px', 'within'),
    'support': ('frame', 'surface', 'expected_y', 'box_root_y', 'gap', 'holds'),
    'closures': ('who', 'expected_frames', 'measured_frames', 'error_frames', 'matched'),
}
_METRIC_TOP_KEYS = ('version', 'story', 'duration_s', 'fps', 'frames', 'width',
                    'height', 'mix_pcm_stats', 'build', 'camera', 'score', 'audio',
                    'contacts', 'support', 'mouth', 'closures', 'waveform', 'clock',
                    'fidelity', 'weight', 'slow', 'outputs', 'method')
_LEGACY_DIGESTED = (TAKE, WEIGHT_TAKE, SLOW_TAKE, POSTER)
_METRIC_DIGESTED = (*_LEGACY_DIGESTED, CONTACTS)


def validate_metrics(metrics):
    """Raise ValueError unless the manifest carries the full published schema."""
    missing = [key for key in _METRIC_TOP_KEYS if key not in metrics]
    if missing:
        raise ValueError(f'metrics missing top-level keys: {missing}')
    version = metrics['version']
    if version not in (1, 2):
        raise ValueError(f'unsupported metrics version {version!r}')
    for section, fields in _METRIC_ROW_FIELDS.items():
        for index, row in enumerate(metrics[section]):
            absent = [field for field in fields if field not in row]
            if absent:
                raise ValueError(f'metrics {section}[{index}] missing fields: {absent}')
    digested = _LEGACY_DIGESTED if version == 1 else _METRIC_DIGESTED
    for name in digested:
        digest = metrics['outputs'].get(name)
        if not isinstance(digest, str) or len(digest) != 64:
            raise ValueError(f'metrics outputs missing a sha256 digest for {name}')
    video = metrics['clock'].get('video', {})
    if not isinstance(video.get('all_pts_and_durations_exact'), bool):
        raise ValueError('metrics clock.video.all_pts_and_durations_exact must be boolean')
    return metrics


def export(output):
    """Stage the delivery privately, then publish it exclusively."""
    output = Path(output)
    if output.exists() or output.is_symlink():
        if not (output / METRICS).is_file():
            # An occupied directory that is not a verified delivery: refuse
            # instead of probing it for a manifest it cannot have.
            raise FileExistsError(f'output already exists: {output}')
        metrics, rows = _already_delivered(output)
        print(f'{output}: delivery verified: ' +
              ', '.join(f'{name} {state}' for name, state in rows.items()))
        return metrics
    validator = Path(os.environ['TRAZEMPO_GRAPH'])
    mixer = validator.with_name('mix_pcm')
    with TemporaryDirectory(prefix='trazempo-v011-') as directory:
        scratch = Path(directory)
        staged = scratch / 'staged'
        staged.mkdir()
        print('stage: score + timeline', flush=True)
        score, score_rows = _score()
        timeline, audio_rows = _timeline(scratch)
        print('stage: building showcase scenes', flush=True)
        scene, edits, build_report, actors = build_showcase(score, timeline)
        control_scene, control_edits, _, _ = build_showcase(score, timeline, control=True)
        # The merged scene is final once the helper windows have run: sample its
        # tracks once, before anything downstream needs them.
        tracks = _seconds_tracks(scene)
        windows = _contact_windows(tracks, actors)
        camera, camera_report = _camera()
        composed = compose(scene, camera)
        composed_control = compose(control_scene, camera)
        base = scene.save(staged / 'base', validator=validator, edits=edits)
        control_base = control_scene.save(scratch / 'control-base', validator=validator,
                                          edits=control_edits)
        bundles = {asset: scratch / f'prepared-{asset}'
                   for asset in (_AMBIENCE, _MUSIC, *(asset for _, asset, _, _ in _SFX),
                                 *(line['asset'] for line in LINES))}
        print('stage: staging audio project', flush=True)
        project = write_audio_project(base, staged / PROJECT_DIR, timeline=timeline,
                                      prepared_from=_prepared_from(scratch, bundles),
                                      scene=composed, validator=validator)
        _write_json(staged / CONTACTS, _contacts_document(scene, tracks, actors, windows))
        control_project = write_audio_project(
            control_base, scratch / 'control-project', timeline=timeline,
            prepared_from=_prepared_from(scratch, bundles), scene=composed_control,
            validator=validator)
        pcm, mix_stats = _render_mix(mixer, project, FRAMES)
        wav = scratch / 'native.wav'
        _wav_file(wav, pcm)
        print('stage: native render + take encode', flush=True)
        take = staged / TAKE
        window_paths, poster_path, native_tap = _encode_take(project, wav, take, scratch)
        print('stage: control take', flush=True)
        control_tap = _render_control_tap(control_project, scratch)
        print('stage: decoded tap', flush=True)
        decoded_tap = _decode_tap(take, scratch)
        mouth = _mouth_measurement(native_tap, control_tap, decoded_tap, tracks,
                                   {who: actor for who, actor in actors.items()
                                    if who != 'vela'})
        expectations = _mbp_expectations(tracks, actors)
        closures = _closure_measurement(mouth, expectations)
        print('stage: fidelity checks', flush=True)
        waveform = _waveform_check(take, pcm)
        clock = _clock_check(take)
        psnr = _psnr_report(native_tap, decoded_tap, scratch / 'psnr.txt')
        print('stage: weight, slow and poster encodes', flush=True)
        _encode_poster(poster_path, staged / POSTER, scratch)
        weight_rows = _weight_takes(scratch, staged / WEIGHT_TAKE)
        slow_rows = _encode_slow(window_paths, staged / SLOW_TAKE, scratch)
        contacts = contact_report(tracks, actors, windows)
        support = _support_report(tracks, _box_prop_view(scene), _support_checkpoints())
        metrics = dict(
            version=2, story='La última entrega: Pip heaves the heavy box off the bench, '
                             'Vela opens the door, Pip hands it to Oro through one shared '
                             'grip, Oro squares it on the table, Pip sits down exhausted.',
            duration_s=DURATION, fps=FPS, frames=FRAMES, width=WIDTH, height=HEIGHT,
            mix_pcm_stats=mix_stats,
            build=build_report, camera=camera_report, score=score_rows, audio=audio_rows,
            contacts=contacts, support=support, mouth=mouth, closures=closures,
            waveform=waveform, clock=clock, fidelity=psnr,
            weight=weight_rows, slow=slow_rows,
            outputs={name: _digest(staged / name) for name in _METRIC_DIGESTED},
            method=dict(
                splice='Each helper owns a disjoint window; merged tracks must agree exactly '
                       'at every boundary except instant hand-pose changes.',
                contacts='Wrist targets re-derived from the merged prop path must match the '
                         'keyed targets within one world pixel across each grip window. '
                         'The editable sidecar records the smallest sampled world-pixel '
                         'clearance of both targets to either elbow reach limit, floored at zero.',
                mouth='Per-actor ROI SAD against a forced-MBP control take rendered with '
                      'identical camera, audio and expressions; the mask is the union of '
                      'pixels where the native take ever differs from the control; closed '
                      'runs measured on the decoded take and matched to authored MBP holds.',
                waveform='Stereo s16le decode correlated against the native mix: coarse then '
                         'three-seed refined lag search per channel and third (v0.10 method).',
                fidelity='Paired per-frame PSNR over the delivered color planes at '
                         '960x540 area-scaled taps; both taps are converted to rgb24 '
                         'first because the yuv420p H.264 delivery does not carry the '
                         'native render alpha (its absence is not picture loss).',
                dialogue='Automatic align_spanish marks corrected onto hand-measured fixture '
                         'closures (MBP holds are exact, without ease lead).'))
        _write_json(staged / METRICS, validate_metrics(metrics))
        (staged / README).write_text(_README(metrics))
        publish(staged, output)
    print(f"{output}: published {', '.join(BUNDLE_OUTPUTS)}")
    print(f"contacts: worst {max(r['worst_px'] for r in contacts):.3f} px; "
          f"PSNR worst {psnr['min_psnr_db']} dB; "
          f"AAC lag {waveform['channel_intervals']['left']['full']['lag_samples']} samples; "
          f"closures matched {sum(r['matched'] for r in closures)}/{len(closures)}")
    return metrics


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('output', type=Path,
                        help='new bundle with editable contacts, or a finished bundle to verify')
    args = parser.parse_args()
    try:
        export(args.output)
    except GraphError as error:
        parser.exit(1, f'graph error: {error}\n')


if __name__ == '__main__':
    main()
