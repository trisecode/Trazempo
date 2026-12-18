"""Validate, sample and optionally render S7 lower studies; no Cargo or GUI.

From the repo root: PYTHONPATH=sdk/python:examples python3 -B
  examples/anatomy_lower/prove.py [--output target/v061/lower]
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

from anatomy_lower import FPS, FRAMES, HEIGHT, SQUAT_HEELS, STEPS, WIDTH, build

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / 'target/debug/build'
RLIB = CACHE / 'trazempo-pose/c695bc6cd2874c3e/out/libtrazempo_pose-c695bc6cd2874c3e.rlib'
VALIDATOR = ROOT / 'target/debug/examples/validate_graph'
RENDER = ROOT / 'apps/viewer/target/debug/graph-frames'
STILLS = {'walk': (0, 12, 23, 60, 91, 102, 104, 119),
          'squat': (0, 23, 42, 56, 65, 81, 99, 119)}


def run(*args, timeout=45, **kwargs):
    print('+', subprocess.list2cmdline(list(map(str, args))), flush=True)
    return subprocess.run(args, cwd=ROOT, check=True, timeout=timeout, **kwargs)


def native(work, rlib):
    deps = [f'-Ldependency={p}' for p in sorted(CACHE.glob('*/*/out'))
            if any(p.glob('*.rlib')) or any(p.glob('*.dylib')) or any(p.glob('*.so'))]
    exe = work / 'probe'
    run('rustc', '--edition=2024', '-C', 'opt-level=1', *deps, '--extern', f'trazempo_pose={rlib}',
        ROOT / 'examples/anatomy_lower/probe.rs', '-o', exe, timeout=60)
    return exe


def verify_video(path, count):
    result = run('ffprobe', '-v', 'error', '-select_streams', 'v:0', '-show_frames',
                 '-show_entries', 'stream=codec_name,width,height,avg_frame_rate,time_base:frame=best_effort_timestamp',
                 '-of', 'json', path, capture_output=True, text=True)
    result = json.loads(result.stdout)
    stream, = result['streams']
    pts = [int(f['best_effort_timestamp']) * Fraction(stream['time_base']) for f in result['frames']]
    assert pts == [Fraction(f, FPS) for f in range(count)], (path, len(pts), count)
    assert (stream['codec_name'], stream['width'], stream['height'], stream['avg_frame_rate']) == (
        'h264', WIDTH, HEIGHT, '24/1'), stream
    return f'{path.name}: {count} frames, {WIDTH}x{HEIGHT} @ {FPS} fps; exact frame PTS grid'


def render(work, name):
    raw, count = work / 'frames.rgba', FRAMES[name]
    with raw.open('xb') as rgba:
        run(RENDER, work / 'project', stdout=rgba, timeout=120)
    assert raw.stat().st_size == WIDTH * HEIGHT * 4 * count, 'graph-frames produced a wrong frame count'

    def input_at(fps):
        return ('ffmpeg', '-loglevel', 'error', '-nostdin', '-n', '-filter_threads', '2',
                '-f', 'rawvideo', '-pixel_format', 'rgba', '-video_size', f'{WIDTH}x{HEIGHT}',
                '-framerate', str(fps), '-i', raw)

    report = []
    for factor, filename in ((1, 'study.mp4'), (2, 'half-speed.mp4')):
        output = work / filename
        run(*input_at(FPS//factor), '-vf', f'fps={FPS}', '-an', '-c:v', 'libx264', '-threads', '4',
            '-crf', '16', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', output, timeout=75)
        report.append(verify_video(output, count * factor))
    sheet = work / 'contact-sheet.png'
    select = '+'.join(f'eq(n,{f})' for f in STILLS[name])
    run(*input_at(FPS), '-vf', f"select='{select}',scale=384:288,tile=4x2", '-frames:v', '1',
        '-threads', '1', '-update', '1', sheet)
    result = run('ffprobe', '-v', 'error', '-select_streams', 'v:0', '-show_entries',
                 'stream=width,height', '-of', 'csv=p=0', sheet, capture_output=True, text=True)
    assert result.stdout.strip() == '1536,576', result.stdout
    report.append(f'{sheet.name}: 1536x576, row-major source frames {STILLS[name]}')
    return report


def prove(work, name, exe, render_media):
    work.mkdir()
    project = build(name).save(work / 'project', validator=VALIDATOR)
    run(VALIDATOR, project)
    contacts = work / 'contacts.tsv'
    if name == 'walk':
        rows = ((i % 2, s.strike, s.flat, s.roll, s.off, s.heel) for i, s in enumerate(STEPS))
    else:
        rows = ((i, 0, 0, FRAMES[name], FRAMES[name], x) for i, x in enumerate(SQUAT_HEELS))
    contacts.write_text(''.join('\t'.join(map(str, p))+'\n' for p in rows))
    report = run(exe, name, project, contacts, stdout=subprocess.PIPE, text=True, timeout=120).stdout
    report += f"graph.json SHA-256: {hashlib.sha256((project / 'graph.json').read_bytes()).hexdigest()}\n"
    if render_media:
        report += '\n'.join(render(work, name)) + '\n'
    print(report, end='')
    (work / 'metrics.txt').write_text(report)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--rlib', type=Path, default=RLIB, help='prebuilt matching trazempo_pose rlib')
    parser.add_argument('--output', type=Path, help='new directory for both validated studies and media')
    args = parser.parse_args()
    if args.output and (args.output.exists() or args.output.is_symlink()):
        parser.error('--output must not already exist')
    os.umask(0o077)
    with TemporaryDirectory(prefix='anatomy-lower-proof-') as scratch:
        work = Path(scratch)
        exe = native(work, args.rlib.resolve(strict=True))
        for name in FRAMES:
            prove(work / name, name, exe, args.output is not None)
        if args.output:
            args.output.mkdir()
            for name in FRAMES:
                out = args.output / name
                shutil.copytree(work / name / 'project', out / 'project')
                for file in ('metrics.txt', 'contact-sheet.png', 'study.mp4', 'half-speed.mp4'):
                    shutil.copyfile(work / name / file, out / file)


if __name__ == '__main__':
    main()
