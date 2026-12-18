"""Contract tests for the Solstice Works cast study and handoff."""

from functools import partial
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from cast_v07 import BODIES, CAST, FLOOR, ORIGIN, PANELS, build, stage_only, write_probe_manifest
from cast_v07_art import paint
from character_retarget import build as t6_build
from trazempo.rig import profile_character

ROOT = Path(__file__).resolve().parents[1]
VALIDATOR = ROOT / 'target/debug/examples/validate_graph'
CLI = (sys.executable, '-B', ROOT / 'examples/cast_v07.py')


def index(scene):
    return {node['id']: node for node in scene.snapshot()['nodes']}


class CastStudyTest(unittest.TestCase):
    def test_all_takes_keep_t6_curves_contacts_and_inspector_nodes(self):
        self.assertEqual(BODIES, ('short', 'tall', 'broad'))
        for body in BODIES:
            with self.subTest(body=body):
                scene, result, actor = build(body)
                old_scene, old, old_actor = t6_build(body)
                self.assertEqual((scene.width, scene.height, scene.fps), (1920, 1080, 24))
                self.assertEqual(round(scene.fps * scene.duration), 206)
                self.assertEqual(result.motion.score, old.motion.score)
                self.assertEqual(result.motion.proportions, old.motion.proportions)
                self.assertEqual(result.reused_actions, ('walk', 'run', 'brake', 'squat', 'rise', 'punch', 'recover'))
                self.assertEqual((result.issues, result.overrides), ((), ()))
                self.assertEqual(result.motion.flights, old.motion.flights)
                self.assertEqual(len(old.motion.contacts), len(result.motion.contacts))
                for earlier, now in zip(old.motion.contacts, result.motion.contacts):
                    self.assertEqual((now.action, now.role, now.start, now.end),
                                     (earlier.action, earlier.role, earlier.start, earlier.end))
                    self.assertAlmostEqual(now.point[0] - earlier.point[0], ORIGIN - 180, places=6)
                    self.assertAlmostEqual(now.point[1] - earlier.point[1], FLOOR - 625, places=6)
                prior, new = index(old_scene), index(scene)
                translated = {'hip', 'leg.near.target', 'leg.far.target'}
                self.assertEqual(len(old.motion.tracks), len(result.motion.tracks))
                for (role, channel, earlier), (role2, channel2, now) in zip(old.motion.tracks, result.motion.tracks):
                    self.assertEqual((role, channel), (role2, channel2))
                    self.assertEqual([t for t, v in earlier], [t for t, v in now])
                    delta = {'x': ORIGIN-180, 'y': FLOOR-625}[channel] if role in translated else 0
                    for (_, a), (_, b) in zip(earlier, now):
                        self.assertAlmostEqual(b-a, delta, places=6)
                    node = new[actor.node_id(role)]
                    self.assertEqual(node['motion'][channel], [[t/scene.duration, v, 'linear'] for t, v in now])
                for role in ('hip', 'torso', 'head', 'face', *(f'{kind}.{side}.{joint}'
                             for side in ('far', 'near') for kind, joints in
                             (('arm', ('target', 'shoulder', 'hand', 'palm')),
                              ('leg', ('target', 'boot', 'heel', 'toe'))) for joint in joints)):
                    a, b = prior[old_actor.node_id(role)], new[actor.node_id(role)]
                    self.assertEqual({k: v for k, v in a.items() if k not in ('id', 'parent', 'motion')},
                                     {k: v for k, v in b.items() if k not in ('id', 'parent', 'motion')})
                    self.assertEqual(a['parent'].replace(old_actor.root_id, actor.root_id), b['parent'])

    def test_far_sleeve_and_glove_are_behind_the_body_with_near_arm_in_front(self):
        for body in BODIES:
            with self.subTest(body=body):
                scene, _, actor = build(body)
                nodes = index(scene)

                def paint_order(parent):
                    for node in sorted((n for n in nodes.values() if n['parent'] == parent),
                                       key=lambda n: (n['order'], n['id'])):
                        yield node
                        yield from paint_order(node['id'])

                prefix = actor.root_id + '--'
                shapes = [n['id'].removeprefix(prefix) for n in paint_order(actor.root_id) if 'shape' in n]
                for sleeve in ('far', 'near'):
                    for piece in ('arm-shell', 'arm-light', 'arm-fold-low', 'arm-fold-high',
                                  'hand-fist', 'hand-knuckles', 'hand-cuff', 'hand-cuff-seam'):
                        self.assertIn(f'{sleeve}_{piece}', shapes)
                far = [i for i, name in enumerate(shapes) if name.startswith(('far_arm-', 'far_hand-'))]
                near = [i for i, name in enumerate(shapes) if name.startswith(('near_arm-', 'near_hand-'))]
                legs = [i for i, name in enumerate(shapes) if name.startswith(
                    ('far_leg-', 'near_leg-', 'far_boot-', 'near_boot-'))]
                outfit = shapes.index({'short': 'pip-utility-romper', 'tall': 'vela-cutaway-tunic',
                                       'broad': 'oro-foundry-cuirass'}[body])
                seat = shapes.index(f'{actor.root_id}-seat')
                silhouette = shapes.index(f'{actor.root_id}-profile')
                self.assertLess(max(far), min(*legs, outfit, seat, silhouette))
                self.assertLess(max(*legs, outfit, seat), min(near))

    def test_rear_art_links_to_the_original_controls_without_duplicating_tracks_or_ik(self):
        for body in BODIES:
            with self.subTest(body=body):
                scene, _, actor = build(body)
                nodes = index(scene)
                parent = actor.node_id('hip')
                for role, local in (('torso', 'rear_torso'), ('arm.far.shoulder', 'rear_shoulder'),
                                    ('arm.far.target', 'rear_arm'), ('arm.far.hand', 'rear_hand')):
                    original = nodes[actor.node_id(role)]
                    mirror = nodes[f'{actor.root_id}--{local}']
                    self.assertEqual(mirror['parent'], parent)
                    self.assertEqual(mirror, dict(id=mirror['id'], parent=parent,
                                                  order=0 if role == 'torso' else original['order'],
                                                  visual_link=original['id']))
                    parent = mirror['id']
                prefix = actor.root_id + '--'
                for node in nodes.values():
                    for piece in ('arm', 'hand'):
                        if node['id'].startswith(f'{prefix}far_{piece}-'):
                            self.assertEqual(node['parent'], f'{prefix}rear_{piece}')

    def test_each_placed_depth_branch_links_only_within_its_instance(self):
        scene = stage_only()
        definition = profile_character(paint=partial(paint, who='pip', rear_arm=True))
        a = definition.instantiate(scene, 'a')
        b = definition.instantiate(scene, 'b')
        a.override(pose={'arm.far.hand': -15})
        nodes = index(scene)
        for actor, angle in ((a, -15), (b, 92)):
            hand = actor.node_id('arm.far.hand')
            self.assertEqual(nodes[f'{actor.root_id}--rear_hand']['visual_link'], hand)
            self.assertEqual(nodes[hand]['motion']['rotation'], [[0, angle, 'hold']])
        self.assertEqual(sum('visual_link' in n for n in nodes.values()), 8)

    def test_painter_without_depth_opt_in_keeps_original_art_mounts(self):
        scene = stage_only()
        actor = profile_character(paint=partial(paint, who='pip')).instantiate(scene, 'pip')
        nodes = index(scene)
        self.assertEqual(nodes['pip--far_arm-shell']['parent'], actor.node_id('arm.far.target'))
        self.assertEqual(nodes['pip--far_hand-fist']['parent'], actor.node_id('arm.far.hand'))
        self.assertFalse(any(node.startswith('pip--rear_') for node in nodes))

    def test_face_acting_is_local_to_each_original_portrait(self):
        signatures = set()
        for body, names in {
            'short': ('pip-swept-quiff', 'pip-utility-romper', 'pip-spring-shoe'),
            'tall': ('vela-braided-crown', 'vela-cutaway-tunic', 'vela-riding-boot'),
            'broad': ('oro-brush-cut', 'oro-foundry-cuirass', 'oro-steel-toe'),
        }.items():
            with self.subTest(body=body):
                scene, motion, actor = build(body)
                neutral, neutral_motion, _ = build(body, animated=False)
                self.assertEqual(motion, neutral_motion)
                a, b = index(neutral), index(scene)
                self.assertEqual(a.keys(), b.keys())
                self.assertEqual({i for i in b if a[i] != b[i]},
                                 {actor.node_id('face.'+role) for role in ('eye', 'lid', 'brow', 'mouth', 'gaze')})
                root = actor.root_id
                self.assertTrue(all(f'{root}--{name}' in b for name in (*names[:2], 'near_boot-'+names[2])))
                self.assertTrue(all(not i.startswith(f'{root}--') for i in index(stage_only())))
                cues = CAST[body].cues
                def values(role, channel):
                    return {round(t * 206): val for t, val, _ in b[actor.node_id('face.'+role)]['motion'][channel]}
                self.assertEqual(values('eye', 'opacity')[cues.blink], 0)
                self.assertEqual(values('lid', 'opacity')[cues.blink], 1)
                self.assertGreater(values('gaze', 'x')[cues.look], 0)
                self.assertGreater(values('brow', 'rotation')[cues.effort], 0)
                self.assertLess(values('brow', 'rotation')[cues.surprise], 0)
                self.assertLess(values('mouth', 'scale')[cues.effort], values('mouth', 'scale')[cues.surprise])
                signatures.add((cues, tuple(values('brow', 'rotation').items())))
        self.assertEqual(len(signatures), 3)

    def test_manifest_resolves_every_landmark_in_each_take(self):
        schedule = None
        for body in BODIES:
            scene, result, actor = build(body)
            with TemporaryDirectory(prefix='cast-manifest-test-') as scratch:
                sidecar = Path(scratch) / 'contacts.tsv'
                write_probe_manifest(sidecar, result.motion, actor)
                rows = [line.split('\t') for line in sidecar.read_text().splitlines()]
            self.assertEqual(rows[0], ['scene', str(scene.duration), str(FLOOR)])
            self.assertEqual({r[1]: int(r[2]) for r in rows if r[0] == 'panel' and r[1] in PANELS}, dict(PANELS))
            span_rows = [r for r in rows if r[0] == 'span']
            self.assertEqual([r[1] for r in span_rows], list(result.reused_actions))
            self.assertEqual(sum(r[0] == 'join' for r in rows), 10)
            self.assertEqual(sum(r[0] == 'limb' for r in rows), 4)
            self.assertEqual(sum(r[0] == 'flight' for r in rows), 2)
            self.assertEqual(sum(r[0] == 'node' for r in rows), 21)
            self.assertTrue(all(r[2] in index(scene) for r in rows if r[0] in ('limb', 'node')))
            contacts = [r for r in rows if r[0] == 'contact']
            self.assertEqual(len(contacts), 37)
            for row, c in zip(contacts, result.motion.contacts):
                self.assertEqual(row, list(map(str, ('contact', c.action, c.role, actor.node_id(c.role),
                                                    *c.point, c.start, c.end))))
            this = [r for r in rows if r[0] in ('span', 'join', 'panel', 'flight')]
            self.assertEqual(this, schedule or this)
            schedule = this

    def test_cli_writes_new_projects_and_refuses_to_replace_them(self):
        with TemporaryDirectory(prefix='cast-study-test-') as scratch:
            path = Path(scratch) / 'new' / 'studies'
            command = (*CLI, path, '--validator', VALIDATOR)
            result = subprocess.run(command, capture_output=True, text=True, timeout=30)
            self.assertEqual((result.returncode, result.stdout, result.stderr),
                             (0, 'Saved 3 cast studies (206 frames each at 1080p24).\n', ''))
            self.assertEqual(sorted(p.name for p in path.iterdir()), sorted(BODIES))
            original = {}
            for body in BODIES:
                take = path / body
                self.assertEqual(sorted(p.name for p in take.iterdir()), ['contacts.tsv', 'project'])
                graph = take / 'project/graph.json'
                snapshot = json.loads(graph.read_text())
                self.assertEqual(snapshot['canvas'], {'width': 1920, 'height': 1080})
                self.assertEqual(sum('visual_link' in node for node in snapshot['nodes']), 4)
                original[graph] = graph.read_bytes()
                original[take / 'contacts.tsv'] = (take / 'contacts.tsv').read_bytes()
            result = subprocess.run(command, capture_output=True, text=True, timeout=30)
            self.assertEqual((result.returncode, result.stdout, result.stderr),
                             (1, '', f'error: output already exists: {path}\n'))
            self.assertEqual({p: p.read_bytes() for p in original}, original)
