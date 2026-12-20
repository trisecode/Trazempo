"""Public retake checks with a local v012-shaped fixture; no renderer or sound tools."""

import hashlib
import json
from math import dist
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from . import parcel_arrival, parcel_flight, parcel_reveal
from .facing_parcel import retake
from .objects_hands import _envelope, _value
from .parcel_film import montage, voice


_PROJECT = Path(__file__).resolve().parents[1]
_TAKES = {2: 'vela', 3: 'vela', 4: 'oro', 5: 'oro'}


def _json(path, document):
    path.write_text(json.dumps(document, ensure_ascii=False) + '\n', encoding='utf-8')


def _graph(path):
    document = json.loads(path.read_bytes())
    return {n['id']: n for n in document.pop('nodes')}, document


def _files(folder):
    return {p.relative_to(folder): p.read_bytes() for p in folder.rglob('*') if p.is_file()}


class FacingParcel(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        scratch = TemporaryDirectory(prefix='trazempo-facing-parcel-')
        cls.addClassCleanup(scratch.cleanup)
        cls.scratch = Path(scratch.name).resolve()
        cls.source = cls.scratch / 'source'
        cls.source.mkdir()
        _json(cls.source / 'sequence.json', montage().snapshot())
        for i in range(1, 7):
            folder = cls.source / f'shot{i:02}'
            folder.mkdir()
            build = parcel_arrival.build if i <= 3 else parcel_reveal.build if i <= 5 else parcel_flight.build
            graph, contacts = build(i)
            if i in _TAKES:
                # These deliberately differ from the provisional mouth score in the shot builders.
                voice(graph, dict(actor=_TAKES[i], start=1, end=2, text='¡Listo!',
                                  envelope=[.2, .7] * (graph['duration'] * graph['fps'] // 2)))
            _json(folder / 'graph.json', graph)
            if contacts:
                _json(folder / 'contacts.json', dict(version=1, contacts=contacts))
        for folder in [cls.source, *sorted(cls.source.glob('shot*'))]:
            data = f'prepared audio for {folder.name}'.encode()
            digest = hashlib.sha256(data).hexdigest()
            assets = folder / 'audio-assets'
            assets.mkdir()
            (assets / f'{digest}.wav').write_bytes(data)
            _json(folder / 'audio.json', dict(version=1, assets=[dict(prepared_sha256=digest)]))

    def _cli(self, source, output):
        return subprocess.run([sys.executable, '-B', '-m', 'examples.facing_parcel', source, output],
                              cwd=_PROJECT, capture_output=True, text=True, check=False, timeout=30)

    def test_case_alias_cannot_nest_a_copy_in_the_source(self):
        import shutil
        with TemporaryDirectory() as folder:
            src = Path(folder).resolve() / 'project'
            shutil.copytree(self.source, src)
            alias = src.with_name('PROJECT')
            if not alias.exists() or not alias.samefile(src):
                self.skipTest('requires case-insensitive filesystem')
            result = self._cli(src, alias / 'nested')
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout, '')
            self.assertIn('output must be outside the source project', result.stderr)
            self.assertFalse((src / 'nested').exists())

    def test_do_not_collapse_parent_steps_through_a_link(self):
        with TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            deep = root / 'dir' / 'inside'
            deep.mkdir(parents=True)
            link = root / 'redirect'
            link.symlink_to(deep, target_is_directory=True)
            existing = deep.parent / 'chosen'
            existing.write_bytes(b'preserve')
            result = self._cli(self.source, link / '..' / 'chosen')
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout, '')
            self.assertIn('must not traverse a symlink', result.stderr)
            self.assertEqual(existing.read_bytes(), b'preserve')
            self.assertFalse((root / 'chosen').exists())

    def test_cli_makes_only_the_four_profile_retakes_from_the_ready_made_project(self):
        before = _files(self.source)
        output = self.scratch / 'retake'
        result = self._cli(self.source, output)
        self.assertEqual((result.returncode, result.stdout, result.stderr), (0, '', ''))
        self.assertTrue(output.is_dir(), 'retake must publish a new sequence project')
        self.assertFalse(any(p.is_symlink() for p in output.rglob('*')))
        after = _files(output)
        self.assertEqual(before.keys(), after.keys())
        edited = {Path(f'shot{i:02}/graph.json') for i in _TAKES}
        self.assertEqual({p for p in before if before[p] != after[p]}, edited)
        self.assertEqual(_files(self.source), before)
        for i, who in _TAKES.items():
            with self.subTest(shot=i, actor=who):
                graph = Path(f'shot{i:02}/graph.json')
                old, old_scene = _graph(self.source / graph)
                new, new_scene = _graph(output / graph)
                self.assertEqual(new_scene, old_scene)
                self.assertEqual([node for node in new if node in old], list(old))
                additions = set(new) - set(old)
                if i == 3:
                    self.assertTrue({'vela--head-q', 'vela--head-f'} <= additions)
                    self.assertTrue(all(node.startswith(('vela--head-q', 'vela--head-f')) for node in additions))
                else:
                    self.assertFalse(additions)
                    self.assertEqual(new[who]['facing'], {'initial': 'left', 'turns': []})
                self.assertEqual(new[who]['motion'], old[who]['motion'])
                for node_id in old:
                    for field in ('parent', 'order', 'visual_link', 'socket'):
                        self.assertEqual(new[node_id].get(field), old[node_id].get(field), (node_id, field))
                    # Vela's expression bank uses a second namespace, and Oro's
                    # sleeve paint lives on a visual-link branch outside the rig.
                    ancestor = node_id
                    while ancestor is not None and ancestor != who:
                        ancestor = old[ancestor].get('visual_link', old[ancestor]['parent'])
                    if ancestor != who:
                        self.assertEqual(new[node_id], old[node_id], node_id)
                mouth = who + '--face-mouth'
                self.assertEqual(new[mouth]['motion']['scale'], old[mouth]['motion']['scale'])
                profile = f'{who}--{who}-profile'
                old_commands = old[profile]['shape']['geometry']['commands']
                new_commands = new[profile]['shape']['geometry']['commands']
                self.assertEqual(len(new_commands), len(old_commands))
                for prev, curr in zip(old_commands, new_commands):
                    self.assertEqual(curr['op'], prev['op'])
                    for key in prev.keys() - {'op'}:
                        self.assertEqual(curr[key], [-prev[key][0], prev[key][1]])
                for side in ('near', 'far'):
                    leg, arm = (f'{who}--{side}_{part}' for part in ('leg', 'arm'))
                    self.assertEqual(new[leg]['motion']['y'], old[leg]['motion']['y'])
                    for limb in (leg, arm):
                        self.assertEqual(new[limb]['arm']['joint_limits'], old[limb]['arm']['joint_limits'])
                    if i == 3:
                        self.assertEqual(new[arm], old[arm])
                        self.assertEqual(new[leg], old[leg])
                    else:
                        self.assertNotEqual(new[arm]['arm']['bend'], old[arm]['arm']['bend'])
                        self.assertNotEqual(new[arm]['motion']['x'], old[arm]['motion']['x'])

    def test_shot03_keeps_the_corridor_move_and_the_noncontact_gesture_in_reach(self):
        output = retake(self.source, self.scratch / 'corridor')
        nodes, scene = _graph(output / 'shot03/graph.json')
        vela, pip = nodes['vela'], nodes['pip']
        # Turn on the opening flat stance, then guide the courier to the right.
        self.assertEqual(vela['facing'], {'initial': 'left', 'turns': [
            {'start': 1 / 24, 'duration': 14 / 24, 'support': 'near'}]})
        turn = vela['facing']['turns'][0]
        end = turn['start'] + turn['duration']
        self.assertLess(end, .67)
        self.assertEqual(_value(vela, 'x', end / scene['duration']), _value(vela, 'x', 0))
        self.assertGreater(_value(vela, 'x', .26), _value(vela, 'x', 0))
        for suffix in ('q', 'f'):
            self.assertEqual(nodes[f'vela--head-{suffix}']['parent'], 'vela--head')
        arm = nodes['vela--near_arm']
        low, high = _envelope(arm['arm'])
        samples = scene['duration'] * 96
        worst = (0, 0)
        for tick in range(samples + 1):
            p = tick / samples
            self.assertLess(_value(pip, 'x', p), _value(vela, 'x', p))
            target = tuple(_value(arm, axis, p) for axis in 'xy')
            radius = dist(arm['arm']['shoulder'], target)
            worst = max(worst, (max(low - radius, radius - high), tick / 96))
        self.assertEqual(worst, (0, 0), 'unreachable wrist: (overshoot px, time)')
        self.assertGreater(_value(arm, 'x', .65), 0, 'keep the forward gesture beat')
        self.assertLess(_value(arm, 'y', .65), 0, 'keep the raised gesture beat')

    def test_left_profiles_share_the_original_floor_marks_without_crossing(self):
        output = retake(self.source, self.scratch / 'plants')
        for shot, who in (('shot02', 'vela'), ('shot04', 'oro'), ('shot05', 'oro')):
            nodes, scene = _graph(output / shot / 'graph.json')
            original, _ = _graph(self.source / shot / 'graph.json')
            root = nodes[who]
            hip = nodes[f'{who}--hip']
            scale = _value(root, 'scale', 0)
            for side, peer in (('near', 'far'), ('far', 'near')):
                with self.subTest(shot=shot, side=side):
                    leg = nodes[f'{who}--{side}_leg']
                    old_leg = original[f'{who}--{peer}_leg']
                    low, high = _envelope(leg['arm'])
                    plant_x = _value(root, 'x', 0) + scale * _value(old_leg, 'x', 0)
                    plant_y = _value(root, 'y', 0) + scale * _value(old_leg, 'y', 0)
                    samples = scene['duration'] * 96
                    for tick in range(samples + 1):
                        p = tick / samples
                        x, y = (_value(leg, axis, p) for axis in 'xy')
                        self.assertAlmostEqual(_value(root, 'x', p) - scale * x, plant_x)
                        self.assertAlmostEqual(_value(root, 'y', p) + scale * y, plant_y)
                        if side == 'near':
                            self.assertGreater(x, _value(nodes[f'{who}--far_leg'], 'x', p))
                        sx, sy = leg['arm']['shoulder']
                        radius = dist((sx + _value(hip, 'x', p), sy + _value(hip, 'y', p)), (x, y))
                        self.assertLessEqual(low, radius)
                        self.assertLessEqual(radius, high)

    def test_api_rejects_an_existing_output_or_a_copy_inside_the_source(self):
        before = _files(self.source)
        with self.assertRaisesRegex(FileExistsError, 'output already exists:'):
            retake(str(self.source), str(self.source))
        with self.assertRaisesRegex(ValueError, 'output must be outside the source project'):
            retake(self.source, self.source / 'retake')
        self.assertEqual(_files(self.source), before)
        self.assertFalse((self.source / 'retake').exists())

    def test_cli_rejects_a_link_nonregular_file_or_unknown_entry_without_publishing(self):
        cases = [('symlink', 'shot02/graph.json', 'not a regular file: shot02/graph.json'),
                 ('fifo', 'shot01/graph.json', 'not a regular file: shot01/graph.json'),
                 ('unknown', 'shot05/unrelated.txt', 'unexpected project entry: shot05/unrelated.txt')]
        for name, relative, message in cases:
            with self.subTest(name=name):
                source = self.scratch / f'input-{name}'
                shutil.copytree(self.source, source)
                output = self.scratch / f'output-{name}'
                path = source / relative
                if name == 'unknown':
                    path.write_text('not a sequence project file', encoding='utf-8')
                else:
                    path.unlink()
                    if name == 'symlink':
                        path.symlink_to(self.source / relative)
                    else:
                        os.mkfifo(path)
                before = [(p.relative_to(source), p.lstat()) for p in sorted(source.rglob('*'))]
                result = self._cli(source, output)
                self.assertEqual((result.returncode, result.stdout, result.stderr),
                                 (1, '', f'python3 -B -m examples.facing_parcel: error: {message}\n'))
                self.assertFalse(output.exists())
                self.assertEqual([(p.relative_to(source), p.lstat().st_size, p.lstat().st_mtime_ns)
                                  for p in sorted(source.rglob('*'))],
                                 [(p, info.st_size, info.st_mtime_ns) for p, info in before])


if __name__ == '__main__':
    unittest.main()
