import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.body import body_template
from trazempo.graph import SceneGraph, Template


ARM = dict(shoulder=(0, 0), lengths=(22, 18), bend="clockwise")
LEG = dict(parent="hip", hip_offset=(2, 3), lengths=(25, 20), bend="counterclockwise")
PAIR_ERROR = r"^joint_limits must be two numbers with 0 <= min < max <= 180$"


def new_scene():
    return SceneGraph(160, 120, duration=1, fps=24)


def nodes_by_id(document):
    return {node["id"]: node for node in document["nodes"]}


class JointLimitTests(unittest.TestCase):
    def test_leg_preserves_legacy_arm_override(self):
        class Legacy(SceneGraph):
            def arm(self, node_id, *, parent, shoulder, lengths, bend, order):
                return super().arm(node_id, parent=parent, shoulder=shoulder,
                                   lengths=lengths, bend=bend, order=order)

        scene = Legacy(160, 120, duration=1, fps=24)
        reference = new_scene()
        for graph in (scene, reference):
            graph.group('hip')
            self.assertEqual(graph.leg('leg', **LEG), 'leg')
        self.assertEqual(scene.snapshot(), reference.snapshot())

    def test_arm_and_instantiated_leg_serialize_limits_inside_arm(self):
        scene = new_scene()
        arm = scene.arm("arm", **ARM, joint_limits=(0, 180), max_stretch=1)
        rig = Template()
        rig.group("hip")
        limits = [35.5, 142.25]
        leg = rig.leg("leg", **LEG, joint_limits=limits)
        limits[0] = 70
        ids = scene.instantiate(rig, "actor")
        nodes = nodes_by_id(json.loads(scene.to_json()))
        self.assertEqual(nodes[arm], {
            "id": "arm", "parent": None, "order": 0, "max_stretch": 1,
            "arm": {"shoulder": [0, 0], "lengths": [22, 18], "bend": "clockwise",
                    "joint_limits": [0, 180]},
        })
        self.assertEqual(nodes[ids[leg]], {
            "id": "actor--leg", "parent": "actor--hip", "order": 0, "parent_space_target": True,
            "arm": {"shoulder": [2, 3], "lengths": [25, 20], "bend": "counterclockwise",
                    "joint_limits": [35.5, 142.25]},
        })

    def test_invalid_bounds_do_not_insert_or_replace_a_controller(self):
        scene = new_scene()
        scene.group("hip")
        scene.arm("arm", **ARM)
        before = scene.to_json()
        for add, options in ((scene.arm, ARM), (scene.leg, LEG)):
            for limits in (30, (), [0], [0, 90, 180], {1: 2, 3: 4}, "09", b"09",
                           (False, 90), (0, True), ("0", 90), (0, None),
                           (float("nan"), 90), (0, float("nan")),
                           (float("-inf"), 90), (0, float("inf")),
                           (-0.001, 90), (0, 180.001), (0, 10**400), (90, 90), (90, 30)):
                with self.subTest(method=add.__name__, limits=limits):
                    with self.assertRaisesRegex(ValueError, PAIR_ERROR):
                        add("rejected", **options, joint_limits=limits)
                    self.assertEqual(scene.to_json(), before)

    def test_fixed_length_limits_and_elastic_extension_are_incompatible(self):
        scene = new_scene()
        before = scene.to_json()
        for cap in (1.001, 8):
            with self.subTest(cap=cap):
                with self.assertRaisesRegex(ValueError, r"^joint_limits cannot be combined with max_stretch > 1$"):
                    scene.arm("arm", **ARM, joint_limits=(0, 180), max_stretch=cap)
                self.assertEqual(scene.to_json(), before)
        arm = scene.arm("arm", **ARM, max_stretch=2.5)
        node = nodes_by_id(scene.snapshot())[arm]
        self.assertEqual(node["max_stretch"], 2.5)
        self.assertEqual(node["arm"], {"shoulder": [0, 0], "lengths": [22, 18], "bend": "clockwise"})

    def test_human_profile_defaults_and_independent_joint_overrides(self):
        scene = new_scene()
        for actor, options in (
            ("human", {"profile": "human", "leg_lengths": (25, 20)}),
            ("elbows", {"profile": "human", "leg_lengths": (25, 20), "elbow_limits": (10, 160)}),
            ("knees", {"profile": "human", "leg_lengths": (25, 20), "knee_limits": (20, 180)}),
            ("arms_only", {"profile": "human"}),
            ("custom", {"elbow_limits": (5, 150)}),
        ):
            scene.instantiate(body_template(**options), actor)
        nodes = nodes_by_id(scene.snapshot())
        for side, bend in (("left", "counterclockwise"), ("right", "clockwise")):
            for actor, elbow, knee in (
                ("human", [30, 175], [25, 178]),
                ("elbows", [10, 160], [25, 178]),
                ("knees", [30, 175], [20, 180]),
                ("arms_only", [30, 175], None),
                ("custom", [5, 150], None),
            ):
                with self.subTest(actor=actor, side=side):
                    self.assertEqual(nodes[f"{actor}--{side}_arm"]["arm"]["joint_limits"], elbow)
                    self.assertEqual(nodes[f"{actor}--{side}_arm"]["arm"]["bend"], bend)
                    leg = f"{actor}--{side}_leg"
                    if knee is None:
                        self.assertNotIn(leg, nodes)
                    else:
                        self.assertEqual(nodes[leg]["arm"]["joint_limits"], knee)
                        self.assertEqual(nodes[leg]["arm"]["bend"], bend)
        with self.assertRaisesRegex(ValueError, r"^profile must be 'human' or None$"):
            body_template(profile="unknown")

    def test_knee_override_requires_leg_lengths(self):
        for profile in (None, "human"):
            for limits in ((25, 170), (150, 10)):
                with self.subTest(profile=profile, limits=limits):
                    scene = new_scene()
                    before = scene.to_json()
                    with self.assertRaisesRegex(ValueError, r"^knee_limits requires leg_lengths$"):
                        scene.instantiate(body_template(profile=profile, knee_limits=limits), "actor")
                    self.assertEqual(scene.to_json(), before)

    def test_omitted_profile_and_limits_preserve_existing_controllers(self):
        scene = new_scene()
        scene.group("hip")
        leg = scene.leg("leg", **LEG)
        scene.set_leg_targets(leg, [(0, (8, 15), "hold")])
        scene.instantiate(body_template(leg_lengths=(25, 20)), "actor")
        nodes = nodes_by_id(scene.snapshot())
        self.assertEqual(nodes[leg], {
            "id": "leg", "parent": "hip", "order": 0, "parent_space_target": True,
            "arm": {"shoulder": [2, 3], "lengths": [25, 20], "bend": "counterclockwise"},
            "motion": {"x": [[0, 8, "hold"]], "y": [[0, 15, "hold"]]},
        })
        for side in ("left", "right"):
            for kind in ("arm", "leg"):
                self.assertNotIn("joint_limits", nodes[f"actor--{side}_{kind}"]["arm"])

    @unittest.skipUnless(os.environ.get("TRAZEMPO_JOINT_LIMITS_GRAPH"),
                         "set TRAZEMPO_JOINT_LIMITS_GRAPH to an updated validate_graph binary")
    def test_native_validator_accepts_the_published_profile(self):
        validator = Path(os.environ["TRAZEMPO_JOINT_LIMITS_GRAPH"]).absolute()
        scene = new_scene()
        scene.instantiate(body_template(profile="human", leg_lengths=(25, 20)), "actor")
        scene.arm("fixed", **ARM, joint_limits=(0, 180), max_stretch=1)
        with TemporaryDirectory() as scratch:
            project = scene.save(Path(scratch) / "limits", validator=validator)
            expected = scene.to_json().encode()
            self.assertEqual((project / "graph.json").read_bytes(), expected)
            result = subprocess.run([validator, project], capture_output=True)
            self.assertEqual((result.returncode, result.stdout, result.stderr), (0, b"", b""))
            self.assertEqual((project / "graph.json").read_bytes(), expected)
