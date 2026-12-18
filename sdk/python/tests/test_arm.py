import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.graph import GraphError, SceneGraph, Template, rect


def nodes_in(document):
    return {node["id"]: node for node in document["nodes"]}


class ArmTests(unittest.TestCase):
    def setUp(self):
        self.validator = Path(os.environ["TRAZEMPO_GRAPH"])
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)

    def validate(self, project, outcome=(0, b"", b"")):
        result = subprocess.run([self.validator, project], capture_output=True)
        self.assertEqual((result.returncode, result.stdout, result.stderr), outcome)

    def test_template_instances_keep_independent_targets_and_sockets(self):
        actor = Template()
        shoulder, lengths = [12, 16], [8, 6]
        arm = actor.arm("arm", shoulder=shoulder, lengths=lengths, bend="clockwise")
        self.assertEqual(arm, "arm")
        upper = actor.shape("upper", rect([0, -1], [8, 2], fill=[0, 0, 0, 255]), parent=arm)
        forearm = actor.group("forearm", parent=arm, order=1)
        wrist = actor.group("hand", parent=arm, order=2)
        for node, socket in [(upper, "upper"), (forearm, "forearm"), (wrist, "wrist")]:
            actor.set_socket(node, socket)
        actor.set_keyframes(arm, "x", [(0, 20, "linear"), (2, 23, "hold")])
        actor.set_keyframes(arm, "y", [(1, 14, "hold")])
        shoulder[0] = lengths[0] = 999

        scene = SceneGraph(64, 64, duration=4, fps=24)
        right = scene.instantiate(actor, "right")
        left = scene.instantiate(actor, "left")
        self.assertEqual(left, {name: f"left--{name}" for name in (arm, upper, forearm, wrist)})
        self.assertEqual(right, {name: f"right--{name}" for name in left})
        scene.set_keyframes(left[arm], "x", [(0, 18, "hold")])
        scene.set_socket(left[wrist], "forearm")
        actor.set_keyframes(arm, "y", [(0, 99, "hold")])
        actor.set_socket(wrist, "upper")

        project = scene.save(self.root / "twins", validator=self.validator)
        raw = (project / "graph.json").read_bytes()
        self.assertEqual(raw, scene.to_json().encode())
        detached = nodes_in(scene.snapshot())
        detached[right[arm]]["arm"]["lengths"][0] = 0
        self.assertEqual(scene.to_json().encode(), raw)
        self.validate(project)
        nodes = nodes_in(json.loads(raw))
        self.assertEqual(list(nodes), sorted(nodes))
        for prefix, ids, x, hand_socket in [
            ("left", left, [[0, 18, "hold"]], "forearm"),
            ("right", right, [[0, 20, "linear"], [0.5, 23, "hold"]], "wrist"),
        ]:
            self.assertEqual(nodes[ids[arm]], {
                "id": ids[arm], "parent": prefix, "order": 0,
                "arm": {"shoulder": [12, 16], "lengths": [8, 6], "bend": "clockwise"},
                "motion": {"x": x, "y": [[0.25, 14, "hold"]]},
            })
            for node, socket in [(upper, "upper"), (forearm, "forearm"), (wrist, hand_socket)]:
                self.assertEqual((nodes[ids[node]]["parent"], nodes[ids[node]]["socket"]),
                                 (ids[arm], socket))
        self.assertEqual((project / "graph.json").read_bytes(), raw)

    def test_retiming_preserves_target_edit_bytes_and_stable_ids(self):
        scene = SceneGraph(64, 64, duration=4, fps=24)
        stage = scene.group("actor")
        arm = scene.arm("arm", parent=stage, order=-1, shoulder=(-10000, 10000),
                        lengths=(0.001, 10000), bend="counterclockwise")
        scene.set_keyframes(arm, "x", [(2, 20, "hold")])
        scene.set_keyframes(arm, "opacity", [(0, 0.5, "hold")])
        edits = [{"id": arm, "deltas": {"x": [[0.5, 3, "hold"]], "y": [[0.5, -2, "hold"]]}}]
        original = scene.save(self.root / "original", validator=self.validator, edits=edits)
        sidecar = original / "graph-edits.json"
        sidecar.write_bytes(b" \n" + sidecar.read_bytes())
        before = {path.name: path.read_bytes() for path in original.iterdir()}
        self.assertEqual(json.loads(before["graph-edits.json"]), {"version": 3, "nodes": edits})
        self.validate(original)
        scene.duration = 8
        retimed = scene.save(self.root / "retimed", validator=self.validator, edits_from=original)
        self.validate(retimed)
        seen = {path.name: path.read_bytes() for path in retimed.iterdir()}
        expected = json.loads(before["graph.json"])
        expected["duration"] = 8
        nodes_in(expected)[arm]["motion"]["x"][0][0] = 0.25
        self.assertEqual(json.loads(seen["graph.json"]), expected)
        self.assertEqual(seen["graph-edits.json"], before["graph-edits.json"])
        self.assertEqual({path.name: path.read_bytes() for path in original.iterdir()}, before)

    def test_validator_rejects_invalid_arms_sockets_and_edits_without_publishing(self):
        limits = "node 'arm' arm shoulder or lengths exceed supported limits"
        motion = "node 'arm' arm controller does not support rotation or scale"
        bend_error = ("invalid JSON in graph.json: unknown variant `left`, expected `clockwise` "
                      "or `counterclockwise` at line 1 column 87")
        socket_error = ("invalid JSON in graph.json: unknown variant `elbow`, expected one of "
                        "`upper`, `forearm`, `wrist` at line 1 column 219")
        cases = [
            ({"shoulder": (10001, 0)}, "upper", "arm", None, None, limits),
            ({"lengths": (0, 6)}, "upper", "arm", None, None, limits),
            ({"bend": "left"}, "upper", "arm", None, None, bend_error),
            ({}, "elbow", "arm", None, None, socket_error),
            ({}, "wrist", "plain", None, None, "node 'hand' socket requires a direct parent with an arm"),
            ({}, "upper", "arm", "rotation", None, motion),
            ({}, "upper", "arm", None, "scale", motion),
        ]
        wire = self.root / "wire"
        wire.mkdir()
        target = self.root / "not published"
        for options, socket, parent, channel, delta, error in cases:
            with self.subTest(options=options, socket=socket, parent=parent, channel=channel, delta=delta):
                scene = SceneGraph(64, 64, duration=4, fps=24)
                geometry = {"shoulder": (12, 16), "lengths": (8, 6), "bend": "clockwise"}
                arm = scene.arm("arm", **(geometry | options))
                scene.group("plain", parent=arm)
                hand = scene.group("hand", parent=parent)
                scene.set_socket(hand, socket)
                if channel:
                    scene.set_keyframes(arm, channel, [(0, 1, "hold")])
                edits = [{"id": arm, "deltas": {delta: [[0, 1, "hold"]]}}] if delta else None
                raw = scene.to_json()
                (wire / "graph.json").write_text(raw, encoding="utf-8")
                if edits:
                    (wire / "graph-edits.json").write_text(json.dumps({"version": 3, "nodes": edits}),
                                                           encoding="utf-8")
                before = {path.name: path.read_bytes() for path in wire.iterdir()}
                self.validate(wire, (1, b"", f"error: {error}\n".encode()))
                with self.assertRaises(GraphError) as caught:
                    scene.save(target, validator=self.validator, edits=edits)
                self.assertEqual(str(caught.exception), f"error: {error}")
                self.assertEqual(scene.to_json(), raw)
                self.assertEqual(set(self.root.iterdir()), {wire})
                self.assertEqual({path.name: path.read_bytes() for path in wire.iterdir()}, before)

    def test_ordinary_groups_keep_pivots_motion_and_duplicate_error(self):
        scene = SceneGraph(64, 64, duration=4, fps=24)
        plain = scene.group("plain", pivot=(1, 2))
        scene.set_keyframes(plain, "rotation", [(1, 45, "hold")])
        raw = (b'{"canvas":{"height":64,"width":64},"duration":4,"fps":24,"nodes":'
               b'[{"id":"plain","motion":{"rotation":[[0.25,45,"hold"]]},"order":0,'
               b'"parent":null,"pivot":[1,2]}],"version":3}\n')
        for duplicate in (lambda: scene.group(plain),
                          lambda: scene.arm(plain, shoulder=(0, 0), lengths=(1, 1), bend="clockwise")):
            with self.assertRaises(ValueError) as caught:
                duplicate()
            self.assertEqual(str(caught.exception), "duplicate node id 'plain'")
            self.assertEqual(scene.to_json().encode(), raw)
        project = scene.save(self.root / "plain", validator=self.validator)
        self.validate(project)
        self.assertEqual((project / "graph.json").read_bytes(), raw)
