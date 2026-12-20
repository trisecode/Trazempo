import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.camera import Camera2D
from trazempo.face import apply_face, paint_profile_features
from trazempo.graph import SceneGraph, rect
from trazempo.props import HAND_POSES, PropDefinition, apply_hand_pose
from trazempo.rig import ProfileProportions, profile_character
from trazempo.sequence import Sequence


EXIT, ENTRY = .75, .5
WIDTH, HEIGHT, FPS = 520, 520, 4
GREEN, BLUE = (0, 255, 0, 255), (0, 0, 255, 255)
PAIRS = [('arrival', 'reverse'), ('carried-box', 'parcel-box'), ('old-mark', 'new-mark')]


def _paint(art, roles, _):
    art.shape('glove', rect((-2, -2), (4, 4), fill=GREEN), parent=roles['arm.near.hand'])
    art.shape('sole', rect((-2, -2), (4, 4), fill=BLUE), parent=roles['leg.near.heel'])
    art.group('glove-mount', parent=roles['torso'], visual_link=roles['arm.near.shoulder'])
    return paint_profile_features(art, roles['face'])


def _stage(outgoing, *, proportions=ProfileProportions(), box_width=64):
    graph = SceneGraph(WIDTH, HEIGHT, duration=2 if outgoing else 3, fps=FPS)
    graph.group('world')
    actor = profile_character(proportions, paint=_paint).instantiate(
        graph, 'arrival' if outgoing else 'reverse', parent='world', order=1)
    box = PropDefinition('box', width=box_width, height=32).instantiate(
        graph, 'carried' if outgoing else 'parcel', at=(354.72, 175.28) if outgoing else (460, 100),
        parent='world')
    mark = graph.group('old-mark' if outgoing else 'new-mark')
    unrelated = graph.group('extra')
    graph.set_keyframes(unrelated, 'x', [(0, 1 if outgoing else 2, 'hold')])
    wrist = actor.node_id('arm.near.target')
    if outgoing:
        graph.set_keyframes(actor.root_id, 'x', [(0, 251, 'ease_in'), (1, 267, 'hold')])
        graph.set_keyframes(actor.root_id, 'y', [(0, 200, 'ease_in_out'), (1.5, 220, 'hold')])
        graph.set_keyframes(box.root_id, 'y', [(0, 160.28, 'ease_out'), (1.5, 180.28, 'hold')])
        graph.set_keyframes(wrist, 'x', [(0, 60, 'hold'), (EXIT, 120, 'hold')])
        graph.set_keyframes(wrist, 'y', [(0, 80, 'hold')])
        apply_hand_pose(graph, actor, 'near', 'open', 0)
        apply_hand_pose(graph, actor, 'near', 'grip', EXIT)
        graph.set_leg_targets(actor.node_id('leg.near.target'), [(0, (50, 235), 'hold')])
        graph.set_keyframes(actor.node_id('leg.near.boot'), 'rotation', [(0, 15, 'hold')])
        graph.set_keyframes(f'{actor.root_id}--glove', 'scale', [(0, 1.5, 'hold')])
        apply_face(actor, eye=[(0, 1), (1.5, .5)], brow=[(0, 1)], mouth=[(0, .6)])
        graph.set_keyframes(mark, 'rotation', [(0, 0, {'bezier': [0, 0, 1, 0]}), (1.5, 80, 'hold')])
    else:
        graph.set_keyframes(actor.root_id, 'y', [(0, 170, 'hold')])
        graph.set_keyframes(actor.root_id, 'x', [(0, 140, 'hold'), (ENTRY, 100, 'ease_out'), (2, 180, 'hold')])
        graph.set_keyframes(actor.root_id, 'opacity', [(0, .5, 'hold'), (1, .25, 'hold')])
        graph.set_keyframes(box.root_id, 'x', [(1, 445, {'bezier': [0, 0, 1, 1]}), (2, 415, 'hold')])
    return graph, actor, box, mark


def _nodes(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


class ContinuityTests(unittest.TestCase):
    def setUp(self):
        from trazempo.continuity import transfer_continuity

        self.transfer = transfer_continuity
        self.source, self.onscreen, self.carried, _ = _stage(True)
        self.incoming, self.reverse, self.parcel, self.mark = _stage(False)

    def transfer_cut(self, pairs=PAIRS, **times):
        return self.transfer(self.source, self.incoming, pairs,
                             **({'exit_time': EXIT, 'entry_time': ENTRY} | times))

    def test_bakes_cut_pose_and_preserves_incoming_keys_and_originals(self):
        before = self.source.to_json(), self.incoming.to_json()
        result = self.transfer_cut()
        self.assertIsInstance(result, SceneGraph)
        self.assertIsNot(result, self.incoming)
        original, baked = _nodes(self.incoming), _nodes(result)
        t = ENTRY / self.incoming.duration
        root, prop = baked[self.reverse.root_id]['motion'], baked[self.parcel.root_id]['motion']
        self.assertEqual(root['x'], [[0, 140, 'hold'], [t, 260, 'ease_out'], [2/3, 180, 'hold']])
        self.assertEqual(root['y'], [[0, 170, 'hold'], [t, 210, 'linear']])
        self.assertEqual(root['opacity'], [[0, .5, 'hold'], [t, 1, 'linear'], [1/3, .25, 'hold']])
        self.assertEqual(prop['x'], [[t, 354.72, 'linear'], *original[self.parcel.root_id]['motion']['x']])
        self.assertAlmostEqual(prop['y'][-1][1], 175.28)
        self.assertEqual(baked[self.mark]['motion']['rotation'], [[t, 10, 'linear']])
        for control, channel, value in [
            ('arm.near.target', 'x', 120), ('arm.near.target', 'y', 80),
            ('arm.near.hand', 'rotation', HAND_POSES['grip']['wrist_pitch']),
            ('leg.near.target', 'x', 50), ('leg.near.target', 'y', 235),
            ('leg.near.boot', 'rotation', 15), ('face.eye', 'opacity', .75),
            ('face.lid', 'opacity', .25), ('face.brow', 'rotation', -14), ('face.mouth', 'scale', .6),
        ]:
            with self.subTest(control=control, channel=channel):
                track = baked[self.reverse.node_id(control)]['motion'][channel]
                self.assertEqual([key for key in track if key[0] == t], [[t, value, 'linear']])
        self.assertEqual(baked['reverse--glove']['motion']['scale'], [[t, 1.5, 'linear']])
        self.assertEqual(baked['reverse--glove-mount'], original['reverse--glove-mount'])
        self.assertEqual(set(baked), set(original))
        self.assertEqual(baked['extra'], original['extra'])
        self.assertEqual(baked['world'], original['world'])
        result.set_keyframes('extra', 'x', [(0, 3, 'hold')])
        self.assertEqual((self.source.to_json(), self.incoming.to_json()), before)

    def test_native_cut_matches_with_independent_cameras_and_no_implicit_transfer(self):
        def exposure(scene, name, frame):
            project = scene.save(root / name, validator=os.environ['TRAZEMPO_GRAPH'])
            run = subprocess.run([os.environ['TRAZEMPO_GRAPH_FRAMES'], project], capture_output=True)
            stride = WIDTH * HEIGHT * 4
            self.assertEqual((run.returncode, len(run.stdout), run.stderr),
                             (0, int(scene.duration * FPS) * stride, b''))
            return run.stdout[frame*stride:(frame+1)*stride]

        def pixel(image, x, y):
            start = (y * WIDTH + x) * 4
            return tuple(image[start:start+4])

        with TemporaryDirectory() as scratch:
            root = Path(scratch)
            outgoing_view = Camera2D().apply(self.source, roots=['world'])
            incoming_camera = Camera2D(screen_anchor=[(0, (8, 6), 'hold')])
            source_frame = exposure(outgoing_view, 'out', int(EXIT * FPS))
            unbound_frame = exposure(incoming_camera.apply(self.incoming, roots=['world']), 'unbound', int(ENTRY * FPS))
            unrelated_project = root / 'unbound' / 'graph.json'
            original_project = unrelated_project.read_bytes()
            sequence = Sequence(WIDTH, HEIGHT, FPS)
            sequence.add_shot('out', 'out', 3, 4)
            sequence.add_shot('unbound', 'unbound', 2, 3)
            sequence.save(root, validator=os.environ['TRAZEMPO_GRAPH'])
            self.assertEqual(Sequence.open(root, validator=os.environ['TRAZEMPO_GRAPH']).snapshot(), sequence.snapshot())
            self.assertEqual(unrelated_project.read_bytes(), original_project)
            baked_frame = exposure(incoming_camera.apply(self.transfer_cut(), roots=['world']), 'baked', int(ENTRY * FPS))
        # The outgoing wrist is over the right box handle; the sole is visible.
        self.assertEqual(pixel(source_frame, 386, 159), GREEN)
        self.assertIn(bytes(BLUE), source_frame)
        self.assertNotEqual(pixel(unbound_frame, 394, 165), GREEN)
        self.assertEqual(pixel(baked_frame, 394, 165), GREEN)
        for y in range(HEIGHT - 6):
            x0 = (y * WIDTH) * 4
            x1 = ((y + 6) * WIDTH + 8) * 4
            size = (WIDTH - 8) * 4
            self.assertEqual(source_frame[x0:x0+size], baked_frame[x1:x1+size], f'row {y}')

    def test_rejects_bad_bindings_without_touching_either_scene(self):
        before = self.source.to_json(), self.incoming.to_json()
        for pairs, message in [
            ([('does-not-exist', 'reverse')], 'missing continuity prefix'),
            ([('arrival', 'reverse'), ('arrival--near_arm', 'reverse--near_arm')], 'overlapping continuity bindings'),
            ([('old-mark', 'new-mark'), ('old-mark', 'extra')], 'overlapping continuity bindings'),
            ([('old-mark', 'new-mark'), ('extra', 'new-mark')], 'overlapping continuity bindings'),
            ([('arrival', 'parcel-box')], 'different node suffixes'),
        ]:
            with self.subTest(pairs=pairs), self.assertRaisesRegex(ValueError, message):
                self.transfer_cut(pairs)
            self.assertEqual((self.source.to_json(), self.incoming.to_json()), before)

    def test_rejects_incompatible_rig_grip_geometry_and_parent_frame(self):
        for options, changed_node in [
            ({'proportions': ProfileProportions(arm_lengths=(103, 96))}, 'reverse--far_arm'),
            ({'box_width': 65}, 'parcel-box-body'),
        ]:
            with self.subTest(options=options):
                self.incoming, _, _, _ = _stage(False, **options)
                before = self.source.to_json(), self.incoming.to_json()
                with self.assertRaisesRegex(ValueError, 'incompatible continuity node .*' + changed_node):
                    self.transfer_cut()
                self.assertEqual((self.source.to_json(), self.incoming.to_json()), before)
        self.incoming.set_keyframes('world', 'x', [(0, 10, 'hold')])
        before = self.source.to_json(), self.incoming.to_json()
        with self.assertRaisesRegex(ValueError, 'unbound parent frame'):
            self.transfer_cut(PAIRS[:1])
        self.assertEqual((self.source.to_json(), self.incoming.to_json()), before)

    def test_times_must_be_in_scene_and_empty_bindings_leave_a_detached_graph(self):
        before = self.source.to_json(), self.incoming.to_json()
        for times in ({'exit_time': -.25}, {'exit_time': True}, {'entry_time': 3.1}, {'entry_time': float('nan')}):
            with self.subTest(times=times), self.assertRaisesRegex(ValueError, 'time must be within its scene'):
                self.transfer_cut(**times)
            self.assertEqual((self.source.to_json(), self.incoming.to_json()), before)
        clone = self.transfer_cut([], exit_time=self.source.duration, entry_time=0)
        self.assertEqual(clone.to_json(), before[1])
        self.assertIsNot(clone, self.incoming)
