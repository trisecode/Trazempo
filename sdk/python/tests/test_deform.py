import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.graph import GraphError, SceneGraph, Template, path, rect, stroke


ANCHORS = ("upper", "forearm", "forearm", "wrist", "forearm", "upper")


def outline(elbow):
    return [
        {"op": "move_to", "to": [0, -3]},
        {"op": "cubic_to", "control1": [-4, -3], "control2": [4, elbow], "to": [0, -2]},
        {"op": "quad_to", "control": [0, 3], "to": [0, 3]},
        {"op": "close"},
    ]


def sleeve_in(nodes, *, parent_is_arm=True, drawable=None):
    if parent_is_arm:
        arm = nodes.arm("arm", shoulder=(8, 8), lengths=(8, 6), bend="clockwise")
        nodes.set_keyframes(arm, "x", [(0, 20, "hold")])
        nodes.set_keyframes(arm, "y", [(0, 8, "hold")])
    else:
        arm = nodes.group("arm")
    if drawable is None:
        drawable = path(outline(-3), fill=(54, 92, 130, 255), stroke=stroke((28, 40, 62, 255), 1))
    return nodes.shape("sleeve", drawable, parent=arm)


class DeformTests(unittest.TestCase):
    def setUp(self):
        self.validator = Path(os.environ["TRAZEMPO_GRAPH"])
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)

    def validate(self, directory, outcome=(0, b"", b"")):
        result = subprocess.run([self.validator, directory], capture_output=True)
        self.assertEqual((result.returncode, result.stdout, result.stderr), outcome)

    def test_template_instances_copy_bends_and_can_override_anchors_only(self):
        actor = Template()
        sleeve = sleeve_in(actor)
        anchors, angles, bent = list(ANCHORS), [0, 180], outline(-7)
        actor.set_deform(sleeve, iter(anchors), bend_angles=angles, bend_commands=iter(bent))
        anchors[0], angles[0], bent[1]["control2"][1] = "wrist", 90, 999

        scene = SceneGraph(64, 64, duration=2, fps=24)
        left = scene.instantiate(actor, "left")
        right = scene.instantiate(actor, "right")
        self.assertEqual(left, {"arm": "left--arm", "sleeve": "left--sleeve"})
        self.assertEqual(right, {"arm": "right--arm", "sleeve": "right--sleeve"})
        override = ("upper", "upper", "forearm", "wrist", "forearm", "upper")
        scene.set_deform(left[sleeve], override)
        actor.set_deform(sleeve, ANCHORS)

        def sleeves(document):
            return {node["id"]: node for node in document["nodes"] if "shape" in node}

        detached = scene.snapshot()
        sleeves(detached)[right[sleeve]]["deform"]["bend"]["commands"][0]["to"][0] = 999
        published = scene.save(self.root / "twins", validator=self.validator)
        self.validate(published)
        self.assertEqual((published / "graph.json").read_bytes(), scene.to_json().encode())
        shape = {
            "geometry": {"kind": "path", "commands": outline(-3)},
            "fill": [54, 92, 130, 255], "stroke": {"color": [28, 40, 62, 255], "width": 1},
        }
        self.assertEqual(sleeves(scene.snapshot()), {
            left[sleeve]: {"id": left[sleeve], "parent": left["arm"], "order": 0, "shape": shape,
                           "deform": {"anchors": list(override)}},
            right[sleeve]: {"id": right[sleeve], "parent": right["arm"], "order": 0, "shape": shape,
                            "deform": {"anchors": list(ANCHORS),
                                       "bend": {"angles": [0, 180], "commands": outline(-7)}}},
        })

    def test_incomplete_bend_arguments_leave_existing_deformation_unchanged(self):
        scene = SceneGraph(64, 64, duration=2, fps=24)
        sleeve = sleeve_in(scene)
        scene.set_deform(sleeve, ANCHORS)
        before = scene.to_json()
        for options in ({"bend_angles": (20, 120)}, {"bend_commands": outline(-7)}):
            with self.subTest(options=options):
                with self.assertRaises(ValueError) as caught:
                    scene.set_deform(sleeve, reversed(ANCHORS), **options)
                self.assertEqual(str(caught.exception), "pass bend_angles and bend_commands together")
                self.assertEqual(scene.to_json(), before)
                self.assertEqual(list(self.root.iterdir()), [])

    def test_invalid_deformations_are_rejected_without_publishing(self):
        cases = [
            ({"parent_is_arm": False}, False, ANCHORS, (20, 120), outline(-7),
             "requires a direct parent with an arm"),
            ({}, True, ANCHORS, (20, 120), outline(-7), "cannot be combined with socket"),
            ({"drawable": rect((0, 0), (1, 1), fill=(0, 0, 0, 255))}, False, ANCHORS,
             (20, 120), outline(-7), "requires a path shape"),
            ({}, False, ANCHORS[:-1], (20, 120), outline(-7), "requires one anchor per path point"),
            ({}, False, ANCHORS + ("wrist",), (20, 120), outline(-7),
             "requires one anchor per path point"),
            *[({}, False, ANCHORS, angles, outline(-7), "angles must satisfy 0 <= start < end <= 180")
              for angles in ((-1, 120), (20, 20), (20, 181))],
            ({}, False, ANCHORS, (20, 120), outline(-7)[:-1],
             "bend commands must have the same path topology"),
            ({}, False, ANCHORS, (20, 120),
             [*outline(-7)[:2], {"op": "line_to", "to": [0, 3]}, {"op": "close"}],
             "bend commands must have the same path topology"),
        ]
        wire, target = self.root / "wire", self.root / "not published"
        wire.mkdir()
        for shape_options, socket, anchors, angles, commands, reason in cases:
            with self.subTest(reason=reason, anchors=anchors, angles=angles, commands=commands):
                scene = SceneGraph(64, 64, duration=2, fps=24)
                sleeve = sleeve_in(scene, **shape_options)
                if socket:
                    scene.set_socket(sleeve, "wrist")
                scene.set_deform(sleeve, anchors, bend_angles=angles, bend_commands=commands)
                raw = scene.to_json().encode()
                (wire / "graph.json").write_bytes(raw)
                error = f"error: node 'sleeve' deform {reason}"
                self.validate(wire, (1, b"", (error + "\n").encode()))
                with self.assertRaises(GraphError) as caught:
                    scene.save(target, validator=self.validator)
                self.assertEqual(str(caught.exception), error)
                self.assertEqual(scene.to_json().encode(), raw)
                self.assertEqual(set(self.root.iterdir()), {wire})
                self.assertEqual({file.name: file.read_bytes() for file in wire.iterdir()},
                                 {"graph.json": raw})

    def test_ordinary_path_keeps_its_existing_wire_shape(self):
        scene = SceneGraph(64, 64, duration=2, fps=24)
        commands = [{"op": "move_to", "to": [0, 0]}, {"op": "line_to", "to": [2, 3]}]
        scene.shape("plain", path(iter(commands), stroke=stroke((0, 0, 0, 255), 1)))
        commands[1]["to"][0] = 999
        raw = (b'{"canvas":{"height":64,"width":64},"duration":2,"fps":24,"nodes":'
               b'[{"id":"plain","order":0,"parent":null,"shape":{"geometry":{"commands":'
               b'[{"op":"move_to","to":[0,0]},{"op":"line_to","to":[2,3]}],"kind":"path"},'
               b'"stroke":{"color":[0,0,0,255],"width":1}}}],"version":3}\n')
        self.assertEqual(scene.to_json().encode(), raw)
        published = scene.save(self.root / "plain", validator=self.validator)
        self.validate(published)
        self.assertEqual((published / "graph.json").read_bytes(), raw)
