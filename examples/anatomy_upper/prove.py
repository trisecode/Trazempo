"""Verify S7 upper-body takes with cached Rust code and the headless renderer.

From the repository root:
    PYTHONPATH=sdk/python:examples python3 -B examples/anatomy_upper/prove.py
    PYTHONPATH=sdk/python:examples python3 -B examples/anatomy_upper/prove.py --publish

The first command samples native graphs in private scratch only. The second
also checks and saves the project, previews, contact sheet and detail frames
under the fixed target/v061/upper directory. Existing takes are never replaced.
"""

import argparse
from fractions import Fraction
import hashlib
import json
import mmap
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from anatomy_upper import FPS, FRAMES, HEIGHT, WIDTH, build

ROOT = Path(__file__).resolve().parents[2]
VALIDATOR = ROOT / 'target/debug/examples/validate_graph'
RENDERER = ROOT / 'apps/viewer/target/debug/graph-frames'
CACHE = ROOT / 'target/debug/build'
RLIB = CACHE / 'trazempo-pose/c695bc6cd2874c3e/out/libtrazempo_pose-c695bc6cd2874c3e.rlib'
SHEETS = {
    'punch': (0, 16, 24, 30, 33, 35, 38, 42, 62),
    'hammer': (0, 22, 34, 46, 54, 57, 59, 68, 94),
}
CROPS = {
    'punch': {
        'chamber': (24, (320, 286, 242, 114)),
        'extension': (35, (406, 248, 354, 117)),
        'guard': (62, (272, 288, 324, 112)),
    },
    'hammer': {
        'high-grip': (46, (376, 344, 256, 14)),
        'strike': (57, (390, 298, 376, 232)),
        'rebound': (59, (390, 298, 376, 210)),
    },
}


def run(*command, timeout=30, **kwargs):
    return subprocess.run(command, cwd=ROOT, check=True, timeout=timeout, **kwargs)


def compile_probe(work, rlib):
    dependency_dirs = [directory for directory in sorted(CACHE.glob('*/*/out'))
                       if any(directory.glob('*.rlib')) or any(directory.glob('*.dylib'))
                       or any(directory.glob('*.so'))]
    probe = work / 'probe'
    run('rustc', '--edition=2024', '-C', 'opt-level=1',
        *(f'-Ldependency={directory}' for directory in dependency_dirs),
        '--extern', f'trazempo_pose={rlib.resolve(strict=True)}',
        'examples/anatomy_upper/probe.rs', '-o', probe, timeout=50)
    print('cached rustc probe: exit 0', flush=True)
    return probe


def samples(probe, graph, name):
    result = run(probe, name, graph, capture_output=True, text=True, timeout=50)
    rows = {}
    for line in result.stdout.splitlines():
        key, value = line.split('=', 1)
        rows[key] = float(value) if '.' in value else int(value) if value.isdecimal() else value
    return rows


def grid(movie, count):
    result = run('ffprobe', '-v', 'error', '-select_streams', 'v:0', '-show_frames',
                 '-show_entries', 'stream=codec_name,width,height,pix_fmt,avg_frame_rate,time_base:'
                 'frame=best_effort_timestamp', '-of', 'json', movie, capture_output=True, text=True)
    info = json.loads(result.stdout)
    stream, = info['streams']
    stamps = [int(f['best_effort_timestamp']) * Fraction(stream['time_base']) for f in info['frames']]
    assert stamps == [Fraction(frame, FPS) for frame in range(count)], movie
    assert (stream['codec_name'], stream['pix_fmt'], stream['width'], stream['height']) == (
        'h264', 'yuv420p', WIDTH, HEIGHT), movie
    assert Fraction(stream['avg_frame_rate']) == FPS, movie
    return dict(frames=count, last_pts=str(stamps[-1]), **stream)


def check_raw(raw, count):
    stride = WIDTH*4
    size = stride*HEIGHT
    assert raw.stat().st_size == size*count
    with raw.open('rb') as source, mmap.mmap(source.fileno(), 0, access=mmap.ACCESS_READ) as rgba:
        for start in range(0, size*count, size):
            pixel = rgba[start:start+4]
            assert pixel[3] == 255
            for row in range(HEIGHT):
                line = start + row*stride
                if row < 12 or row >= HEIGHT-12:
                    assert rgba[line:line+stride] == pixel*WIDTH, (start//size, row)
                else:
                    assert rgba[line:line+48] == rgba[line+stride-48:line+stride] == pixel*12, (start//size, row)
    return size


def render(work, take, name):
    raw = work / f'{name}.rgba'
    with raw.open('xb') as video:
        run(RENDERER, take / 'project', stdout=video, timeout=120)
    count = FRAMES[name]
    size = check_raw(raw, count)
    print(f'{name} graph-frames: exit 0, {count} unclipped RGBA frames', flush=True)
    ffmpeg = ('ffmpeg', '-v', 'error', '-nostdin', '-n', '-f', 'rawvideo', '-pixel_format', 'rgba',
              '-video_size', f'{WIDTH}x{HEIGHT}', '-framerate')
    media = {}
    for label, input_rate, expected in (('normal', FPS, count), ('slow', FPS//2, count*2)):
        movie = take / f'{label}.mp4'
        run(*ffmpeg, str(input_rate), '-i', raw, '-vf', f'fps={FPS}', '-an', '-c:v', 'libx264',
            '-threads', '4', '-crf', '16', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', movie,
            timeout=60)
        media[label] = grid(movie, expected)
    select = '+'.join(f'eq(n,{f})' for f in SHEETS[name])
    run(*ffmpeg, str(FPS), '-i', raw, '-vf', f"select='{select}',scale=400:300,tile=3x3:padding=3:margin=3",
        '-frames:v', '1', '-update', '1', take / 'contact-sheet.png', timeout=45)
    details = {}
    with raw.open('rb') as video:
        for label, (frame, rect) in CROPS[name].items():
            file = f'{label}-f{frame:03}.png'
            video.seek(frame*size)
            exposure = video.read(size)
            assert len(exposure) == size
            run(*ffmpeg, str(FPS), '-i', 'pipe:0', '-vf', 'crop=' + ':'.join(map(str, rect)),
                '-frames:v', '1', '-update', '1', take / file, input=exposure)
            details[file] = dict(frame=frame, rect_whxy=rect)
    print(f'{name} FFmpeg/ffprobe: exit 0, {count}/{count*2} exact 24 Hz timestamps, 9 sheet panels, '
          f'{len(details)} native-resolution crops', flush=True)
    return dict(media=media, sheet_frames=SHEETS[name], details=details)


def verify_take(work, bundle, name, probe, *, media):
    take = bundle / name
    take.mkdir()
    project = build(name).save(take / 'project', validator=VALIDATOR)
    graph = project / 'graph.json'
    report = samples(probe, graph, name)
    report['graph_sha256'] = hashlib.sha256(graph.read_bytes()).hexdigest()
    report['subframes_per_frame'] = 16
    print(f'{name} native probe: exit 0\n{json.dumps(report, indent=2)}', flush=True)
    if media:
        report.update(render(work, take, name))
        (take / 'metrics.json').write_text(json.dumps(report, indent=2) + '\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n', 1)[0])
    parser.add_argument('--rlib', type=Path, default=RLIB, help='matching cached pose rlib')
    parser.add_argument('--publish', action='store_true', help='save verified artifacts in target/v061/upper')
    args = parser.parse_args()
    destination = ROOT / 'target/v061/upper'
    if args.publish and (destination.exists() or destination.is_symlink()):
        parser.error('upper proof destination already exists')
    os.umask(0o077)
    with TemporaryDirectory(prefix='upper-proof-') as scratch:
        work = Path(scratch)
        bundle = work / 'upper'
        bundle.mkdir()
        probe = compile_probe(work, args.rlib)
        for name in FRAMES:
            verify_take(work, bundle, name, probe, media=args.publish)
        if args.publish:
            shutil.copytree(bundle, destination)
            print(f'Saved {destination.relative_to(ROOT)}', flush=True)


if __name__ == '__main__':
    try:
        main()
    except subprocess.CalledProcessError as error:
        if error.stderr:
            print(error.stderr, end='', flush=True)
        raise
