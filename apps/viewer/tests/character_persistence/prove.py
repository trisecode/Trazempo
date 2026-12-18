"""Run the native + SDK persistence regression offline using cached macOS tools."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory, TemporaryFile
import warnings

from character_rigs import CAST, paint
from trazempo.graph import GraphEditWarning, SceneGraph, rect
from trazempo.rig import profile_character

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
VIEWER = REPO / 'apps/viewer'
BUILD = VIEWER / 'target/debug/build'
SCENE, EDITS, HISTORY = 'graph.json', 'graph-edits.json', 'editor-history.bin'
WIDTH, HEIGHT, FPS, MID, FLOOR = 880, 620, 4, 440, 560
ORPHAN = "graph edit targets missing node 'courier--pocket-stitch'"
ORPHAN_STDERR = f'warning: {ORPHAN}\n'.encode()


def executable(key, default):
    path = Path(os.environ.get(key, default)).resolve(strict=True)
    if not os.access(path, os.X_OK):
        raise OSError(f'{key}: not executable: {path}')
    return path


def validator():
    return executable('TRAZEMPO_VALIDATOR', REPO / 'target/debug/examples/validate_graph')


def renderer():
    return executable('TRAZEMPO_RENDERER', VIEWER / 'target/debug/graph-frames')


def run(*args, stderr=b'', stdout=subprocess.PIPE, env=None, cwd=None):
    result = subprocess.run(args, stdout=stdout, stderr=subprocess.PIPE, timeout=120, env=env, cwd=cwd)
    if result.returncode != 0 or result.stderr != stderr:
        details = '\n'.join(line for line in result.stderr.decode(errors='replace').splitlines()
                            if not line.lstrip().startswith('= note:  "cc"'))
        raise RuntimeError(f'{args[0]}: exit {result.returncode}\n'
                           f'stdout: {(result.stdout or b"")[:200]!r}\n'
                           f'stderr (expected {stderr!r}):\n{details}')
    return result.stdout


class WithoutStitch:
    """Forward the real painter's public writes, omitting just one leaf shape."""

    def __init__(self, template):
        self.template = template

    def __getattr__(self, name):
        return getattr(self.template, name)

    def shape(self, name, *args, **kwargs):
        if name == 'pocket-stitch':
            return name
        return self.template.shape(name, *args, **kwargs)


def pair(*, regenerated=False, missing=False):
    short, _, broad = (item[2] for item in CAST)
    body = broad if regenerated else short
    scene = SceneGraph(WIDTH, HEIGHT, duration=3 if regenerated else 2, fps=FPS)
    scene.shape('paper', rect((0, 0), (WIDTH, HEIGHT), fill=(246, 235, 217, 255)), order=-2)
    scene.shape('floor', rect((0, FLOOR), (WIDTH, HEIGHT-FLOOR), fill=(232, 216, 189, 255)), order=-1)
    short_definition = profile_character(short, paint=paint)
    if regenerated:
        painter = (lambda art, roles, p: paint(WithoutStitch(art), roles, p)) if missing else paint
        definition = profile_character(body, paint=painter)
    else:
        definition = short_definition
    lead = definition.instantiate(scene, 'courier')
    witness = short_definition.instantiate(scene, 'witness')
    for actor, x, p in [(lead, 220, body), (witness, 660, short)]:
        scene.set_keyframes(actor.root_id, 'x', [(0, x, 'hold')])
        scene.set_keyframes(actor.root_id, 'y', [(0, FLOOR-p.neutral_floor_y, 'hold')])
    t = scene.duration / 4
    offset = 10 if regenerated else 0
    scene.set_keyframes(lead.node_id('arm.near.hand'), 'rotation',
                        [(0, 20+offset, 'linear'), (t, 60+offset, 'linear'),
                         (t*3, 40+offset, 'hold')])
    scene.set_keyframes(lead.node_id('torso'), 'rotation',
                        [(0, 0, 'linear'), (t, 8, 'linear'), (t*3, 0, 'hold')])
    return scene


def save(scene, project, *, edits_from=None, expected=()):
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter('always')
        assert scene.save(project, validator=validator(), edits_from=edits_from) == project
    assert [(w.category, str(w.message)) for w in caught] == list(expected), caught
    assert (project / SCENE).read_bytes() == scene.to_json().encode()


def generate(root):
    save(pair(), root / 'source')
    print('SDK: generated graph v3 with two instances of the same painted short profile')


def regenerate(root):
    saved = root / 'source-edited'
    previous = {name: (saved / name).read_bytes() for name in (SCENE, EDITS, HISTORY)}
    fresh, carried, missing, restored = (root / name for name in ('fresh', 'regenerated', 'missing', 'restored'))
    scene = pair(regenerated=True)
    save(scene, fresh)
    save(scene, carried, edits_from=saved)
    save(pair(regenerated=True, missing=True), missing, edits_from=saved,
         expected=[(GraphEditWarning, ORPHAN)])
    save(scene, restored, edits_from=missing)
    assert not (fresh / EDITS).exists()
    for project in (carried, missing, restored):
        assert (project / EDITS).read_bytes() == previous[EDITS]
        assert not (project / HISTORY).exists()
    assert {name: (saved / name).read_bytes() for name in previous} == previous

    def nodes(graph):
        return {n['id']: n for n in graph['nodes']}

    source, changed = json.loads(previous[SCENE]), json.loads((fresh / SCENE).read_bytes())
    assert (source['duration'], changed['duration']) == (2, 3)
    a, b = nodes(source), nodes(changed)
    assert set(a) == set(b)
    assert a['courier--near_arm']['arm']['lengths'] == [76, 71]
    assert b['courier--near_arm']['arm']['lengths'] == [100, 99]
    assert all(a[key] == b[key] for key in a if key == 'witness' or key.startswith('witness--'))
    absent = nodes(json.loads((missing / SCENE).read_bytes()))
    assert set(b) - set(absent) == {'courier--pocket-stitch'}
    assert absent == {k: v for k, v in b.items() if k != 'courier--pocket-stitch'}
    print('SDK edits_from: 2 s → 3 s, lead arm 76/71 → 100/99 px, witness graph unchanged')
    print(f'SDK GraphEditWarning: {ORPHAN}; byte-identical sidecar survives and reattaches when ID returns')


def render_project(project, frames, *, warning=b''):
    assert run(validator(), project, stderr=warning) == b''
    raw = run(renderer(), project, stderr=warning)
    assert len(raw) == frames * WIDTH * HEIGHT * 4, (project, len(raw))
    return raw


def compare_pixels(original, edited):
    stride, half = WIDTH * 4, MID * 4
    changes = 0
    for row in range(0, len(original), stride):
        mid, end = row + half, row + stride
        assert original[mid:end] == edited[mid:end], f'witness pixels changed (row {row // stride})'
        if original[row:mid] != edited[row:mid]:
            changes += sum(original[i:i+4] != edited[i:i+4] for i in range(row, mid, 4))
    assert changes > 0
    return changes


def check_legacy(project, label, frames, *, graph_hash=None, pixel_hash=None):
    path = project / SCENE
    before = path.read_bytes()
    if graph_hash:
        actual = sha256(before).hexdigest()
        assert actual == graph_hash, (project, actual, graph_hash)
    canvas = json.loads(before)['canvas']
    assert run(validator(), project) == b''
    with TemporaryFile() as rgba:
        run(renderer(), project, stdout=rgba)
        assert rgba.tell() == frames * canvas['width'] * canvas['height'] * 4, project
        rgba.seek(0)
        digest = sha256()
        for block in iter(lambda: rgba.read(1024 * 1024), b''):
            digest.update(block)
    assert path.read_bytes() == before
    if pixel_hash:
        assert digest.hexdigest() == pixel_hash, (project, digest.hexdigest(), pixel_hash)
    print(f'Legacy {label}: validator/render exit 0; {frames} frames; RGBA SHA-256 {digest.hexdigest()}')


def check_archive(archive):
    # Use the published baseline rather than recomputing expectations from the current renderer.
    baseline = (REPO / 'docs/characters-v07.md').read_text(encoding='utf-8')
    rows = baseline.split('## Reference hashes\n', 1)[1].split('```text\n', 1)[1].split('```', 1)[0]
    expected = {take: (int(frames), graph, rgba)
                for take, frames, _, _, graph, rgba in map(str.split, rows.strip().splitlines())}
    assert set(expected) == {'walk', 'squat', 'posturas/walk', 'posturas/squat', 'punch', 'hammer', 'duel'}
    for take, (frames, graph, rgba) in expected.items():
        check_legacy(archive / take / 'project', take, frames, graph_hash=graph, pixel_hash=rgba)


def render(root):
    for reference, edited, frames in [('source', 'source-edited', 8), ('fresh', 'regenerated', 12)]:
        original = render_project(root / reference, frames)
        adjusted = render_project(root / edited, frames)
        changes = compare_pixels(original, adjusted)
        print(f'{edited}: validator and graph-frames exit 0; {frames}×{WIDTH}×{HEIGHT} RGBA; '
              f'{changes} changed lead pixels across clip, 0 changed witness-half pixels')
    assert render_project(root / 'missing', 12, warning=ORPHAN_STDERR) == adjusted
    assert render_project(root / 'restored', 12) == adjusted
    print(f'Validator and renderer stderr for missing ID (exit 0): {ORPHAN_STDERR.decode().rstrip()}')
    print('Missing/restored stitch: RGBA identical to regenerated (its opacity override was hidden)')
    check_legacy(VIEWER / 'tests/fixtures/stickman', 'stickman', 48)
    archive = REPO / 'exports/trazempo-v061'
    if archive.is_dir():
        check_archive(archive)
    else:
        print('v0.6.1 archive unavailable (not tracked); checked the tracked legacy project')


def cached_rlib(crate, artifacts):
    override = os.environ.get(f'TRAZEMPO_{crate.upper()}_RLIB')
    if override:
        return Path(override).resolve(strict=True)
    matches = [p for p in artifacts if p.name.startswith(f'libtrazempo_{crate}-')]
    if not matches:
        raise FileNotFoundError(f'no cached libtrazempo_{crate} in {BUILD}')
    return max(matches, key=lambda p: (p.stat().st_mtime_ns, str(p)))


def prove():
    # Use the same Rust integration test as Cargo without resolving any packages.
    # In the prebuilt cache dependencies live in per-artifact build/*/*/out dirs.
    artifacts = sorted({p for suffix in ('*.rlib', '*.dylib')
                        for p in (*BUILD.glob(f'*/*/out/{suffix}'),
                                  *(VIEWER / 'target/debug/deps').glob(suffix))})
    viewer = cached_rlib('viewer', artifacts)
    pose = cached_rlib('pose', artifacts)
    skia = sorted(BUILD.glob('skia-bindings/*/out/skia/libskia.a'))
    if not skia:
        raise FileNotFoundError(f'no cached native libskia.a in {BUILD}')
    deps = sorted({p.parent for p in [*artifacts, pose, viewer]})
    resource_dir = Path(run('xcrun', 'clang', '-print-resource-dir').decode().strip())
    clang_runtime = resource_dir / 'lib/darwin'
    with TemporaryDirectory(prefix='trazempo-persistence-build-') as tmp:
        exe = Path(tmp) / 'character_persistence'
        env = dict(os.environ, CARGO_MANIFEST_DIR=str(VIEWER))
        compiler = os.environ.get('RUSTC', 'rustc')
        run(compiler, '--edition=2024', '--test', VIEWER / 'tests/character_persistence.rs', '-o', exe,
            '--extern', f'trazempo_viewer={viewer}', '--extern', f'trazempo_pose={pose}',
            *(f'-Ldependency={path}' for path in deps), f'-Lnative={skia[0].parent}',
            f'-Lnative={clang_runtime}', env=env, cwd=tmp)
        print(f'rustc --test exit 0 ({viewer.name}, {pose.name})', flush=True)
        result = subprocess.run([exe, '--nocapture'], cwd=tmp, timeout=120)
        result.check_returncode()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    # Internal phases are invoked by the native test inside its private scratch directory.
    parser.add_argument('phase', choices=('generate', 'regenerate', 'render'), nargs='?')
    parser.add_argument('scratch', type=Path, nargs='?')
    args = parser.parse_args()
    if args.phase is None and args.scratch is None:
        prove()
    elif args.phase and args.scratch:
        {'generate': generate, 'regenerate': regenerate, 'render': render}[args.phase](args.scratch)
    else:
        parser.error('phase and scratch must be passed together')
