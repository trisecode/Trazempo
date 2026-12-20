"""Original score, Foley and Spanish dialogue for *El paquete equivocado*.

Call ``write_sound(root)`` after saving the six graphs and 24 fps cut sequence.
Only file synthesis is used: installed macOS ``say`` voices and local FFmpeg.
The returned line envelopes are indexed by shot-local picture frame and are
computed from the same voice-only PCM that the SDK schedules in each shot.
"""
from array import array
from hashlib import sha256
from io import BytesIO
import json
from math import exp, pi, sin, sqrt, tau
import os
from pathlib import Path
from random import Random
import re
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
import wave

from trazempo.audio import AudioTimeline, PreparedAudio, _stage_audio
from trazempo.sequence import _directory, _read_file
from trazempo.sequence_audio import _install_media, save_global_audio


_RATE, _FPS = 48_000, 24
_FRAME = _RATE // _FPS
_DURATIONS = (8, 10, 10, 12, 10, 10)
_LINES = (
    (2, 'vela', 4., 8.85, '¡Pip! Pasá, te estábamos esperando.'),
    (3, 'pip', 2., 5.75, 'Traje el paquete para Oro.'),
    (3, 'vela', 6., 9.85, 'Por acá, está en el taller.'),
    (4, 'oro', 4., 9.7, 'A ver esa pieza nueva.'),
    (5, 'oro', 2., 5.8, '¿Un pato? ¡Pedí un engranaje!'),
    (5, 'pip', 6., 9.85, '¡Me equivoqué de paquete!'),
    (6, 'pip', 1., 2.5, '¡Ya vuelvo!'),
)
# Prefer matching Mexican Spanish voices; tempo (WPM) and pitch (semitones)
# keep the characters distinct even if only one Spanish voice is installed.
_CAST = {
    'pip': ('Reed (Español (México))', 205, 2.2, -.12),
    'vela': ('Paulina (Español (México))', 179, .5, .13),
    'oro': ('Rocko (Español (México))', 163, -2.4, .05),
}


class _Stereo:
    def __init__(self, frames):
        self.left = array('f', [0.]) * frames
        self.right = array('f', [0.]) * frames

    def add(self, start, mono, *, gain=1., pan=0.):
        lg, rg = gain * sqrt(1. - pan), gain * sqrt(1. + pan)
        for index, value in enumerate(mono, round(start * _RATE)):
            if index >= len(self.left):
                break
            self.left[index] += value * lg
            self.right[index] += value * rg

    def pcm(self):
        return array('h', (max(-32768, min(32767, round(sample * 32767)))
                           for pair in zip(self.left, self.right) for sample in pair))


def _asset(bundle, id, pcm):
    if sys.byteorder != 'little':
        pcm = array('h', pcm)
        pcm.byteswap()
    output = BytesIO()
    with wave.open(output, 'wb') as wav:
        wav.setparams((2, 2, _RATE, 0, 'NONE', 'not compressed'))
        wav.writeframes(pcm.tobytes())
    data = output.getvalue()
    asset = PreparedAudio(id, sha256(data).hexdigest(), len(pcm) // 2)
    path = bundle / asset.prepared_path
    if not path.exists():
        path.write_bytes(data)
    return asset


def _clip(timeline, asset, track, start):
    timeline.add_asset(asset)
    timeline.add_clip(asset.id, track, asset.id, seconds=start)


def _fade(t, duration, edge):
    return min(1., t / edge, (duration - t) / edge)


def _installed_voices():
    listing = subprocess.run(['/usr/bin/say', '-v', '?'], capture_output=True,
                             text=True, check=True, timeout=15).stdout
    names = re.findall(r'^(.*?)\s+es_[A-Z]{2}\s+#', listing, re.MULTILINE)
    if not names:
        raise RuntimeError('Install a Spanish macOS voice before authoring the parcel soundtrack')
    fallback = 'Mónica' if 'Mónica' in names else names[0]
    return {actor: (name if name in names else fallback, *settings)
            for actor, (name, *settings) in _CAST.items()}


def _speech(scratch, id, text, settings):
    voice, wpm, semitones, pan = settings
    source = scratch / f'{id}.aiff'
    subprocess.run(['/usr/bin/say', '-v', voice, '-r', str(wpm), '-o', str(source), text],
                   stdin=subprocess.DEVNULL, capture_output=True, check=True, timeout=30)
    shifted = round(_RATE * 2 ** (semitones / 12))
    result = subprocess.run([
        'ffmpeg', '-nostdin', '-v', 'error', '-protocol_whitelist', 'file,pipe',
        '-i', str(source), '-af', f'aresample={_RATE},asetrate={shifted},'
        f'aresample={_RATE},atempo={_RATE / shifted:.9f}',
        '-ac', '1', '-c:a', 'pcm_s16le', '-f', 's16le', 'pipe:1',
    ], capture_output=True, check=True, timeout=30)
    mono = [sample for (sample,) in struct.iter_unpack('<h', result.stdout)]
    # Remove synthesizer padding without cutting off quiet consonants. A short
    # taper avoids a click; never truncate the speech to force it into its slot.
    step = _RATE // 200
    power = [sum(v * v for v in mono[i:i + step]) for i in range(0, len(mono), step)]
    threshold = max(power, default=0) * .00009
    active = [i for i, value in enumerate(power) if value > threshold]
    if not active:
        raise ValueError(f'{id}: installed voice did not produce speech')
    mono = mono[max(0, (active[0] - 1) * step):(active[-1] + 7) * step]
    gain = .62 / max(abs(v) for v in mono)
    sound = _Stereo(len(mono))
    sound.add(0., (v * _fade(i, len(mono), step) for i, v in enumerate(mono)), gain=gain, pan=pan)
    return sound.pcm()


def _mouth(pcm, start, duration):
    power = [0] * (duration * _FPS)
    for i in range(0, len(pcm), 2):
        frame = (start + i // 2) // _FRAME
        power[frame] += pcm[i] ** 2 + pcm[i + 1] ** 2
    peak = max(power)
    return [sqrt(value / peak) for value in power]


def _pluck(note, duration, *, bright=False):
    hz = 440. * 2 ** ((note - 69) / 12)
    for i in range(round(_RATE * duration)):
        t = i / _RATE
        phase = tau * hz * t
        # Body and two quickly dying string partials, plus a lightly detuned pick transient.
        body = sin(phase) * exp(-t * (4 if bright else 5.5))
        upper = .30 * sin(phase * 2.004) * exp(-13 * t) + .13 * sin(phase * 3) * exp(-18 * t)
        pick = .09 * sin(phase * (5.02 if bright else 4.01)) * exp(-68 * t)
        yield (body + upper + pick) * _fade(t, duration, .012)


def _score(lines):
    # 20 bars at 80 BPM: an original two-phrase motif, a sparse workshop
    # variation and a final ascending tag. 3 seconds per bar, no restarts at cuts.
    d, a, bm, g, em = (50, 57, 62, 66), (45, 57, 61, 64), (47, 54, 59, 62), (43, 55, 59, 62), (52, 55, 59, 64)
    chords = (d, bm, g, a, d, g, em, a, bm, g, d, a, g, d, em, a, bm, g, a, d)
    phrases = (
        ((1, 74), (2, 78), (4, 76), (5.5, 69)), ((0, 71), (2.5, 74), (4, 78), (6, 76)),
        ((1, 67), (3, 71), (4.5, 74), (6, 71)), ((0, 69), (2, 73), (3, 76), (6.5, 73)),
    )
    bed = _Stereo(sum(_DURATIONS) * _RATE)
    for bar, chord in enumerate(chords):
        start = bar * 3.
        for beat in (0, 2):
            bed.add(start + beat * .75, _pluck(chord[0], .77), gain=.094, pan=-.10)
        for step, note in zip((1, 2.5, 3.5, 5, 6.5, 7.5), (*chord[1:], chord[2], chord[1], chord[3])):
            bed.add(start + step * .375, _pluck(note, .57), gain=.044, pan=-.48)
        melody = phrases[bar % 4]
        if 8 <= bar < 16:
            melody = ((1.5, chord[2] + 12), (5, chord[3] + 12))
        if bar == 19:
            melody = ((0, 69), (1, 74), (2, 78), (3, 81), (4, 86))
        for step, note in melody:
            bed.add(start + step * .375, _pluck(note, .76, bright=True), gain=.065, pan=.43)

    offsets = [sum(_DURATIONS[:i]) for i in range(len(_DURATIONS))]
    for line in lines:
        offset = offsets[line['shot'] - 1]
        start, end = line['start'] + offset, line['end'] + offset
        for i in range(round((start - .20) * _RATE), round((end + .28) * _RATE)):
            t = i / _RATE
            gain = 1. - .46 * min(1., (t - start + .20) / .20, (end + .28 - t) / .28)
            bed.left[i] *= gain
            bed.right[i] *= gain
    for i in range(len(bed.left) - _RATE // 2, len(bed.left)):
        gain = (len(bed.left) - i - 1) / (_RATE / 2)
        bed.left[i] *= gain
        bed.right[i] *= gain
    return bed.pcm()


# Shot-local placements; each hit remains editable. Pan follows the blocking.
# name, local seconds, color, duration, gain, pan
_FOLEY = (
    (*((f'walk-{i}', f/_FPS, 'shoe', .23, .22 + .024 * (i % 2), -.58 + .16 * i)
       for i, f in enumerate((6, 24, 43, 63, 84, 107, 133))),
     ('parcel-sway', 2.65, 'paper', .62, .075, -.26), ('settle-parcel', 5.99, 'paper', .42, .13, .43)),
    (('latch', 39/_FPS, 'tap', .23, .29, .42), ('opening-hinge', 44/_FPS, 'hinge', 1.50, .18, .38),
     ('door-stop', 80/_FPS, 'shoe', .27, .18, .17), ('sleeve-turn', 7.42, 'paper', .32, .13, -.14)),
    (*((f'threshold-{actor}-{f}', f/_FPS, 'shoe', .23, gain, pan)
       for actor, f, gain, pan in (('pip', 4, .19, -.54), ('vela', 16, .15, .24),
                                   ('pip', 24, .27, -.33), ('vela', 38, .23, .35),
                                   ('pip', 42, .23, -.21), ('vela', 61, .19, .48))),
     ('parcel-grip', 2.95, 'paper', .44, .12, -.18), ('gesture-sleeve', 5.65, 'paper', .32, .085, .37)),
    (('handoff-grip', 40/_FPS, 'paper', .52, .19, -.06), ('handoff-receive', 82/_FPS, 'paper', .22, .15, .21),
     ('box-on-bench', 157/_FPS, 'shoe', .30, .31, .14), ('flap-peel', 203/_FPS, 'paper', .83, .25, .09),
     ('flap-lift', 225/_FPS, 'paper', .43, .22, .14), ('box-tap', 232/_FPS, 'tap', .20, .17, .18),
     ('duck-1', 240/_FPS, 'duck', .34, .32, .15), ('duck-2', 248/_FPS, 'duck', .26, .27, .20),
     ('duck-3', 259/_FPS, 'duck', .32, .29, .14)),
    (('duck-rebound', .73, 'duck', .32, .26, .16), ('parcel-crinkle', 1.26, 'paper', .42, .15, .08),
     ('oro-sleeve', 109/_FPS, 'paper', .28, .13, .19), ('pip-shirt', 202/_FPS, 'paper', .38, .12, -.32)),
    (('canal-walk', 1.25, 'shoe', .25, .17, -.24),
     # The picture retimes each run cycle to 1.2 s, with two heel strikes per cycle.
     *((f'run-{i:02}', 2.5 + i * .6, 'shoe', .23, .34 - .018 * i, -.21 + .105 * i)
       for i in range(10))),
)


def _hit(color, duration, seed):
    rng = Random(seed)
    low = 0.
    for i in range(round(duration * _RATE)):
        t = i / _RATE
        noise = rng.uniform(-1., 1.)
        low += .08 * (noise - low)
        if color == 'shoe':
            body = sin(tau * (81 * t + 1.4 * (1 - exp(-42 * t)))) * exp(-26 * t)
            heel = abs(t - .048)
            value = .6 * body + (.31 * noise + .68 * low) * (exp(-42 * t) + exp(-75 * heel) * .47)
        elif color == 'tap':
            value = (.45 * sin(tau * 784 * t) + .22 * sin(tau * 1470 * t) + .32 * noise) * exp(-37 * t)
            value += .35 * low * exp(-85 * abs(t - .063))
        elif color == 'hinge':
            bend = tau * (135 * t + 120 * t * t) + 2.4 * sin(tau * 6.7 * t)
            value = (.34 * sin(bend) + .17 * sin(2.9 * bend) + .25 * low) * sin(pi * t / duration)
        elif color == 'duck':
            bend = tau * (346 * t - 87 * t * t) + .8 * sin(tau * 18 * t)
            value = (sin(bend) + .68 * sin(2 * bend) + .40 * sin(5 * bend) + .12 * low) * .43
            value *= sin(pi * t / duration) ** .46 * (1. - .44 * t / duration)
        else:  # Cardboard friction, clustered creases and flap flex.
            crinkle = .22 + .78 * (.5 + .5 * sin(tau * (22 * t + 18 * t * t))) ** 3
            value = crinkle * (.77 * (noise - low) + .58 * low) * sin(pi * t / duration)
        yield value * _fade(t, duration, .006)


def _room(duration, shot):
    rng = Random(780 + shot)
    stereo = _Stereo(duration * _RATE)
    for pan in (-.72, .69):
        low = 0.

        def texture():
            nonlocal low
            for i in range(duration * _RATE):
                t = i / _RATE
                low += (.007 if shot in (1, 2, 6) else .045) * (rng.uniform(-1., 1.) - low)
                hum = 0. if shot in (1, 2, 6) else .025 * sin(tau * (74 if pan < 0 else 76) * t)
                yield (low + hum) * _fade(t, duration, .12)

        stereo.add(0., texture(), gain=.035, pan=pan)
    return stereo.pcm()


def _preflight(root, projects):
    with _directory(root) as directory:
        sequence = json.loads(_read_file(directory, 'sequence.json'))
    placements = [(row['project'], row['in_frame'], row['out_frame'], 'transition' in row)
                  for row in sequence['shots']]
    expected = [(path.name, 0, seconds * _FPS, False) for path, seconds in zip(projects, _DURATIONS)]
    if sequence['fps'] != _FPS or placements != expected:
        raise ValueError('parcel soundtrack requires the six untrimmed 24 fps hard-cut shots')
    for project in (root, *projects):
        with _directory(project) as directory:
            if project != root:
                _read_file(directory, 'graph.json')
            if os.path.lexists(project / 'audio.json'):
                raise FileExistsError(project / 'audio.json')


def _save_local(project, timeline, bundle):
    # The public graph audio writer copies to a fresh project. Here the graph
    # is already published, so use the same SDK media validation and the
    # sequence writer's exclusive media install, then publish only the sidecar.
    with _directory(project) as directory, TemporaryDirectory(prefix='.parcel-audio-', dir=project) as scratch:
        stage = Path(scratch)
        _stage_audio(stage, bundle, timeline, {})
        _install_media(stage, project)
        os.link(stage / 'audio.json', 'audio.json', dst_dir_fd=directory)


def write_sound(root: Path) -> list[dict]:
    """Add portable local and global audio to the fresh saved parcel sequence."""
    root = Path(root).absolute()
    projects = [root / f'shot{shot:02}' for shot in range(1, 7)]
    _preflight(root, projects)
    voices = _installed_voices()
    lines = []
    timelines = [AudioTimeline() for _ in projects]
    for timeline in timelines:
        for track in ('ambience', 'effects', 'voice'):
            timeline.add_track(track, track)
    with TemporaryDirectory(prefix='parcel-synthesis-') as scratch:
        bundle = Path(scratch)
        (bundle / 'audio-assets').mkdir()
        for shot, actor, start, limit, text in _LINES:
            id = f'line-{shot:02}-{actor}'
            pcm = _speech(bundle, id, text, voices[actor])
            asset = _asset(bundle, id, pcm)
            end = start + asset.sample_frames / _RATE
            if end > limit:
                raise ValueError(f'{id}: recorded line ends at {end:.3f}s, past its {limit:.3f}s slot')
            _clip(timelines[shot - 1], asset, 'voice', start)
            lines.append(dict(shot=shot, actor=actor, text=text, start=start, end=end,
                              envelope=_mouth(pcm, round(start * _RATE), _DURATIONS[shot - 1])))
        for shot, (timeline, duration, hits) in enumerate(zip(timelines, _DURATIONS, _FOLEY), 1):
            _clip(timeline, _asset(bundle, f'room-{shot:02}', _room(duration, shot)), 'ambience', 0.)
            for i, (id, start, color, length, gain, pan) in enumerate(hits):
                sound = _Stereo(round(length * _RATE))
                sound.add(0., _hit(color, length, 1000 * shot + i), gain=gain, pan=pan)
                _clip(timeline, _asset(bundle, id, sound.pcm()), 'effects', start)
        score = AudioTimeline()
        score.add_track('score', 'music')
        piece = _asset(bundle, 'parcel-plucks', _score(lines))
        _clip(score, piece, 'score', 0.)
        for project, timeline in zip(projects, timelines):
            _save_local(project, timeline, bundle)
        save_global_audio(root, score, prepared_from={piece.id: bundle})
    return lines
