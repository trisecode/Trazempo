"""Author El paquete equivocado into a fresh local montage directory."""
import argparse
import json
import math
import os
from pathlib import Path

from trazempo.graph import rect
from trazempo.sequence import Sequence
from .parcel_flight import color

SHOTS = ('arrival', 'welcome', 'corridor', 'delivery', 'surprise', 'flight')
LENGTHS = (8, 10, 10, 12, 10, 10)
FPS = 24


def montage():
    sequence = Sequence(1920, 1080, FPS)
    for i, (name, duration) in enumerate(zip(SHOTS, LENGTHS), 1):
        sequence.add_shot(name, f'shot{i:02}', 0, duration * FPS)
    return sequence


def _caption(graph, name, text, start, end, *, title=False):
    # A screen-space group, independent of camera movement and actor scaling.
    duration = graph['duration']
    y = 60 if title else 982
    width = 970 if title else min(1830, 104 + 38*len(text))
    keys = [[0, 1200, 'hold']] if start else []
    keys.extend([[start / duration, y, 'hold'], [end / duration, 1200, 'hold']])
    graph['nodes'].extend([
        {'id': name, 'parent': None, 'order': 500, 'motion': {'y': keys}},
        {'id': name+'-plate', 'parent': name, 'order': 0,
         'shape': rect((960-width/2, 0), (width, 78), fill=[16, 39, 47, 235])},
        {'id': name+'-type', 'parent': name, 'order': 1, 'shape': {
            'geometry': {'kind': 'text', 'text': text, 'origin': [960, 55],
                         'size': 46 if title else 42, 'align': 'center'},
            'fill': color('ffdc85' if title else 'fff8e8')}},
    ])


def voice(graph, line):
    actor = line['actor']
    mouth = next(n for n in graph['nodes'] if n['id'] == actor+'--face-mouth')
    start, end = line['start'], line['end']
    count = graph['duration'] * FPS
    if not (0 <= start < end <= graph['duration'] and len(line['envelope']) == count):
        raise ValueError(f'invalid voice interval for {actor}')
    scale = mouth.setdefault('motion', {}).get('scale', [])
    first, last = math.floor(start*FPS), math.ceil(end*FPS)
    keys = [key for key in scale if key[0]*count < first-1 or key[0]*count > last]
    if first:
        keys.append([(first-1)/count, 0, 'hold'])
    for i in range(first, last):
        level = line['envelope'][i]
        if not 0 <= level <= 1:
            raise ValueError('voice envelope must be normalized')
        keys.append([i/count, round(level**.65, 5), 'linear'])
    keys.append([last/count, 0, 'hold'])
    mouth['motion']['scale'] = sorted(keys)
    _caption(graph, 'caption-'+actor, line['text'], start, min(graph['duration'], end+.36))


def _json(data):
    return json.dumps(data, allow_nan=False, separators=(',', ':'), ensure_ascii=False).encode()


def author(root, validator):
    from . import parcel_arrival, parcel_reveal, parcel_flight, parcel_sound
    sequence = montage()
    root.mkdir(parents=True, exist_ok=False)
    graphs = {}
    for i, duration in enumerate(LENGTHS, 1):
        module = parcel_arrival if i <= 3 else parcel_reveal if i <= 5 else parcel_flight
        graph, contacts = module.build(i)
        if graph['duration'] != duration or graph['fps'] != FPS:
            raise ValueError(f'wrong timing in shot {i}')
        if i == 1:
            _caption(graph, 'title-card', 'EL PAQUETE EQUIVOCADO', 0, 3, title=True)
        folder = root / f'shot{i:02}'
        folder.mkdir()
        graphs[i] = graph
        (folder/'graph.json').write_bytes(_json(graph))
        if contacts:
            (folder/'contacts.json').write_bytes(_json({'version': 1, 'contacts': contacts}))
    sequence.save(root, validator=validator)
    lines = parcel_sound.write_sound(root)
    for line in lines:
        voice(graphs[line['shot']], line)
    for i, graph in graphs.items():
        path = root / f'shot{i:02}' / 'graph.json'
        path.write_bytes(_json(graph))
    reopened = Sequence.open(root, validator=validator)
    if reopened.snapshot() != sequence.snapshot() or reopened.frame_count != 1440:
        raise ValueError('montage changed after reopening')
    return lines


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    args = parser.parse_args()
    lines = author(args.root, os.environ['TRAZEMPO_GRAPH'])
    print(json.dumps(lines, ensure_ascii=False))
