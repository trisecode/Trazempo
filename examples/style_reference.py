"""Motion fingerprints and native reference frames for the v0.13 style studies."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from time import perf_counter


def motion_key(graph):
    """Include transforms, sockets, IK, silhouettes, order, timing and opacity."""
    original = deepcopy(graph)
    for node in original['nodes']:
        node.pop('style', None)
        node.pop('paint_role', None)
        shape = node.get('shape', {})
        for key in ('fill', 'stroke'):
            shape.pop(key, None)
    return sha256(json.dumps(original, sort_keys=True, separators=(',', ':'), allow_nan=False).encode()).hexdigest()


def capture(renderer, project, output, frames):
    """Save selected lossless exposures, reading the entire stream to measure throughput."""
    output.mkdir()
    graph = json.loads((project / 'graph.json').read_bytes())
    count = round(graph['duration'] * graph['fps'])
    size = graph['canvas']['width'] * graph['canvas']['height'] * 4
    if not all(0 <= n < count for n in frames):
        raise ValueError('reference frame outside the take')
    stamps = {}
    start = perf_counter()
    with subprocess.Popen([renderer, project], stdout=subprocess.PIPE) as native:
        for n in range(count):
            pixels = native.stdout.read(size)
            if len(pixels) != size:
                raise ValueError(f'incomplete native picture {n}')
            if n in frames:
                (output / f'{n}.rgba').write_bytes(pixels)
                stamps[n] = sha256(pixels).hexdigest()
        if native.stdout.read(1) or native.wait():
            raise ValueError('unexpected renderer output')
    report = dict(motion=motion_key(graph), frames=count, fps=graph['fps'],
                  seconds_with_pipe=perf_counter() - start, exposures=stamps)
    (output / 'reference.json').write_text(json.dumps(report, indent=2) + '\n')
    return report
