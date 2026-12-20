"""Retake El paquete equivocado from its v012 project with the original sound.

Use PYTHONPATH=sdk/python:. python3 -B -m examples.facing_parcel SOURCE OUTPUT.
OUTPUT must be a new project directory with an existing parent outside SOURCE.
"""

import argparse
from contextlib import contextmanager
from copy import deepcopy
from dataclasses import replace
import json
import os
from pathlib import Path
import re
import stat
from tempfile import TemporaryDirectory
from types import SimpleNamespace

from trazempo import _publish_project, _write_project
from trazempo.graph import SceneGraph

from .facing_contacts import orient_interaction
from .objects_showcase import _actor
from .parcel_arrival import _look_back
from .parcel_film import _json, montage
from .parcel_reveal import _look_left
from .turn_art import install_turn_art


_RETAKES = {2: ('vela', _look_back), 3: ('vela', _look_back),
            4: ('oro', _look_left), 5: ('oro', _look_left)}
_CONTACT_SHOTS = {1, 2, 3, 4}


def _entries(fd, prefix, names):
    actual = set(os.listdir(fd))
    if extra := sorted(actual - names):
        raise ValueError(f'unexpected project entry: {prefix}{extra[0]}')
    if missing := sorted(names - actual):
        raise ValueError(f'missing project entry: {prefix}{missing[0]}')


@contextmanager
def _directory(name, label, *, parent=None):
    if not stat.S_ISDIR(os.stat(name, dir_fd=parent, follow_symlinks=False).st_mode):
        raise ValueError(f'not a project directory: {label}')
    fd = os.open(name, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=parent)
    try:
        yield fd
    finally:
        os.close(fd)


def _read_file(fd, name, label):
    if not stat.S_ISREG(os.stat(name, dir_fd=fd, follow_symlinks=False).st_mode):
        raise ValueError(f'not a regular file: {label}')
    # Don't follow a replacement symlink or block on a replacement FIFO between stat and open.
    with os.fdopen(os.open(name, os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW, dir_fd=fd), 'rb') as file:
        if not stat.S_ISREG(os.fstat(file.fileno()).st_mode):
            raise ValueError(f'not a regular file: {label}')
        return file.read()


def _read_audio(fd, prefix):
    audio_path = prefix + 'audio.json'
    audio = _read_file(fd, 'audio.json', audio_path)
    try:
        hashes = [item['prepared_sha256'] for item in json.loads(audio)['assets']]
        if not all(re.fullmatch(r'[0-9a-f]{64}', digest) for digest in hashes):
            raise ValueError('invalid prepared asset name')
    except (KeyError, TypeError, ValueError) as error:
        raise ValueError(f'invalid prepared audio manifest: {audio_path}') from error
    assets = prefix + 'audio-assets/'
    files = {digest + '.wav' for digest in hashes}
    with _directory('audio-assets', assets, parent=fd) as audio_fd:
        _entries(audio_fd, assets, files)
        return {audio_path: audio, **{assets + name: _read_file(audio_fd, name, assets + name)
                                     for name in sorted(files)}}


def _read_project(source):
    # The manifest is a cross-check, never a filesystem path authority.
    expected = montage().snapshot()
    shots = [entry['project'] for entry in expected['shots']]
    with _directory(source, source) as root:
        _entries(root, '', {'sequence.json', 'audio.json', 'audio-assets', *shots})
        sequence = _read_file(root, 'sequence.json', 'sequence.json')
        if json.loads(sequence) != expected:
            raise ValueError('source is not the El paquete equivocado v012 sequence')
        files = {'sequence.json': sequence, **_read_audio(root, '')}
        for i, shot in enumerate(shots, 1):
            prefix = shot + '/'
            documents = {'graph.json'} | ({'contacts.json'} if i in _CONTACT_SHOTS else set())
            with _directory(shot, shot, parent=root) as fd:
                _entries(fd, prefix, documents | {'audio.json', 'audio-assets'})
                files.update((prefix + name, _read_file(fd, name, prefix + name))
                             for name in sorted(documents))
                files.update(_read_audio(fd, prefix))
    return files


def _exchange_plants(scene, actor):
    # Near/far denote visible depth, not the physical feet. On these flat,
    # double-planted shots both Y tracks coincide. Exchange only the already
    # rebased X tracks, retaining both floor marks even when the root travels.
    near, far = (f'{actor}--{side}_leg' for side in ('near', 'far'))
    near_motion, far_motion = (scene._nodes[leg]['motion'] for leg in (near, far))
    if near_motion['y'] != far_motion['y']:
        raise ValueError(f'{actor} requires flat, paired plants for the left profile')
    near_x, far_x = near_motion['x'], far_motion['x']
    scene.set_keyframes(near, 'x', far_x)
    scene.set_keyframes(far, 'x', near_x)


def _turn_into_corridor(scene):
    # Local frames 0–15 have fixed Vela root/ankles and flat boots. Finish
    # the pivot before the first rightward step at .67 s; the original
    # right-facing walk and grip-free gesture then play on their original tracks.
    handle_scene = SceneGraph(scene.width, scene.height, duration=scene.duration, fps=scene.fps)
    vela = replace(_actor(handle_scene, 'tall', 0, 1), _scene=scene)
    install_turn_art(scene, vela, 'tall')
    vela.face('left')
    vela.turn_to('right', start=1 / scene.fps, duration=14 / scene.fps, support='near')


def _retake_graph(data, shot, actor, undo_portrait):
    graph = json.loads(data)
    duration = graph['duration']
    scene = SceneGraph(**graph['canvas'], duration=duration, fps=graph['fps'])
    for node in graph['nodes']:
        scene._insert({node['id']: deepcopy(node)})
        for axis, keys in node.get('motion', {}).items():
            scene.set_keyframes(node['id'], axis, [(p * duration, v, c) for p, v, c in keys])
    if 'facing' in scene._nodes[actor]:
        raise ValueError(f'{actor} already has explicit facing; expected the original v012 portrait')
    before = {node['id']: node for node in scene.snapshot()['nodes']}

    # Both legacy helpers reflect head descendants (not the head joint) and
    # are their own inverse. Restore right-facing art before native facing
    # reflects the whole rig; the original dialogue scale track isn't flipped.
    undo_portrait(scene, SimpleNamespace(node_id={'head': f'{actor}--head'}.__getitem__))
    if shot == 3:
        _turn_into_corridor(scene)
    else:
        orient_interaction(scene, actor)
        _exchange_plants(scene, actor)
    after = {node['id']: node for node in scene.snapshot()['nodes']}

    # Merge only actual edits. The seconds round trip must not rewrite any
    # of the original normalized times on audio-driven or other untouched tracks.
    for node in graph['nodes']:
        prior, updated = before[node['id']], after[node['id']]
        for field, value in updated.items():
            if value == prior.get(field):
                continue
            if field == 'motion':
                for axis, keys in value.items():
                    if keys != prior.get('motion', {}).get(axis):
                        node.setdefault('motion', {})[axis] = keys
            else:
                node[field] = value
    graph['nodes'].extend(node for node_id, node in after.items() if node_id not in before)
    return _json(graph)


def _absolute(path):
    # Check the actual traversal before abspath can collapse a symlink/.. pair.
    raw = Path.cwd() / path
    path = Path(os.path.abspath(raw))
    if any(parent.is_symlink() for parent in raw.parents) or raw.parent.resolve(strict=True) != path.parent:
        raise ValueError(f'project parent must not traverse a symlink: {path.parent}')
    return path


def retake(source, output):
    """Write a detached sequence project and return its path; never replace a project."""
    source, target = _absolute(source), _absolute(output)
    if os.path.lexists(target):
        raise FileExistsError(f'output already exists: {target}')
    if any(source.samefile(parent) for parent in target.parents):
        raise ValueError('output must be outside the source project')
    files = _read_project(source)
    for i, (actor, undo_portrait) in _RETAKES.items():
        name = f'shot{i:02}/graph.json'
        files[name] = _retake_graph(files[name], i, actor, undo_portrait)
    with TemporaryDirectory(prefix='.parcel-', dir=target.parent) as scratch:
        staged = Path(scratch) / 'project'
        staged.mkdir(mode=0o700)
        for folder in sorted({Path(name).parent for name in files}):
            (staged / folder).mkdir(mode=0o700, exist_ok=True)
        _write_project(staged, files)
        _publish_project(staged, target)
    return Path(output)


def main():
    parser = argparse.ArgumentParser(prog='python3 -B -m examples.facing_parcel', description=__doc__)
    parser.add_argument('source', metavar='SOURCE', type=Path, help='original v012 sequence project')
    parser.add_argument('output', metavar='OUTPUT', type=Path, help='new sequence project path')
    args = parser.parse_args()
    try:
        retake(args.source, args.output)
    except (OSError, ValueError) as error:
        parser.exit(1, f'{parser.prog}: error: {error}\n')


if __name__ == '__main__':
    main()
