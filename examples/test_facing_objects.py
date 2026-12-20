"""Offline CLI and project-copy contracts for the v0.11 facing retake."""

import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from . import objects_showcase as showcase


class FacingObjects(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        timeline = showcase.AudioTimeline()
        for track in ('ambience', 'music', 'effects', 'voice'):
            timeline.add_track(track, track)
        scene, edits, _, actors = showcase.build_showcase(showcase.Dialogue(), timeline)
        tracks = showcase._seconds_tracks(scene)
        cls.graph = json.loads(scene.to_json())
        # This timestamp does not round-trip exactly through seconds. It must
        # not drift in an untouched channel even if the graph is reserialized.
        next(n for n in cls.graph['nodes'] if n['id'] == 'pip')['motion']['scale'].append(
            [0.007, 2.0, 'hold'])
        cls.edits = {'version': 3, 'nodes': edits}
        cls.contacts = showcase._contacts_document(
            scene, tracks, actors, showcase._contact_windows(tracks, actors))

    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.scratch = Path(scratch.name)
        self.source = self.scratch / 'source'
        self.source.mkdir()
        self.output = self.scratch / 'retake'
        self.asset = Path('audio-assets') / ('a' * 64 + '.wav')
        files = {'graph.json': self.graph, 'graph-edits.json': self.edits,
                 'contacts.json': self.contacts, 'audio.json': {
                     'version': 1, 'sample_rate': 48000, 'tracks': [], 'clips': [],
                     'assets': [{'id': 'dialogue', 'prepared_sha256': 'a' * 64, 'sample_frames': 1}],
                 }}
        for name, document in files.items():
            (self.source / name).write_text(json.dumps(document, indent=2), encoding='utf-8')
        (self.source / self.asset.parent).mkdir()
        (self.source / self.asset).write_bytes(b'original prepared WAV bytes')
        self.before = self.files(self.source)

    @staticmethod
    def files(root):
        return {p.relative_to(root): p.read_bytes() for p in root.rglob('*')
                if not p.is_symlink() and p.is_file()}

    def run_cli(self, source=None, output=None):
        return subprocess.run([sys.executable, '-B', '-m', 'examples.facing_objects',
                               source or self.source, output or self.output],
                              capture_output=True, text=True, timeout=30)

    def test_case_alias_cannot_nest_a_copy_in_the_source(self):
        import shutil
        with TemporaryDirectory() as folder:
            src = Path(folder).resolve() / 'project'
            shutil.copytree(self.source, src)
            alias = src.with_name('PROJECT')
            if not alias.exists() or not alias.samefile(src):
                self.skipTest('requires case-insensitive filesystem')
            result = self.run_cli(src, alias / 'nested')
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout, '')
            self.assertIn('output must be outside the source project', result.stderr)
            self.assertFalse((src / 'nested').exists())

    def test_cli_rebases_only_the_two_rigs_and_copies_only_project_files(self):
        (self.source / 'take.mp4').write_bytes(b'not part of a project')
        (self.source / self.asset.parent / ('b' * 64 + '.wav')).symlink_to(self.source / self.asset)
        (self.source / self.asset.parent / ('c' * 64 + '.wav')).write_bytes(b'unlisted')
        source_before = self.files(self.source)
        run = self.run_cli()
        self.assertEqual((run.returncode, run.stdout, run.stderr),
                         (0, f'Saved retake: {self.output}\n', ''))
        copied = self.files(self.output)
        self.assertEqual(copied.keys(), self.before.keys())
        self.assertFalse(any(p.is_symlink() for p in self.output.rglob('*')))
        take = json.loads(copied.pop(Path('graph.json')))
        self.assertEqual(copied, {p: data for p, data in self.before.items() if p != Path('graph.json')})
        self.assertEqual(self.files(self.source), source_before)
        self.assertEqual({k: v for k, v in take.items() if k != 'nodes'},
                         {k: v for k, v in self.graph.items() if k != 'nodes'})
        self.assertEqual([n['id'] for n in take['nodes']], [n['id'] for n in self.graph['nodes']])
        nodes = {n['id']: n for n in self.graph['nodes']}
        retake_nodes = {n['id']: n for n in take['nodes']}
        for who in ('vela', 'oro'):
            self.assertEqual(retake_nodes[who], dict(nodes[who], facing={'initial': 'left', 'turns': []}))
            for side in ('near', 'far'):
                leg = f'{who}--{side}_leg'
                self.assertEqual(retake_nodes[leg]['motion']['y'], nodes[leg]['motion']['y'])
                before_x, after_x = nodes[leg]['motion']['x'], retake_nodes[leg]['motion']['x']
                self.assertEqual(len(before_x), len(after_x))
                self.assertGreater(retake_nodes[leg]['arm']['shoulder'][0] * after_x[0][1], 0,
                                   f'{leg} crosses the other leg behind the hip')
                for before, after in zip(before_x, after_x):
                    self.assertAlmostEqual(after[0], before[0])
                    self.assertEqual(after[1:], [-before[1], before[2]])
        for node_id, node in nodes.items():
            if node_id not in ('vela', 'oro') and not node_id.startswith(('vela--', 'oro--', 'front-oro--')):
                self.assertEqual(retake_nodes[node_id], node, node_id)
        for node_id in ('vela--head', 'oro--head', 'vela--face-iris', 'oro--face-iris'):
            self.assertEqual(retake_nodes[node_id], nodes[node_id])

    def test_api_refuses_existing_or_nested_output_without_writing(self):
        from .facing_objects import retake

        for output, error, message in (
            (self.source, FileExistsError, 'File exists'),
            (self.source / 'child', ValueError, 'output must be outside the source project'),
        ):
            with self.subTest(output=output):
                with self.assertRaisesRegex(error, message):
                    retake(self.source, output)
                self.assertEqual(self.files(self.source), self.before)
                if output != self.source:
                    self.assertFalse(output.exists())

    def test_cli_rejects_symlinks_for_known_project_files(self):
        for relative in (Path('graph.json'), Path('graph-edits.json'), Path('contacts.json'),
                         Path('audio.json'), self.asset.parent, self.asset):
            with self.subTest(relative=relative), TemporaryDirectory(dir=self.scratch) as case:
                root = Path(case)
                source = root / 'source'
                source.mkdir()
                for file, data in self.before.items():
                    target = source / file
                    target.parent.mkdir(exist_ok=True)
                    target.write_bytes(data)
                selected = source / relative
                moved = selected.rename(root / 'elsewhere')
                selected.symlink_to(moved, target_is_directory=moved.is_dir())
                source_before = self.files(source)
                run = self.run_cli(source=source)
                kind = 'directory' if moved.is_dir() else 'file'
                self.assertEqual((run.returncode, run.stdout, run.stderr),
                                 (1, '', f'facing_objects: {relative}: expected a regular {kind}\n'))
                self.assertFalse(self.output.exists())
                self.assertEqual(self.files(source), source_before)
                self.assertEqual(selected.readlink(), moved)
        self.assertEqual(self.files(self.source), self.before)
