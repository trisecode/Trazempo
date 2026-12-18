"""Validate, sample and render the courier studies using cached, headless native tools."""

import argparse
import math
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from character_motion import FLOOR, FPS, STUDIES, build

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / 'target/debug/build'
VALIDATOR = ROOT / 'target/debug/examples/validate_graph'
FRAMES = ROOT / 'apps/viewer/target/debug/graph-frames'
EVIDENCE = ROOT / 'target/v07/motion'
PROBE = Path(__file__).with_name('probe.rs')
ACTIONS = ('walk', 'run', 'brake', 'squat', 'rise', 'punch', 'recover')
SIDES = ('near', 'far')
LIMBS = tuple(f'{kind}.{side}.target' for kind in ('arm', 'leg') for side in SIDES)
NODES = ('hip', 'torso', 'head') + tuple(role for side in SIDES for role in (
    f'arm.{side}.shoulder', f'arm.{side}.elbow', f'arm.{side}.hand', f'arm.{side}.palm',
    f'leg.{side}.root', f'leg.{side}.knee', f'leg.{side}.boot', f'leg.{side}.heel', f'leg.{side}.toe',
))


def run(*args, allow_failure=False):
    proc = subprocess.run(args, cwd=ROOT, capture_output=True, timeout=90)
    if not allow_failure and (proc.returncode or proc.stderr):
        raise RuntimeError(f'{args[0]}: exit {proc.returncode}\n{proc.stderr.decode(errors="replace")}')
    return proc


def compile_probe(probe, rlib):
    if rlib is None:
        candidates = list((CACHE/'trazempo-pose').glob('*/out/libtrazempo_pose-*.rlib'))
        if not candidates:
            raise FileNotFoundError('no cached trazempo_pose library; supply --rlib')
        rlib = max(candidates, key=lambda path: (path.stat().st_mtime_ns, path))
    rlib = rlib.resolve(strict=True)
    deps = sorted({rlib.parent, *(p for p in CACHE.glob('*/*/out') if
                   any(p.glob('*.rlib')) or any(p.glob('*.dylib')) or any(p.glob('*.so')))})
    run('rustc', '--edition=2024', *(f'-Ldependency={p}' for p in deps), '--extern',
        f'trazempo_pose={rlib}', PROBE, '-o', probe)
    return f'cached rustc probe compilation: exit 0 ({rlib.parent.name}/{rlib.name})'


def phase_events(motion, a, b):
    def inside(start, end):
        return start >= a - 1e-9 and end <= b + 1e-9

    contacts = [c for c in motion.contacts if inside(c.start, c.end)]
    if not contacts:
        raise RuntimeError('empty score segment')
    x = contacts[0].point[0]

    def phase(t):
        return round((t-a)/(b-a), 9)

    return (
        [(c.role, phase(c.start), phase(c.end), round(c.point[0]-x, 7), c.point[1]) for c in contacts],
        [(phase(lo), phase(hi)) for lo, hi in motion.flights if inside(lo, hi)],
    )


def write_manifest(path, motion, actor, reference, study):
    rows = [('scene', motion.score.duration, FLOOR)]
    compared = 0
    for action, phase in zip(ACTIONS, (.36, .86, .42, .94, .88, .9, .93)):
        a, b = motion.score.span(action)
        rows.append(('span', action, a, b))
        beat = next(beat for beat in motion.score.beats if beat.action == action)
        if a:
            rows.append(('join', action, a))
        if action in ('walk', 'run'):
            for i in range(1, beat.cycles*2):
                rows.append(('join', f'{action}-step-{i+1}', a+i*beat.seconds/2))
        rows.append(('panel', action, round(FPS*(a+phase*beat.seconds))))
        if action == 'walk':
            rows.append(('panel', 'walk-last', round(FPS*(b-(1-phase)*beat.seconds))))
        if action == 'run':
            rows.append(('panel', 'run-stance', round(FPS*(a+.16*beat.seconds))))
        if study != 'default':
            ref_a, ref_b = reference.score.span(action)
            for i in range(beat.cycles):
                start, end = a+i*beat.seconds, b if i+1 == beat.cycles else a+(i+1)*beat.seconds
                if phase_events(motion, start, end) != phase_events(reference, ref_a, ref_b):
                    raise RuntimeError(f'{study}: {action} cycle {i+1}: contact or flight phases changed')
                rows.append(('compare', f'{action}-{i+1}', start, end, ref_a, ref_b))
                compared += 1
    for i, (a, b) in enumerate(motion.flights, 1):
        rows.append(('flight', a, b))
        rows.append(('panel', f'flight-{i}', round(FPS*(a+b)/2)))
    for role in LIMBS:
        rows.append(('limb', role, actor.node_id(role)))
    for role in NODES:
        rows.append(('node', role, actor.node_id(role)))
    for c in motion.contacts:
        rows.append(('contact', c.action, c.role, actor.node_id(c.role), *c.point, c.start, c.end))
    path.write_text(''.join('\t'.join(map(str, row)) + '\n' for row in rows), encoding='utf-8')
    return compared


def prove(output, rlib):
    if output is not None and output.exists():
        raise FileExistsError(output)
    with TemporaryDirectory(prefix='profile-motion-') as scratch:
        work = Path(scratch)
        probe = work/'probe'
        report = [compile_probe(probe, rlib)]
        print(report[-1], flush=True)
        passed = True
        materials = {}
        for study in STUDIES:
            project, manifest = work/study, work/(study+'.tsv')
            scene, motion, actor = build(study)
            if study == 'default':
                reference = motion
            cli = run(sys.executable, '-B', ROOT/'examples/character_motion.py', project,
                      '--validator', VALIDATOR, '--study', study)
            if cli.stdout != b'Saved graph.json.\n' or run(VALIDATOR, project).stdout:
                raise RuntimeError(f'{study}: unexpected example or validator output')
            if (project/'graph.json').read_text(encoding='utf-8') != scene.to_json():
                raise RuntimeError(f'{study}: CLI graph differs from proof fixture')
            comparisons = write_manifest(manifest, motion, actor, reference, study)
            result = run(probe, project, manifest, work/'default', allow_failure=True)
            panels, metrics = {}, []
            for line in result.stdout.decode().splitlines():
                if line.startswith('panel\t'):
                    _, name, frame, x = line.split('\t')
                    panels[name] = (int(frame), float(x))
                else:
                    metrics.append(line)
            if comparisons:
                metrics.insert(0, f'{comparisons} normalized contact/flight schedules match default')
            if result.stderr:
                metrics.append(result.stderr.decode().rstrip())
            passed &= result.returncode == 0
            count = round(FPS*motion.score.duration)
            if not math.isclose(count, FPS*motion.score.duration, abs_tol=1e-9):
                raise RuntimeError(f'{study}: proof expects frame-aligned studies')
            block = [f'\n{study}: {count} frames, {motion.score.duration:.6f} s; '
                     f'example and validator exit 0, native probe exit {result.returncode}', *metrics]
            report.extend(block)
            print('\n'.join(block), flush=True)
            materials[study] = (project, manifest, count, panels)
        if output is not None:
            from render import render
            render(output, work, materials, report, FRAMES)
    return passed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, nargs='?', help='new evidence directory under target/v07/motion; omit for native checks only')
    parser.add_argument('--rlib', type=Path, help='matching cached trazempo_pose library (default: newest cached)')
    args = parser.parse_args()
    if args.output is not None and not args.output.resolve().is_relative_to(EVIDENCE):
        parser.error('output must be under target/v07/motion')
    sys.exit(0 if prove(args.output, args.rlib) else 1)


if __name__ == '__main__':
    main()
