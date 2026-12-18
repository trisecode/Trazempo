"""Save, probe and optionally render the salt duel without a GUI or new build.

    PYTHONPATH=sdk/python:examples python3 -B examples/duel_v061/prove.py
    PYTHONPATH=sdk/python:examples python3 -B examples/duel_v061/prove.py --media

The second form publishes a new target/v061/duel-proof bundle after validation.
"""

import argparse
from fractions import Fraction
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from duel_v061_motion import FPS, FRAMES, HEIGHT, WIDTH, contacts

ROOT = Path(__file__).resolve().parents[2]
VALIDATOR = ROOT / 'target/debug/examples/validate_graph'
RENDER = ROOT / 'apps/viewer/target/debug/graph-frames'
CACHE = ROOT / 'target/debug/build'
RLIB = CACHE / 'trazempo-pose/c695bc6cd2874c3e/out/libtrazempo_pose-c695bc6cd2874c3e.rlib'
OUTPUT = ROOT / 'target/v061/duel-proof'
SHEETS = {
    'contact-sheet': (0, 12, 23, 34, 43, 46, 48, 57, 70, 79, 84, 91,
                      105, 122, 131, 137, 139, 147, 163, 191),
    'action-details': (43, 46, 48, 80, 82, 84, 86, 91, 134, 137, 139, 142),
}


def run(*args, timeout=35, **kwargs):
    return subprocess.run(args, cwd=ROOT, check=True, timeout=timeout, **kwargs)


def native(work, rlib):
    dependencies = [f'-Ldependency={p}' for p in sorted(CACHE.glob('*/*/out'))
                    if any(p.glob('*.rlib')) or any(p.glob('*.dylib')) or any(p.glob('*.so'))]
    binary = work / 'probe'
    run('rustc', '--edition=2024', '-C', 'opt-level=1', *dependencies,
        '--extern', f'trazempo_pose={rlib.resolve(strict=True)}',
        ROOT / 'examples/duel_v061/probe.rs', '-o', binary, timeout=60)
    print('cached rustc probe compilation: exit 0', flush=True)
    return binary


def verify_video(path, count):
    result = run('ffprobe', '-v', 'error', '-select_streams', 'v:0', '-show_frames',
                 '-show_entries', 'stream=codec_name,width,height,pix_fmt,avg_frame_rate,time_base:'
                 'frame=best_effort_timestamp', '-of', 'json', path, capture_output=True, text=True)
    info = json.loads(result.stdout)
    stream, = info['streams']
    pts = [int(f['best_effort_timestamp'])*Fraction(stream['time_base']) for f in info['frames']]
    assert pts == [Fraction(i, FPS) for i in range(count)], (path, len(pts))
    assert (stream['codec_name'], stream['pix_fmt'], stream['width'], stream['height'], stream['avg_frame_rate']) == (
        'h264', 'yuv420p', WIDTH, HEIGHT, '24/1'), stream
    return f'{path.name}: {count} exposures, {WIDTH}x{HEIGHT} H.264 at {FPS}fps, exact PTS grid, last {pts[-1]}'


def media(work, bundle):
    raw = work / 'frames.rgba'
    with raw.open('xb') as file:
        run(RENDER, bundle / 'project', stdout=file, timeout=200)
    size = WIDTH*HEIGHT*4
    assert raw.stat().st_size == size*FRAMES, 'incomplete native render'
    with raw.open('rb') as file:
        digests = [hashlib.sha256(file.read(size)).digest() for _ in range(FRAMES)]
    assert len(set(digests)) == FRAMES, 'a raster exposure repeats'
    report = [f'graph-frames: exit 0, {FRAMES} distinct full RGBA exposures']

    def decode(rate):
        return ('ffmpeg', '-v', 'error', '-nostdin', '-n', '-filter_threads', '2', '-f', 'rawvideo',
                '-pixel_format', 'rgba', '-video_size', f'{WIDTH}x{HEIGHT}', '-framerate', str(rate), '-i', raw)

    for factor, name in ((1, 'duel.mp4'), (2, 'half-speed.mp4')):
        file = bundle / name
        run(*decode(FPS//factor), '-vf', f'fps={FPS}', '-an', '-c:v', 'libx264', '-threads', '4',
            '-crf', '16', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', file, timeout=90)
        report.append(verify_video(file, FRAMES*factor))
    for name, frames in SHEETS.items():
        select = '+'.join(f'eq(n,{f})' for f in frames)
        layout = ('scale=384:216,tile=4x5' if name == 'contact-sheet' else
                  'crop=1176:684:435:244,scale=490:285,tile=3x4')
        run(*decode(FPS), '-vf', f"select='{select}',{layout}:padding=3:margin=3:color=0x30283d",
            '-frames:v', '1', '-threads', '1', '-update', '1', bundle / f'{name}.png', timeout=50)
        report.append(f'{name}.png: source exposures {frames} (row-major)')
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--rlib', type=Path, default=RLIB, help='matching cached trazempo_pose library')
    parser.add_argument('--media', action='store_true', help='publish one new proof bundle under target/v061')
    args = parser.parse_args()
    if args.media and (OUTPUT.exists() or OUTPUT.is_symlink()):
        parser.error(f'{OUTPUT} already exists')
    os.umask(0o077)
    with TemporaryDirectory(prefix='duel-v061-proof-') as directory:
        work = Path(directory)
        bundle = work / 'bundle'
        bundle.mkdir()
        project = bundle / 'project'
        result = run('python3', '-B', 'examples/duel_v061.py', project, '--validator', VALIDATOR,
                     capture_output=True, text=True)
        assert (result.stdout, result.stderr) == ('Saved graph.json.\n', '')
        run(VALIDATOR, project)
        print('CLI and validate_graph: exit 0', flush=True)
        table = bundle / 'contacts.tsv'
        table.write_text(''.join('\t'.join(map(str, row))+'\n' for row in contacts()))
        result = subprocess.run([native(work,args.rlib), project, table], cwd=ROOT,
                                capture_output=True, text=True, timeout=100)
        print(result.stdout, end='', flush=True)
        if result.returncode:
            print(result.stderr, end='', flush=True)
            result.check_returncode()
        graph = (project / 'graph.json').read_bytes()
        report = [result.stdout.rstrip(), f'graph_bytes={len(graph)}',
                  f'graph_sha256={hashlib.sha256(graph).hexdigest()}']
        if args.media:
            report.extend(media(work, bundle))
        print('\n'.join(report[1:]), flush=True)
        if args.media:
            (bundle / 'metrics.txt').write_text('\n'.join(report)+'\n')
            shutil.copytree(bundle, OUTPUT)


if __name__ == '__main__':
    main()
