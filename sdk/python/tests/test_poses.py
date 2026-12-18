import json
import unittest

from trazempo.character import CharacterDefinition
from trazempo.graph import SceneGraph, Template
from trazempo.rig import ProfileProportions, profile_character


SIDES = ('near', 'far')
CHANNELS = {
    'hip': ('x', 'y', 'rotation'), 'torso': ('rotation',), 'head': ('rotation',),
    **{f'arm.{side}.{suffix}': channels for side in SIDES for suffix, channels in (
        ('shoulder', ('x', 'y', 'rotation')), ('target', ('x', 'y')), ('hand', ('rotation',)))},
    **{f'leg.{side}.{suffix}': channels for side in SIDES for suffix, channels in (
        ('target', ('x', 'y')), ('boot', ('rotation',)))},
}


def hold(scene, actor, role, channel, value):
    scene.set_keyframes(actor.node_id(role), channel, [(0, value, 'hold')])


def node(scene, node_id):
    return next(node for node in scene.snapshot()['nodes'] if node['id'] == node_id)


class PoseTests(unittest.TestCase):
    def setUp(self):
        self.scene = SceneGraph(960, 720, duration=2, fps=24)
        self.definition = profile_character()
        self.source = self.definition.instantiate(self.scene, 'source')
        self.actor = self.definition.instantiate(self.scene, 'actor')

    def test_capture_authored_values_then_reuse_on_another_instance(self):
        from trazempo.poses import apply_pose, capture_pose

        defaults = ProfileProportions().neutral_targets()
        rest = capture_pose('rest', self.source)
        self.assertEqual({role: tuple(channels) for role, channels in rest.values.items()},
                         CHANNELS)
        for role, channels in rest.values.items():
            for channel, value in channels.items():
                track = node(self.scene, self.source.node_id(role)).get('motion', {}).get(channel)
                self.assertEqual(value, track[0][1] if track else 0)
        self.assertEqual(tuple(rest.values['leg.far.target'].values()), defaults['leg.far.target'])
        self.assertEqual(rest.values['arm.near.hand']['rotation'], 69)

        expected = {}
        for i, (role, channels) in enumerate(CHANNELS.items(), 1):
            expected[role] = {}
            for offset, channel in enumerate(channels, 1):
                value = i * 7 + offset / 4
                expected[role][channel] = value
                # A lone valid key is held at all times, regardless of its time and curve.
                self.scene.set_keyframes(self.source.node_id(role), channel, [(1.25, value, 'ease_in')])
        before = self.scene.to_json()
        captured = capture_pose('all controls', self.source)
        self.assertEqual(captured.values, expected)
        self.assertEqual(self.scene.to_json(), before)

        apply_pose(captured, self.actor)
        for role, channels in expected.items():
            for channel, value in channels.items():
                self.assertEqual(node(self.scene, self.actor.node_id(role))['motion'][channel],
                                 [[0, value, 'hold']])
                self.assertEqual(node(self.scene, self.source.node_id(role))['motion'][channel],
                                 [[.625, value, 'ease_in']])
        fresh = self.definition.instantiate(self.scene, 'fresh')
        self.assertEqual(capture_pose('rest', fresh), rest)

    def test_arm_selection_preserves_other_tracks_and_actors(self):
        from trazempo.poses import ARM_ROLES, apply_pose, capture_pose

        expected_roles = {role for role in CHANNELS if role.startswith('arm.')}
        self.assertEqual(set(ARM_ROLES), expected_roles)
        for role in expected_roles:
            for channel in CHANNELS[role]:
                hold(self.scene, self.source, role, channel, 27)
        pose = capture_pose('guard', self.source)
        for node_id, channel in ((self.actor.root_id, 'x'), (self.actor.node_id('face'), 'rotation'),
                                 (self.actor.node_id('leg.near.target'), 'y'),
                                 (self.actor.node_id('arm.far.target'), 'opacity'),
                                 (self.actor.node_id('arm.near.hand'), 'rotation')):
            self.scene.set_keyframes(node_id, channel, [(0, .25, 'ease_in'), (1, .75, 'hold')])
        self.actor.override(pose={'head': -12})  # Preserve the existing instance override.
        before = self.scene.snapshot()
        changed = {self.actor.node_id(role): role for role in expected_roles}
        apply_pose(pose, self.actor, roles=ARM_ROLES)
        after = self.scene.snapshot()
        self.assertEqual(len(after['nodes']), len(before['nodes']))
        for original, actual in zip(before['nodes'], after['nodes']):
            if original['id'] in changed:
                motion = original.setdefault('motion', {})
                motion.update({channel: [[0, 27, 'hold']] for channel in CHANNELS[changed[original['id']]]})
            self.assertEqual(actual, original)

    def test_missing_incompatible_and_invalid_selection_apply_nothing(self):
        from trazempo.poses import apply_pose, capture_pose

        hold(self.scene, self.source, 'hip', 'y', 42)
        pose = capture_pose('crouch', self.source)
        art = Template()
        hip = art.group('pelvis')
        torso = art.group('chest', parent=hip)
        head = art.arm('neck', parent=torso, shoulder=(0, 0), lengths=(15, 20), bend='clockwise')
        shoulder = art.group('scapula', parent=torso)
        wrist = art.leg('wrist', parent=shoulder, hip_offset=(0, 0), lengths=(15, 20), bend='clockwise')
        hand = art.group('hand', parent=wrist)
        art.set_socket(hand, 'upper')
        binding = {'hip': hip, 'torso': torso, 'arm.near.shoulder': shoulder,
                   'arm.near.target': wrist, 'arm.near.hand': hand}
        missing = CharacterDefinition(art, controls=binding).instantiate(self.scene, 'missing')
        bad = CharacterDefinition(art, controls=dict(binding, head=head)).instantiate(self.scene, 'bad')
        before = self.scene.to_json()
        for instance, roles, message in (
            (missing, ('hip', 'head'), "missing pose control 'head' on instance 'missing'"),
            (bad, ('hip', 'head'), "incompatible pose control 'head' on instance 'bad': expected a non-IK transform"),
            (bad, ('hip', 'arm.near.target'),
             "incompatible pose control 'arm.near.target' on instance 'bad': expected a shoulder-local arm target"),
            (bad, ('hip', 'arm.near.hand'),
             "incompatible pose control 'arm.near.hand' on instance 'bad': expected the 'wrist' socket"),
            (self.actor, ('hip', 'face.eye'), "unknown pose role 'face.eye'"),
            (self.actor, ('hip', 'hip'), "duplicate pose role 'hip'"),
        ):
            with self.subTest(message=message):
                with self.assertRaises(ValueError) as error:
                    apply_pose(pose, instance, roles=roles)
                self.assertEqual(str(error.exception), message)
                self.assertEqual(self.scene.to_json(), before)
        with self.assertRaises(ValueError) as error:
            capture_pose('incomplete', missing)
        self.assertEqual(str(error.exception), "missing pose control 'head' on instance 'missing'")
        self.assertEqual(self.scene.to_json(), before)
        # Unselected roles need not exist; only the semantic frame for a selected role is required.
        apply_pose(pose, missing, roles=('hip',))
        self.assertEqual(node(self.scene, missing.node_id('hip'))['motion']['y'], [[0, 42, 'hold']])

    def test_capture_rejects_multikey_or_empty_tracks_but_ignores_nonpose_animation(self):
        from trazempo.poses import capture_pose

        self.scene.set_keyframes(self.source.node_id('face'), 'x', [(0, 0, 'linear'), (1, 20, 'hold')])
        self.assertEqual(capture_pose('rest', self.source).values['hip']['x'], 0)
        role = 'leg.far.target'
        for keys, message in (
            ([(0, 30, 'hold'), (1, 31, 'hold')], 'has multiple keys; capture requires static tracks'),
            ([(0, 30, 'linear'), (1, 30, 'hold')], 'has multiple keys; capture requires static tracks'),
            ([], 'has an empty track'),
            ([(3, 30, 'hold')], 'has a key time outside the scene'),
        ):
            self.scene.set_keyframes(self.source.node_id(role), 'y', keys)
            before = self.scene.to_json()
            with self.subTest(keys=keys):
                with self.assertRaises(ValueError) as error:
                    capture_pose('not static', self.source)
                self.assertEqual(str(error.exception), f"pose control {role!r} channel 'y' {message}")
                self.assertEqual(self.scene.to_json(), before)

    def test_pose_is_immutable_and_roundtrips_as_canonical_strict_json(self):
        from trazempo.poses import Pose, capture_pose

        rest = capture_pose('répos', self.source)
        encoded = rest.to_json()
        data = json.loads(encoded)
        self.assertEqual(data, {'version': 1, 'name': 'répos', 'values': rest.values})
        self.assertEqual(encoded, json.dumps(data, sort_keys=True, separators=(',', ':'), allow_nan=False) + '\n')
        alternate_order = {'version': 1, 'values': dict(reversed(list(data['values'].items()))), 'name': 'répos'}
        loaded = Pose.from_json(json.dumps(alternate_order, ensure_ascii=False, indent=2))
        self.assertEqual(loaded, rest)
        self.assertEqual(loaded.to_json(), encoded)
        with self.assertRaises(AttributeError):
            loaded.name = 'changed'
        with self.assertRaises(TypeError):
            loaded.values['hip'] = {}
        with self.assertRaises(TypeError):
            loaded.values['hip']['x'] = 1
        detached = Pose(data['name'], data['values'])
        data['values']['hip']['x'] = 7
        self.assertEqual(detached.to_json(), encoded)

    def test_json_rejects_schema_and_value_errors(self):
        from trazempo.poses import Pose, capture_pose

        encoded = capture_pose('rest', self.source).to_json()
        for payload, message in (
            ('{', 'invalid pose JSON'),
            ('[]', 'pose JSON must contain exactly'),
            (encoded.replace('"version":1', '"version":true'), 'unsupported pose version'),
            (encoded.replace('"version":1', '"version":2'), 'unsupported pose version'),
            (encoded.replace('"name":"rest"', '"name":" "'), 'pose name must be a nonempty'),
            (encoded.replace('"name":"rest"', '"name":"\\ud800"'), 'pose name must be a nonempty'),
            (encoded.replace('"name":"rest"', '"name":"rest","extra":0'), 'pose JSON must contain exactly'),
            (encoded.replace('"name":"rest"', '"name":"bad","name":"rest"'), "duplicate pose JSON field 'name'"),
            (encoded.replace('"hip":', '"other":'), "missing pose role 'hip'"),
            (encoded.replace('"hip":', '"other":{},"hip":'), "unknown pose role 'other'"),
            (encoded.replace('"hip":{"rotation":0.0,', '"hip":{'), "pose role 'hip' must contain exactly"),
            (encoded.replace('"hip":{"rotation":0.0,', '"hip":{"rotation":0.0,"opacity":1,'),
             "pose role 'hip' must contain exactly"),
            (encoded.replace('"hip":{"rotation":0.0,', '"hip":{"rotation":1,"rotation":0.0,'),
             "duplicate pose JSON field 'rotation'"),
            *((encoded.replace('"hip":{"rotation":0.0,', f'"hip":{{"rotation":{bad},'),
               "pose control 'hip' channel 'rotation' must be a number in")
              for bad in ('true', '"5"', 'null', '1e500', '-3600.01', '3600.01')),
            (encoded.replace('"hip":{"rotation":0.0,', '"hip":{"rotation":NaN,'), 'invalid pose JSON constant'),
            (encoded.replace('"hip":{"rotation":0.0,"x":0.0,', '"hip":{"rotation":0.0,"x":10001,'),
             "pose control 'hip' channel 'x' must be a number in"),
        ):
            with self.subTest(message=message):
                with self.assertRaises(ValueError) as error:
                    Pose.from_json(payload)
                self.assertIn(message, str(error.exception))

    def test_courier_library_captures_rest_guard_and_crouch(self):
        from character_poses import capture_library
        from trazempo.poses import Pose

        library = capture_library(ProfileProportions(), self.definition)
        self.assertEqual(tuple(library), ('rest', 'guard', 'crouch'))
        rest, guard, crouch = library.values()
        for pose in (rest, guard, crouch):
            self.assertEqual(library[pose.name], Pose.from_json(pose.to_json()))
            for side in SIDES:
                self.assertEqual(pose.values[f'leg.{side}.target'], rest.values[f'leg.{side}.target'])
                self.assertEqual(pose.values[f'leg.{side}.boot'], {'rotation': 0})
        self.assertLess(rest.values['hip']['y'], guard.values['hip']['y'])
        self.assertLess(guard.values['hip']['y'], crouch.values['hip']['y'])
        self.assertNotEqual(rest.values['arm.near.target'], guard.values['arm.near.target'])
        self.assertNotEqual(guard.values['arm.near.target'], crouch.values['arm.near.target'])
