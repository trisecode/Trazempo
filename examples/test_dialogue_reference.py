import importlib.util
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from trazempo.face import apply_face

from cast_v07 import build as build_cast


CLI = Path(__file__).with_name('dialogue_reference.py')
IDENTITIES = {
    'short': ('pip', 'swept-quiff', 'utility-romper'),
    'tall': ('vela', 'braided-crown', 'cutaway-tunic'),
    'broad': ('oro', 'brush-cut', 'foundry-cuirass'),
}


def nodes(snapshot):
    return {node['id']: node for node in snapshot['nodes']}


class DialogueReferenceTest(unittest.TestCase):
    def portrait_builder(self):
        self.assertIsNotNone(importlib.util.find_spec('dialogue_reference'),
                             'the SDK portrait example must be importable')
        from dialogue_reference import build
        return build

    def test_three_neutral_profiles_keep_original_editable_art(self):
        build = self.portrait_builder()
        for body, (name, hair, outfit) in IDENTITIES.items():
            with self.subTest(body=body):
                scene, actor = build(body, 1.25)
                source, _, source_actor = build_cast(body, animated=False)
                self.assertEqual(actor.root_id, name)
                self.assertEqual((scene.width, scene.height, scene.fps, scene.duration),
                                 (1920, 1080, 24, 1.25))
                graph, original = (nodes(s.snapshot()) for s in (scene, source))
                for part in (hair, outfit, 'profile'):
                    node = f'{name}--{name}-{part}'
                    self.assertEqual(graph[node]['shape'], original[node]['shape'])
                expected = {'eye': {'opacity': 1}, 'lid': {'opacity': 0},
                            'brow': {'y': 0, 'rotation': 0}, 'mouth': {'scale': 0},
                            'gaze': {'x': 0, 'y': 0}}
                for role, tracks in expected.items():
                    control = actor.node_id(f'face.{role}')
                    self.assertEqual(control, source_actor.node_id(f'face.{role}'))
                    self.assertEqual(graph[control]['motion'],
                                     {channel: [[0, value, 'hold']] for channel, value in tracks.items()})
                self.assertTrue(all(len(track) == 1 and track[0][0] == 0 and track[0][2] == 'hold'
                                    for node in graph.values() for track in node.get('motion', {}).values()))

    def test_mouth_keys_use_seconds_and_only_edit_the_selected_actor(self):
        build = self.portrait_builder()
        for body in IDENTITIES:
            with self.subTest(body=body):
                scene, actor = build(body, 2)
                other, _ = build(body, 2)
                before = other.to_json()
                neutral = nodes(scene.snapshot())
                apply_face(actor, mouth=[(0, 0), (.5, .75), (1.5, 0)])
                edited = nodes(scene.snapshot())
                control = actor.node_id('face.mouth')
                self.assertEqual({n for n in edited if neutral[n] != edited[n]}, {control})
                self.assertEqual(edited[control]['motion']['scale'],
                                 [[0, 0, 'linear'], [.25, .75, 'linear'], [.75, 0, 'hold']])
                self.assertEqual(other.to_json(), before)

    def test_cli_writes_validated_portraits_and_a_sheet_without_overwriting(self):
        with TemporaryDirectory(prefix='trazempo-dialogue-reference-test-') as scratch:
            output = Path(scratch) / 'portraits'
            command = [sys.executable, '-B', CLI, output, '--validator', os.environ['TRAZEMPO_GRAPH'],
                       '--renderer', os.environ['TRAZEMPO_GRAPH_FRAMES']]
            first = subprocess.run(command, capture_output=True, text=True, timeout=120)
            self.assertEqual((first.returncode, first.stdout, first.stderr),
                             (0, f'Saved 3 neutral 1080p24 portraits and {output / "contact-sheet.png"}\n', ''))
            paths = {p.relative_to(output): p.read_bytes() for p in output.rglob('*') if p.is_file()}
            self.assertEqual(set(paths), {Path(name, 'project', 'graph.json') for name, *_ in IDENTITIES.values()}
                             | {Path('contact-sheet.png')})
            for name, *_ in IDENTITIES.values():
                graph = json.loads(paths[Path(name, 'project', 'graph.json')])
                self.assertEqual((graph['canvas'], graph['fps'], graph['duration']),
                                 ({'width': 1920, 'height': 1080}, 24, 2 / 24))
                self.assertIn(f'{name}--face-mouth', nodes(graph))
            png = paths[Path('contact-sheet.png')]
            self.assertEqual(png[:8], b'\x89PNG\r\n\x1a\n')
            self.assertEqual(struct.unpack('>II', png[16:24]), (1936, 368))
            second = subprocess.run(command, capture_output=True, text=True, timeout=120)
            self.assertEqual((second.returncode, second.stdout, second.stderr),
                             (1, '', f'error: output already exists: {output}\n'))
            self.assertEqual({p.relative_to(output): p.read_bytes() for p in output.rglob('*') if p.is_file()},
                             paths)

    def test_cli_preserves_renderer_paths_and_searches_path_for_bare_names(self):
        with TemporaryDirectory(prefix='trazempo-dialogue-renderer-test-') as scratch:
            work = Path(scratch)
            bin_dir = work / 'bin'
            bin_dir.mkdir()
            name = 'portrait-test-renderer'
            relative = './' + name
            renderer = os.path.abspath(os.environ['TRAZEMPO_GRAPH_FRAMES'])
            for directory in (work, bin_dir):
                executable = directory / name
                executable.write_text('#!/bin/sh\nprintf "renderer: %s\\n" "$0" >&2\n'
                                      'exec "$PORTRAIT_NATIVE_RENDERER" "$@"\n', encoding='utf-8')
                executable.chmod(0o700)
            env = dict(os.environ, PORTRAIT_NATIVE_RENDERER=renderer,
                       PATH=os.pathsep.join((str(bin_dir), os.environ['PATH'])),
                       PYTHONPATH=os.pathsep.join(map(os.path.abspath, os.environ['PYTHONPATH'].split(os.pathsep))),
                       TRAZEMPO_GRAPH=os.path.abspath(os.environ['TRAZEMPO_GRAPH']))
            for label, option, default, invoked_as in (
                ('explicit', ('--renderer', relative), name, relative),
                ('environment', (), relative, relative),
                ('path', ('--renderer', name), renderer, str(bin_dir / name)),
                ('native-default', (), renderer, None),
            ):
                with self.subTest(source=label):
                    output = work / label
                    sheet = output / 'contact-sheet.png'
                    result = subprocess.run([sys.executable, '-B', CLI.resolve(), output, *option],
                                            cwd=work, env=dict(env, TRAZEMPO_GRAPH_FRAMES=default),
                                            capture_output=True, text=True, timeout=120)
                    stderr = f'renderer: {invoked_as}\n' * len(IDENTITIES) if invoked_as else ''
                    self.assertEqual((result.returncode, result.stdout, result.stderr),
                                     (0, f'Saved 3 neutral 1080p24 portraits and {sheet}\n', stderr))
                    self.assertTrue(sheet.is_file())


if __name__ == '__main__':
    unittest.main()
