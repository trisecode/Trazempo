"""Verify the three v0.8.1 effects takes and generate the offline v0.9 sync reference."""

import argparse
import csv
from hashlib import sha256
import json
from math import ceil
import os
from pathlib import Path
from struct import pack
import subprocess

from trazempo.graph import GraphError, SceneGraph, rect

from camera_v08 import choreograph
from cast_v07 import BODIES, build

ROOT = Path(__file__).resolve().parents[1]
EXPORTS = ROOT / 'exports/trazempo-v081'
PRIOR = ROOT / 'target/v081'
AUDIT, MATERIALS = PRIOR / 'contacts', PRIOR / 'materials'
FPS, TAKE_FRAMES, SIZE = 24, 206, (1920, 1080)
SECONDS, RATE, CHANNELS = 180, 48000, 2
STEP, CLICK = RATE // FPS, 240
MARKERS = (('start', 0), ('middle', SECONDS * FPS // 2), ('end', SECONDS * FPS - 1))
EPSILON = 1e-9


def require(condition, message):
    if not condition:
        raise ValueError(message)


def take_cues(motion, *, fps):
    """Mark unsupported-to-supported transitions per foot, plus brake and hand impact."""
    def cue(kind, role, seconds):
        frame = ceil(round(seconds * fps, 9))  # same exposure rule as the camera effects
        return dict(kind=kind, role=role, seconds=seconds, frame=frame)

    cues = []
    for side in ('near', 'far'):
        role = f'leg.{side}.'
        plants = sorted((c for c in motion.contacts if c.role.startswith(role)), key=lambda c: c.start)
        held_until = 0.0  # f0 is pre-existing support, with no preceding exposure
        for contact in plants:
            if contact.start > held_until + EPSILON:
                marks = sorted({c.role.split('.')[-1] for c in plants
                                if abs(c.start - contact.start) <= EPSILON})
                cues.append(cue('touchdown', role + '+'.join(marks), contact.start))
            held_until = max(held_until, contact.end)
    for kind, role in (('brake', 'leg.near.heel'), ('punch', 'arm.near.hand')):
        contact = next(c for c in motion.contacts if (c.action, c.role) == (kind, role))
        cues.append(cue(kind, role, contact.start))
    return sorted(cues, key=lambda c: (c['seconds'], c['kind'], c['role']))


def read_csv(path):
    with path.open(newline='', encoding='utf-8') as stream:
        return list(csv.DictReader(stream))


def supports(body, motion, audit):
    # Validate all stage-space anchors and interval endpoints, not merely onset frames.
    def signature(action, role, x, y, start, end):
        return (action, role, *(round(float(v), 9) for v in (x, y, start, end)))

    plants = [c for c in motion.contacts if c.role.startswith('leg.')]
    actual = [signature(c.action, c.role, *c.point, c.start, c.end) for c in plants]
    prior = [signature(r['action'], f"leg.{r['side']}.{r['mark']}", r['anchor_x'], r['anchor_y'],
                       r['start'], r['end']) for r in audit if (r['body'], r['take']) == (body, 'effects')]
    require(len(actual) == 36 and sorted(actual) == sorted(prior), f'{body}: support audit differs')
    return [dict(action=c.action, role=c.role, anchor=c.point, start=c.start, end=c.end) for c in plants]


def write_fixture(output, *, validator):
    """Write the editable visual plate and its separate PCM reference into a fresh bundle."""
    canvas = (64, 36)
    scene = SceneGraph(*canvas, duration=SECONDS, fps=FPS)
    scene.shape('black', rect((0, 0), canvas, fill=(0, 0, 0, 255)))
    for label, frame in MARKERS:
        node = scene.shape(f'flash-{label}', rect((0, 0), canvas, fill=(255, 255, 255, 255)), order=1)
        keys = [(0, 0, 'hold')] if frame else []
        keys += [(frame / FPS, 1, 'hold'), ((frame + 1) / FPS, 0, 'hold')]
        scene.set_keyframes(node, 'opacity', keys)
    project = output / 'flash-project'
    scene.save(project, validator=validator)

    def click_value(i):
        return max(1, 1024 * (CLICK - i) // CLICK) * (-1 if i // 12 % 2 else 1)

    wav = output / 'clicks.wav'
    pulse = b''.join(pack('<hh', click_value(i), click_value(i)) for i in range(CLICK))
    block = CHANNELS * 2  # one stereo PCM16 sample frame
    byte_rate = RATE * block
    data_size = SECONDS * byte_rate
    silence = bytes(byte_rate)
    # Write canonical RIFF/PCM directly: the sibling examples/wave.py shadows stdlib wave.
    with wav.open('xb') as audio:
        audio.write(pack('<4sI4s4sIHHIIHH4sI', b'RIFF', 36 + data_size, b'WAVE', b'fmt ', 16,
                         1, CHANNELS, RATE, byte_rate, block, 16, b'data', data_size))
        cursor = 0
        for stop in [*(frame * STEP for _, frame in MARKERS), SECONDS * RATE]:
            seconds, remainder = divmod(stop - cursor, RATE)
            for _ in range(seconds):
                audio.write(silence)
            audio.write(silence[:remainder * block])
            if stop < SECONDS * RATE:
                audio.write(pulse)
            cursor = stop + CLICK
    return dict(project='flash-project', audio=wav.name, canvas=canvas, fps=FPS,
                duration_seconds=SECONDS, sample_rate=RATE, channels=CHANNELS, sample_format='pcm_s16le',
                click_samples=CLICK, markers=[dict(label=label, frame=frame, sample=frame * STEP)
                                              for label, frame in MARKERS],
                sha256={'flash-project/graph.json': digest(project / 'graph.json'), wav.name: digest(wav)})


def digest(path):
    hashed = sha256()
    with path.open('rb') as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b''):
            hashed.update(block)
    return hashed.hexdigest()


def reference_hashes(path, body):
    rows = [(int(r['frame']), r['rgba_sha256']) for r in read_csv(path)
            if (r['body'], r['take']) == (body, 'effects')]
    require([frame for frame, _ in sorted(rows)] == list(range(TAKE_FRAMES)),
            f'{body}: incomplete frame lock in {path}')
    return [value for _, value in sorted(rows)]


def lock_take(body, *, validator, renderer, metrics):
    project = EXPORTS / body / 'effects/project'
    graph = project / 'graph.json'
    original = graph.read_bytes()
    graph_hash = sha256(original).hexdigest()
    metadata = json.loads(original)
    require((metadata['duration'], metadata['fps'], metadata['canvas']) ==
            (TAKE_FRAMES / FPS, FPS, dict(width=SIZE[0], height=SIZE[1])), f'{body}: wrong take clock or canvas')
    require(graph_hash == metrics['graph_sha256']
            and original == (MATERIALS / body / 'effects/project/graph.json').read_bytes()
            and not (project / 'graph-edits.json').exists(), f'{body}: original graph differs')
    frames = reference_hashes(AUDIT / 'raster-hashes.csv', body)
    require(frames == reference_hashes(MATERIALS / 'raster-hashes.csv', body),
            f'{body}: prior exposure references disagree')
    subprocess.run([validator, project], check=True)
    stream_hash = sha256()
    frame_bytes = SIZE[0] * SIZE[1] * 4
    with subprocess.Popen([renderer, project], stdout=subprocess.PIPE) as proc:
        for frame, expected in enumerate(frames):
            pixels = proc.stdout.read(frame_bytes)
            require(len(pixels) == frame_bytes and sha256(pixels).hexdigest() == expected,
                    f'{body}: native RGBA differs at f{frame:03}')
            stream_hash.update(pixels)
        require(not proc.stdout.read(1), f'{body}: extra native RGBA after f{TAKE_FRAMES-1}')
        require(proc.wait() == 0, f'{body}: graph-frames exited {proc.returncode}')
    require(stream_hash.hexdigest() == metrics['rgba_sha256'], f'{body}: full native stream differs')
    return dict(graph=str(graph.relative_to(ROOT)), graph_sha256=graph_hash, frames=len(frames),
                rgba_sha256=stream_hash.hexdigest())


def generate(output, *, validator, renderer):
    if output.exists() or output.is_symlink():
        raise FileExistsError(f'output directory already exists: {output}')
    output = output.resolve()
    for protected in (ROOT / 'exports', ROOT / 'target/v08', PRIOR):
        require(not any(parent.exists() and parent.samefile(protected) for parent in output.parents),
                'output must be outside prior exports and references')
    audit_path, metrics_path = AUDIT / 'intervals.csv', EXPORTS / 'metrics.json'
    inputs = (audit_path, metrics_path, AUDIT / 'raster-hashes.csv', MATERIALS / 'raster-hashes.csv')
    manifest = {str(path.relative_to(ROOT)): digest(path) for path in inputs}
    audit = read_csv(audit_path)
    metrics = json.loads(metrics_path.read_bytes())['bodies']
    takes = {}
    for body in BODIES:
        scene, result, _ = build(body)
        motion = result.motion
        take = lock_take(body, validator=validator, renderer=renderer, metrics=metrics[body]['sources']['effects'])
        cues = take_cues(motion, fps=FPS)
        camera = choreograph(motion, fps=FPS, viewport=(scene.width, scene.height))
        require((camera.dust.start, camera.shake.start, camera.cut) == (108, 185, 179)
                and {c['kind']: c['frame'] for c in cues if c['kind'] != 'touchdown'} == {'brake': 108, 'punch': 185},
                f'{body}: brake, punch or camera cut timing changed')
        takes[body] = dict(take, cues=cues, camera_cut_frame=camera.cut,
                           support_intervals=supports(body, motion, audit))
    locks = manifest | {t['graph']: t['graph_sha256'] for t in takes.values()}
    require(all(digest(ROOT / path) == expected for path, expected in locks.items()), 'read-only inputs changed')

    output.mkdir(mode=0o700, exist_ok=False)
    fixture = write_fixture(output, validator=validator)
    table = dict(version=1, take_fps=FPS, take_canvas=SIZE, prior_manifests_sha256=manifest,
                 takes=takes, sync_fixture=fixture)
    (output / 'cues-and-locks.json').write_text(json.dumps(table, indent=2) + '\n', encoding='utf-8')
    return table


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, help='fresh bundle directory in an existing parent (not an export)')
    parser.add_argument('--validator', type=Path, default=os.environ.get('TRAZEMPO_GRAPH'),
                        help='cached validate_graph executable (default: TRAZEMPO_GRAPH)')
    parser.add_argument('--renderer', type=Path, default=os.environ.get('TRAZEMPO_GRAPH_FRAMES'),
                        help='cached graph-frames executable (default: TRAZEMPO_GRAPH_FRAMES)')
    args = parser.parse_args()
    if args.validator is None or args.renderer is None:
        parser.error('provide --validator and --renderer, or source target/v08/env.sh')
    try:
        table = generate(args.output, validator=args.validator.resolve(), renderer=args.renderer.resolve())
    except (GraphError, OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f'error: {error}\n')
    print(f"Verified {sum(t['frames'] for t in table['takes'].values())} native RGBA exposures; "
          f'wrote flash-project, clicks.wav and cues-and-locks.json to {args.output}.')


if __name__ == '__main__':
    main()
