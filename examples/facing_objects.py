"""Create a detached body-facing retake of the corrected v0.11 object showcase.

    PYTHONPATH=sdk/python:. python3 -B -m examples.facing_objects SOURCE OUTPUT

SOURCE is an editable project (not an export bundle). OUTPUT must be a new
project directory. This command neither generates nor updates media exports.
"""

import argparse
from copy import deepcopy
import errno
import json
import os
from pathlib import Path
import stat
import sys

from trazempo import _write_project
from trazempo.audio import PreparedAudio
from trazempo.audio_assets import _regular_file
from trazempo.graph import SceneGraph

from .facing_contacts import orient_interaction


def _read(source, relative):
    try:
        with _regular_file(source / relative) as stream:
            return stream.read()
    except ValueError as error:
        raise ValueError(f'{relative}: expected a regular file') from error


def _oriented_graph(document):
    if document['version'] != 3:
        raise ValueError('expected a version-3 graph snapshot')
    duration = document['duration']
    scene = SceneGraph(**document['canvas'], duration=duration, fps=document['fps'])
    originals = {}
    for node in document['nodes']:
        node_id = node['id']
        scene._insert({node_id: deepcopy(node)})  # No public snapshot importer.
        originals[node_id] = node
        for channel, keys in node.get('motion', {}).items():
            scene.set_keyframes(node_id, channel, ((p * duration, value, curve) for p, value, curve in keys))

    baseline = scene.snapshot()['nodes']
    for actor in ('vela', 'oro'):
        # Both actors are already positioned to address targets on their left.
        # Use that profile from frame zero; do not invent an on-camera turn.
        orient_interaction(scene, actor)
        # These two stationary actors retain each original ankle in world space.
        # Keep the corresponding hip socket on that side too, or the thighs cross.
        for side in ('near', 'far'):
            socket = scene._nodes[f'{actor}--{side}_leg']['arm']['shoulder']
            socket[0] = -socket[0]

    for before, after in zip(baseline, scene.snapshot()['nodes']):
        node_id = after['id']
        # Keep untouched normalized keys exact, not a multiply/divide round trip.
        for channel, keys in after.get('motion', {}).items():
            if keys == before.get('motion', {}).get(channel):
                after['motion'][channel] = originals[node_id]['motion'][channel]
        originals[node_id] = after
    return dict(document, nodes=list(originals.values()))


def retake(source: Path, output: Path) -> Path:
    """Write the two left-facing rigs and the original sidecars to a new project."""
    if os.path.lexists(output):
        raise FileExistsError(errno.EEXIST, os.strerror(errno.EEXIST), str(output))
    if not stat.S_ISDIR(source.lstat().st_mode):
        raise ValueError('source: expected a regular directory')
    if any(source.samefile(parent) for parent in output.resolve().parents):
        raise ValueError('output must be outside the source project')

    files = {name: _read(source, name) for name in ('graph.json', 'graph-edits.json', 'contacts.json', 'audio.json')}
    assets = {PreparedAudio(**record).prepared_path for record in json.loads(files['audio.json'])['assets']}
    if assets and not stat.S_ISDIR((source / 'audio-assets').lstat().st_mode):
        raise ValueError('audio-assets: expected a regular directory')
    for name in sorted(assets):
        files[name] = _read(source, name)

    graph = _oriented_graph(json.loads(files['graph.json']))
    files['graph.json'] = (json.dumps(graph, sort_keys=True, separators=(',', ':'), allow_nan=False) + '\n').encode('utf-8')
    # Read and transform the whole production input before creating the target.
    # mkdir also refuses to replace an output created since the preflight.
    output.mkdir(mode=0o700)
    if assets:
        (output / 'audio-assets').mkdir()
    _write_project(output, files)
    return output


def main(argv=None):
    parser = argparse.ArgumentParser(description='Create a fresh left-facing Vela and Oro project; keep Pip unchanged.')
    parser.add_argument('source', type=Path, help='original corrected v0.11 project directory')
    parser.add_argument('output', type=Path, help='new project directory (parent must exist)')
    args = parser.parse_args(argv)
    try:
        output = retake(args.source, args.output)
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(f'facing_objects: {error}', file=sys.stderr)
        return 1
    print(f'Saved retake: {output}')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
