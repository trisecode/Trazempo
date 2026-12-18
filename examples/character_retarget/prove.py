"""Prove three retargets with cached native tools and render a headless contact sheet."""

import argparse
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path
import re
from shutil import copyfile
import subprocess
import sys
from tempfile import TemporaryDirectory

from character_retarget import BODIES, FPS, HEIGHT, WIDTH, build, study_score
from character_rigs import INK
from trazempo.motions import ACTIONS

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
NATIVE = ROOT/'examples/character_motion'
CACHE = ROOT/'target/debug/build'
VALIDATOR = ROOT/'target/debug/examples/validate_graph'
FRAMES = ROOT/'apps/viewer/target/debug/graph-frames'
EVIDENCE = ROOT/'target/v07/retarget'
CROP_W, CROP_H = 680, 700
OUTLINE = re.compile(re.escape(bytes.fromhex(INK) + b'\xff'))


def run(*args, **kwargs):
    result = subprocess.run(args, cwd=ROOT, capture_output=True, timeout=120, **kwargs)
    if result.returncode or result.stderr:
        raise RuntimeError(f'{args[0]}: exit {result.returncode}\n'
                           f'{result.stdout.decode(errors="replace")}{result.stderr.decode(errors="replace")}')
    return result.stdout


def cached_probes(work, rlib):
    if rlib is None:
        candidates = list((CACHE/'trazempo-pose').glob('*/out/libtrazempo_pose-*.rlib'))
        if not candidates:
            raise FileNotFoundError('no cached trazempo_pose library; supply --rlib')
        rlib = max(candidates, key=lambda path: (path.stat().st_mtime_ns, path))
    rlib = rlib.resolve(strict=True)
    deps = sorted({rlib.parent, *(p for p in CACHE.glob('*/*/out') if
                   any(p.glob('*.rlib')) or any(p.glob('*.dylib')) or any(p.glob('*.so')))})
    for source in (NATIVE/'probe.rs', HERE/'punch.rs'):
        run('rustc', '--edition=2024', *(f'-Ldependency={p}' for p in deps), '--extern',
            f'trazempo_pose={rlib}', source, '-o', work/source.stem)
    return f'cached rustc: T5 contact probe and wrist excursion probe exit 0 ({rlib.parent.parent.name}/{rlib.name})'


def manifest_writer():
    # character_motion.py owns that import name. Reuse its proof's TSV writer by path.
    spec = spec_from_file_location('t5_motion_proof', NATIVE/'prove.py')
    module = module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.write_manifest


def read_panels(stdout):
    metrics, panels = [], {}
    for line in stdout.decode().splitlines():
        if line.startswith('panel\t'):
            _, action, frame, x = line.split('\t')
            panels[action] = (int(frame), float(x))
        else:
            metrics.append(line)
    return metrics, panels


def render_panels(project, panels, count, work):
    raw_path = work/'frames.rgba'
    frame_bytes = WIDTH*HEIGHT*4
    tiles, min_margin = [], CROP_H
    with raw_path.open('w+b') as raw:
        result = subprocess.run((FRAMES, project), stdout=raw, stderr=subprocess.PIPE, timeout=120)
        size = raw.tell()
        if result.returncode or result.stderr or size != count*frame_bytes:
            raise RuntimeError(f'graph-frames exit {result.returncode}, {size}/{count*frame_bytes} bytes\n'
                               f'{result.stderr.decode(errors="replace")}')
        for action in ACTIONS:
            frame, hip_x = panels[action]
            raw.seek(frame*frame_bytes)
            rgba = raw.read(frame_bytes)
            left = min(max(round(hip_x)-CROP_W//2, 0), WIDTH-CROP_W)
            xs, ys = zip(*[((i//4) % WIDTH, (i//4) // WIDTH)
                           for match in OUTLINE.finditer(rgba) if (i := match.start()) % 4 == 0])
            margin = min(min(xs)-left, left+CROP_W-1-max(xs), min(ys), CROP_H-1-max(ys))
            if len(xs) < 100 or margin < 2:
                raise RuntimeError(f'{action} frame {frame}: missing or clipped outline (margin {margin} px)')
            min_margin = min(min_margin, margin)
            tiles.append(b''.join(rgba[i:i+CROP_W*4] for i in
                                  ((y*WIDTH+left)*4 for y in range(CROP_H))))
    if len({sha256(tile).digest() for tile in tiles}) != len(ACTIONS):
        raise RuntimeError(f'{project.name}: repeated action snapshots')
    return tiles, f'graph-frames exit 0: {size:,} RGBA bytes, outline crop margin ≥{min_margin} px'


def prove(output, rlib):
    if output is not None and output.exists():
        raise FileExistsError(output)
    score = study_score()
    count = round(FPS*score.duration)
    writer = manifest_writer()
    with TemporaryDirectory(prefix='profile-retarget-') as scratch:
        work = Path(scratch)
        report = []

        def note(*lines):
            report.extend(lines)
            print('\n'.join(lines), flush=True)

        note(cached_probes(work, rlib), f'One score, {count} frames at {FPS} fps; two walk cycles, 36-frame run.')
        signature, tiles = None, []
        for body in BODIES:
            scene, result, actor = build(body, score)
            motion = result.motion
            if motion.score is not score or result.reused_actions != ACTIONS or result.overrides:
                raise RuntimeError(f'{body}: expected the shared score with no curve overrides')
            timing = (tuple((c.action, c.role, c.start, c.end) for c in motion.contacts), motion.flights)
            if signature is None:
                signature = timing
            if timing != signature:
                raise RuntimeError(f'{body}: retarget changed timing')
            project, manifest = work/body, work/(body+'.tsv')
            cli = run(sys.executable, '-B', ROOT/'examples/character_retarget.py', project,
                      '--body', body, '--validator', VALIDATOR)
            expected = f'Saved graph.json: {body}, 7 reused actions, 0 curve overrides.\n'.encode()
            raw = (project/'graph.json').read_bytes()
            if cli != expected or run(VALIDATOR, project) or raw != scene.to_json().encode():
                raise RuntimeError(f'{body}: validator or example output differs from fixture')
            graph = json.loads(raw)
            if graph['version'] != 3 or len(graph['nodes']) > 4096 or len(raw) > 1024**2:
                raise RuntimeError(f'{body}: graph outside v3 budgets')
            writer(manifest, motion, actor, motion, 'default')
            note(f'\n{body}: CLI and validator exit 0; {len(raw):,} bytes / {len(graph["nodes"])} nodes',
                 f'graph SHA-256 {sha256(raw).hexdigest()}', cli.decode().rstrip())
            metrics, panels = read_panels(run(work/'probe', project, manifest, project))
            note('T5 contact probe exit 0; every interval includes its ends and 63 interior samples.', *metrics)
            note('Wrist excursion probe exit 0.', run(work/'punch', project, manifest).decode().rstrip())
            x = dict(next(keys for role, axis, keys in motion.tracks if (role, axis) == ('hip', 'x')))
            distances = (x[b]-x[a] for a, b in map(score.span, ('walk', 'run')))
            note('Baked hip travel (walk/run): ' + ' / '.join(f'{v:.3f} px' for v in distances))
            if output is not None:
                selected, metric = render_panels(project, panels, count, work)
                tiles.extend(selected)
                note(metric, 'Sheet frames: ' + ', '.join(f'{a}={panels[a][0]}' for a in ACTIONS))
        if output is not None:
            sheet = work/'contacts.png'
            run('ffmpeg', '-nostdin', '-v', 'error', '-n', '-f', 'rawvideo', '-pixel_format', 'rgba',
                '-video_size', f'{CROP_W}x{CROP_H}', '-framerate', str(FPS), '-i', 'pipe:0', '-vf',
                f'scale={CROP_W//2}:{CROP_H//2}:flags=lanczos,'
                f'tile={len(ACTIONS)}x{len(BODIES)}:padding=2:margin=2:color=0x293943',
                '-frames:v', '1', '-update', '1', sheet, input=b''.join(tiles))
            note('\nFFmpeg exit 0; contacts.png rows: ' + ', '.join(BODIES),
                 'Columns: ' + ', '.join(ACTIONS),
                 'One T5 score / seven source actions, 21 action uses, zero curve overrides across three bodies.')
            output.mkdir(parents=True)
            copyfile(sheet, output/sheet.name)
            (output/'metrics.txt').write_text('\n'.join(report) + '\n', encoding='utf-8')
            for body in BODIES:
                (output/body).mkdir()
                copyfile(work/body/'graph.json', output/body/'graph.json')
                copyfile(work/(body+'.tsv'), output/body/'contacts.tsv')
            print(f'Evidence: {output}', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, nargs='?', help='new directory under target/v07/retarget; omit for native checks only')
    parser.add_argument('--rlib', type=Path, help='matching cached trazempo_pose library (default: newest cached)')
    args = parser.parse_args()
    if args.output is not None and not args.output.resolve().is_relative_to(EVIDENCE):
        parser.error('output must be under target/v07/retarget')
    try:
        prove(args.output, args.rlib)
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
        parser.exit(1, f'error: {error}\n')


if __name__ == '__main__':
    main()
