"""Generate two standalone sources and a cut oracle, without using a sequencer.

    source target/v08/env.sh
    python3 -B -m examples.sequence_reference target/v012/reference
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory, TemporaryFile

from trazempo.audio import AudioTimeline, PreparedAudio
from trazempo.camera import Camera2D
from trazempo.graph import SceneGraph, rect
from .objects_reference import _props, WIDTH, HEIGHT, FPS, FLOOR, rgba

FRAMES = 3 * FPS
SAMPLES = 3 * 48000


def shot(index):
    scene = SceneGraph(WIDTH, HEIGHT, duration=3., fps=FPS)
    scene.shape('backdrop', rect((0, 0), (WIDTH, FLOOR), fill=rgba('cdd4d7')), order=-3)
    _props(scene)
    # Constant four degrees/s around the same hinge, independent of the lens.
    scene.set_keyframes('door', 'rotation', [
        (0., -12. * index, 'linear'), (3., -12. * (index + 1), 'hold')])
    return Camera2D(screen_anchor=[(0, (960, 540), 'hold')],
                    focus=[(0, (380, 765) if index else (960, 540), 'hold')],
                    zoom=[(0, 3 if index else 1, 'hold')]).apply(scene)


def marker(project, sample, value, mixer):
    pcm = bytearray(SAMPLES * 4)
    struct.pack_into('<hh', pcm, sample * 4, value, value)
    wav = struct.pack('<4sI4s4sIHHIIHH4sI', b'RIFF', 36 + len(pcm), b'WAVE',
                      b'fmt ', 16, 1, 2, 48000, 192000, 4, 16, b'data', len(pcm)) + pcm
    digest = sha256(wav).hexdigest()
    assets = project / 'audio-assets'
    assets.mkdir()
    (assets / f'{digest}.wav').write_bytes(wav)
    timeline = AudioTimeline()
    timeline.add_asset(PreparedAudio('pulse', digest, SAMPLES))
    timeline.add_track('fx', 'effects')
    timeline.add_clip('mark', 'fx', 'pulse', frame=0, fps=FPS)
    (project / 'audio.json').write_text(json.dumps(timeline.snapshot()) + '\n')
    mixed = subprocess.run([mixer, project, str(SAMPLES)], stdout=subprocess.PIPE,
                           check=True, timeout=30).stdout
    if mixed != pcm:
        raise ValueError(f'{project.name}: mix differs from the single stereo impulse')


def exposure(project, local, renderer):
    size = WIDTH * HEIGHT * 4
    with TemporaryFile() as data:
        subprocess.run([renderer, project], stdout=data, check=True, timeout=120)
        if data.tell() != size * FRAMES:
            raise ValueError('expected exactly 72 native RGBA exposures')
        data.seek(local * size)
        return data.read(size)


def write_reference(output, *, validator, renderer):
    output = Path(output)
    if output.exists() or output.is_symlink():
        raise FileExistsError(output)
    with TemporaryDirectory(dir=output.parent) as scratch:
        root = Path(scratch) / 'reference'
        root.mkdir()
        shots = []
        for i, (name, local, sample, pulse) in enumerate([
                ('wide', 71, 143999, 12000), ('detail', 0, 0, -12000)]):
            project = root / name
            shot(i).save(project, validator=validator)
            marker(project, sample, pulse, Path(validator).with_name('mix_pcm'))
            frame = i * FRAMES + local
            pixels = exposure(project, local, renderer)
            subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-n', '-f', 'rawvideo',
                            '-pixel_format', 'rgba', '-video_size', '1920x1080', '-i', 'pipe:0',
                            '-frames:v', '1', '-update', '1', root / f'{frame}.png'],
                           input=pixels, check=True, timeout=30)
            shots.append(dict(id=name, frame=frame, local=local, sample=i * SAMPLES + sample,
                              pulse=pulse, hinge=[300, 980], door_degrees=-4 * frame / FPS,
                              rgba_sha256=sha256(pixels).hexdigest()))
        (root / 'boundary.json').write_text(json.dumps({'shots': shots}, indent=2) + '\n')
        root.rename(output)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    write_reference(parser.parse_args().output, validator=os.environ['TRAZEMPO_GRAPH'],
                    renderer=os.environ['TRAZEMPO_GRAPH_FRAMES'])
