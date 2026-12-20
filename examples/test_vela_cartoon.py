"""Run with python3 -m unittest examples.test_vela_cartoon."""

import hashlib
import json
import tempfile
import unittest
from copy import deepcopy
from pathlib import Path

from examples.vela_cartoon import cartoon_take


class CartoonTake(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.entries = []
        for state, view in [('rest', 'relaxed profile'), ('reach', 'reaching in profile'),
                            ('grip', 'lateral pull'), ('release', 'opening in profile'),
                            ('wave', 'palm to camera')]:
            groups = ['palm-behind', 'thumb-and-fingers'] if state == 'grip' else ['hand']
            art = ''.join(f'<g id="{name}"><path d="M 128 128 L 126 111 118 122 Z" '
                          'fill="#601234" stroke="none"/></g>' for name in groups + ['cuff'])
            data = f'<svg viewBox="0 0 256 256">{art}</svg>'.encode()
            (self.root / f'{state}.svg').write_bytes(data)
            self.entries.append(dict(actor='Vela', kind='hand', style='cartoon', side='left',
                                     view=view + ' / left-facing', state=state, path=f'{state}.svg',
                                     pivots={'wrist': [128, 128]}, guide_contact=[65, 125] if state == 'grip' else None,
                                     sha256=hashlib.sha256(data).hexdigest()))
        self.contacts = [{'id': 'door-handle', 'actor_id': 'vela', 'hand': 'near',
                          'prop_id': 'front-door-door', 'grip': 'handle', 't0': 39/24, 't1': 80/24}]
        nodes = [{'id': 'vela', 'facing': {'initial': 'left', 'turns': []},
                  'motion': {'scale': [[0, 1.32, 'hold']]}},
                 {'id': 'vela--near_hand', 'socket': 'wrist'},
                 {'id': 'vela--near_palm', 'motion': {'x': [[0, 27, 'hold'], [39/240, 0, 'hold'], [80/240, 27, 'hold']]}},
                 {'id': 'front-door-door-handle', 'order': 4, 'parent': 'front-door-door',
                  'shape': {'geometry': {'kind': 'rect', 'origin': [210, -456], 'size': [16, 16]}}},
                 {'id': 'pip'}]
        nodes.extend({'id': 'vela--near_hand-' + k} for k in ('cuff', 'cuff-seam', 'fist', 'knuckles'))
        for k in ('shell', 'light'):
            path = [{'op': 'move_to', 'to': [0, 0]}, {'op': 'line_to', 'to': [107, 0]}]
            nodes.append({'id': 'vela--near_arm-' + k, 'shape': {'geometry': {'commands': path}},
                          'deform': {'anchors': ['upper', 'forearm'], 'bend': {'commands': deepcopy(path)}}})
        self.graph = {'version': 3, 'fps': 24, 'duration': 10, 'nodes': nodes}

    def take(self):
        (self.root / 'Catalog.json').write_text(json.dumps({'entries': self.entries}))
        return cartoon_take(self.graph, self.contacts, self.root)

    def test_drawings_follow_entrance_without_replacing_the_real_handle(self):
        before = deepcopy((self.graph, self.contacts))
        result = self.take()
        self.assertEqual((self.graph, self.contacts), before)
        indexed = {n['id']: n for n in result['nodes']}
        self.assertEqual(len(indexed), len(result['nodes']))
        for n in self.graph['nodes'][:5]:
            self.assertEqual(indexed[n['id']], n)
        self.assertEqual(sum(n.get('shape', {}).get('geometry', {}).get('kind') == 'rect'
                             for n in result['nodes']), 1)
        drawings = [n for n in result['nodes'] if n['id'].startswith('a3-hand-')]
        for frame, expected in [(0,'rest'), (38.75,'reach'), (39,'grip'), (79.75,'grip'),
                                (80,'release'), (90,'wave'), (116,'wave'), (170,'rest')]:
            active = [n for n in drawings if [v for u, v, _ in n['motion']['opacity'] if u <= frame/240][-1]]
            self.assertEqual({n['id'].split('-')[2] for n in active}, {expected})
        palm = next(n for n in drawings if 'palm-behind' in n['id'])
        self.assertEqual(palm['parent'], 'front-door-door')
        self.assertLess(palm['order'], 4)
        self.assertTrue(all(n['parent'] == 'vela--near_hand' for n in drawings if n != palm))
        self.assertEqual(len(drawings[0]['shape']['geometry']['commands']), 4)

    def test_entrance_picks_the_drawn_hand_for_each_preset(self):
        control = self.take()
        for preset, tip in [('anime', 102), ('minimal', 118)]:
            for entry in self.entries[:5]:
                svg = self.root / entry['path']
                replacement = svg.read_text().replace('126 111', f'{tip} 111').encode()
                variant = self.root / (preset + '-' + svg.name)
                variant.write_bytes(replacement)
                self.entries.append(dict(entry, style=preset, path=variant.name,
                                         sha256=hashlib.sha256(replacement).hexdigest()))
            self.graph['nodes'][0]['style'] = {'preset': preset}
            result = self.take()
            for old, new in zip(control['nodes'], result['nodes']):
                self.assertEqual(old['id'], new['id'])
                self.assertEqual(old.get('motion'), new.get('motion'))
                if old['id'].startswith('a3-hand-'):
                    self.assertNotEqual(old['shape']['geometry'], new['shape']['geometry'])
        self.graph['nodes'][0]['style'] = {'preset': 'cartoon'}
        self.assertEqual(control['nodes'][1:], self.take()['nodes'][1:])

    def test_anime_door_light_changes_only_the_front_glove_paint(self):
        for entry in self.entries:
            svg = self.root / entry['path']
            art = svg.read_bytes().replace(b'stroke="none"', b'stroke="#211935" stroke-width="2.3"')
            svg.write_bytes(art)
            entry['sha256'] = hashlib.sha256(art).hexdigest()
        control = self.take()
        self.graph['nodes'][0]['style'] = {'preset': 'anime'}
        for entry in self.entries:
            entry['style'] = 'anime'
        anime = self.take()
        expected = deepcopy(control)
        expected['nodes'][0]['style'] = {'preset': 'anime'}
        for node in expected['nodes']:
            if node['id'] in ('a3-hand-grip-thumb-and-fingers-1', 'a3-hand-release-hand-0'):
                node['shape']['fill'] = [135, 81, 106, 255]
                node['shape']['stroke'] = {'color': [255, 216, 177, 255], 'width': 1.8}
        self.assertEqual(anime, expected)

    def test_missing_or_mismatched_palm_is_not_a_fist(self):
        for key, value in [('actor','Pip'), ('style','anime'), ('side','right'), ('view','profile'), ('state','rest')]:
            with self.subTest(key=key):
                original = self.entries[-1]
                self.entries[-1] = dict(original, **{key: value})
                before = deepcopy(self.graph)
                with self.assertRaisesRegex(ValueError, 'wave'):
                    self.take()
                self.assertEqual(before, self.graph)
                self.entries[-1] = original
