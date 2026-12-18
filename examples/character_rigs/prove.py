"""Validate and render the two studies headlessly, then run cached native IK checks."""

import argparse
from hashlib import sha256
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from character_rigs import HEIGHT, WIDTH, build, paint
from trazempo.graph import SceneGraph
from trazempo.rig import ProfileProportions, profile_character

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / 'target/debug/build'
VALIDATOR = ROOT / 'target/debug/examples/validate_graph'
FRAMES = ROOT / 'apps/viewer/target/debug/graph-frames'


def run(*args, data=None):
    print('+', subprocess.list2cmdline(list(map(str, args))), flush=True)
    proc = subprocess.run(args, cwd=ROOT, input=data, capture_output=True, timeout=45)
    if proc.returncode or proc.stderr:
        raise RuntimeError(f'exit {proc.returncode}: {proc.stderr.decode(errors="replace")}')
    return proc.stdout


def stress():
    scene = SceneGraph(WIDTH, HEIGHT, duration=2/24, fps=24)
    p = ProfileProportions()
    for name, stretch in (('human', None), ('elastic', 1.25)):
        actor = profile_character(p, arm_stretch=stretch, paint=paint).instantiate(scene, name)
        for side, factors in (('near', (.02, 1.6)), ('far', (1.15, .65))):
            node = actor.node_id(f'arm.{side}.target')
            scene.set_keyframes(node, 'x', [(i/24, factor*sum(p.arm_lengths), 'hold')
                                            for i, factor in enumerate(factors)])
            scene.set_keyframes(node, 'y', [(0, 0, 'hold')])
        scene.set_leg_targets(actor.node_id('leg.near.target'),
                              [(0, (.14*p.torso_width, 1.20*sum(p.leg_lengths)), 'hold'),
                               (1/24, (.14*p.torso_width, 2), 'hold')])
    return scene


def prove(output, rlib):
    if output.exists():
        raise FileExistsError(output)
    entries = {}
    metrics = []
    with TemporaryDirectory(prefix='profile-rig-') as scratch:
        work = Path(scratch)
        for pose, scene in (('neutral', build()), ('guard', build('guard')), ('stress', stress())):
            project = work / pose
            scene.save(project, validator=VALIDATOR)
            if run(VALIDATOR, project):
                raise ValueError('validator printed unexpected output')
            graph = (project/'graph.json').read_bytes()
            metrics.append(f'{pose}: validator exit 0; {len(graph)} graph bytes; SHA-256 {sha256(graph).hexdigest()}')
            if pose == 'stress':
                continue
            rgba = run(FRAMES, project)
            if len(rgba) != WIDTH*HEIGHT*4:
                raise ValueError(f'{pose}: expected exactly one {WIDTH}x{HEIGHT} RGBA frame, got {len(rgba)} bytes')
            entries[f'{pose}.png'] = run('ffmpeg', '-v', 'error', '-f', 'rawvideo', '-pix_fmt', 'rgba',
                                        '-s', f'{WIDTH}x{HEIGHT}', '-i', 'pipe:0', '-frames:v', '1',
                                        '-f', 'image2pipe', '-vcodec', 'png', 'pipe:1', data=rgba)
            metrics.append(f'{pose}: graph-frames exit 0; 1 RGBA frame, SHA-256 {sha256(rgba).hexdigest()}')
        deps = [f'-Ldependency={p}' for p in sorted(CACHE.glob('*/*/out'))
                if any(p.glob('*.rlib')) or any(p.glob('*.dylib')) or any(p.glob('*.so'))]
        probe = work / 'probe'
        run('rustc', '--edition=2024', *deps, '--extern', f'trazempo_pose={rlib.resolve(strict=True)}',
            Path(__file__).with_name('probe.rs').resolve(), '-o', probe)
        metrics.append('cached rustc compilation: exit 0')
        metrics.append(run(probe, work/'neutral', work/'guard', work/'stress').decode().rstrip())
    report = '\n'.join(metrics) + '\n'
    output.mkdir(parents=True)
    for name, data in (*entries.items(), ('metrics.txt', report.encode())):
        with (output/name).open('xb') as stream:
            stream.write(data)
    print(report, end='')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, help='new proof directory (PNGs and metrics)')
    parser.add_argument('--rlib', type=Path,
                        default=CACHE/'trazempo-pose/c695bc6cd2874c3e/out/libtrazempo_pose-c695bc6cd2874c3e.rlib',
                        help='matching cached trazempo_pose library')
    args = parser.parse_args()
    prove(args.output, args.rlib)
