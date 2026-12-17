import errno
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from trazempo.graph import GraphError, SceneGraph, Template, ellipse, line, path, rect, stroke


EXAMPLE = Path(__file__).resolve().parents[3] / "examples" / "duo.py"
INK = [12, 24, 36, 255]
BLUE = [40, 115, 225, 255]
RED = [225, 70, 60, 255]


def by_id(document):
    return {node["id"]: node for node in document["nodes"]}


class GraphTests(unittest.TestCase):
    def setUp(self):
        self.validator = Path(os.environ["TRAZEMPO_GRAPH"])
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)

    def assert_loads(self, project):
        result = subprocess.run([self.validator, project], capture_output=True)
        self.assertEqual((result.returncode, result.stdout, result.stderr), (0, b"", b""))

    def test_groups_vector_shapes_pivots_and_seconds_use_v3_format(self):
        scene = SceneGraph(320, 240, duration=4, fps=24)
        hinge = scene.group("hinge", order=-1, pivot=[3, 4])
        scene.shape("wire", line([0, 0], [8, 6], stroke=stroke(INK, 2)), parent=hinge)
        scene.shape("face", ellipse([-4, -5], [8, 10], fill=BLUE, stroke=stroke(INK, 1)),
                    parent=hinge, order=1)
        scene.shape("base", rect([0, 0], [10, 20], fill=INK))
        commands = [{"op": "move_to", "to": [0, 0]}, {"op": "line_to", "to": [2, 0]},
                    {"op": "line_to", "to": [1, 3]}, {"op": "close"}]
        scene.shape("badge", path(commands, fill=RED), parent="face")
        curve = {"bezier": [0.25, 0.1, 0.25, 1]}
        scene.set_keyframes(hinge, "rotation", iter([(0, 0, curve), (1, 45, "hold"),
                                                     (4, 0, "linear")]))
        target = self.root / "vector project"
        self.assertEqual(scene.save(target, validator=self.validator), target)
        self.assertEqual({p.name for p in target.iterdir()}, {"graph.json"})
        raw = (target / "graph.json").read_bytes()
        self.assertEqual(raw, scene.to_json().encode("utf-8"))
        document = json.loads(raw)
        self.assertEqual({k: v for k, v in document.items() if k != "nodes"},
                         {"version": 3, "canvas": {"width": 320, "height": 240},
                          "duration": 4, "fps": 24})
        nodes = by_id(document)
        self.assertEqual(nodes[hinge], {"id": hinge, "parent": None, "order": -1,
                                        "pivot": [3, 4], "motion": {"rotation": [
                                            [0, 0, curve], [0.25, 45, "hold"], [1, 0, "linear"]]}})
        self.assertEqual(nodes["wire"]["shape"], {"geometry": {"kind": "line", "from": [0, 0],
                                                               "to": [8, 6]},
                                                  "stroke": {"color": INK, "width": 2}})
        self.assertEqual(nodes["face"]["order"], 1)
        self.assertEqual(nodes["face"]["parent"], hinge)
        self.assertEqual(nodes["face"]["shape"], {"geometry": {"kind": "ellipse", "origin": [-4, -5],
                                                               "size": [8, 10]}, "fill": BLUE,
                                                  "stroke": {"color": INK, "width": 1}})
        self.assertEqual(nodes["base"]["shape"], {"geometry": {"kind": "rect", "origin": [0, 0],
                                                               "size": [10, 20]}, "fill": INK})
        self.assertEqual(nodes["badge"]["parent"], "face")
        self.assertEqual(nodes["badge"]["shape"], {"geometry": {"kind": "path", "commands": commands},
                                                   "fill": RED})
        self.assert_loads(target)
        self.assertEqual((target / "graph.json").read_bytes(), raw)

    def test_reuses_template_with_two_independent_overrides_and_deep_snapshots(self):
        template = Template()
        pivot = [1, 2]
        arm = template.group("arm", pivot=pivot)
        paint = rect([0, 0], [6, 8], fill=BLUE)
        template.shape("cuff", paint, parent=arm)
        curve = {"bezier": [0.25, 0, 0.25, 1]}
        template.set_keyframes(arm, "rotation", [(0, 5, curve), (1, 10, "hold")])
        pivot[0] = 999
        paint["fill"][0] = 0
        curve["bezier"][0] = 0.9

        scene = SceneGraph(100, 100, duration=2, fps=30)
        stage = scene.group("stage")
        left = scene.instantiate(template, "left", parent=stage, order=5)
        self.assertEqual(left, {"arm": "left--arm", "cuff": "left--cuff"})
        red = RED.copy()
        scene.set_fill(left["cuff"], red)
        red[0] = 0
        scene.set_keyframes(left["arm"], "rotation", [(0, 30, "hold")])
        scene.set_keyframes("left", "x", [(0, 12, "linear"), (2, 22, "hold")])
        right = scene.instantiate(template, "right", parent=stage, order=-5)
        scene.set_keyframes("right", "x", [(0, 90, "linear"), (2, 80, "hold")])
        template.set_fill("cuff", INK)
        template.set_keyframes("arm", "rotation", [(0, -99, "hold")])
        self.assertEqual(right, {"arm": "right--arm", "cuff": "right--cuff"})
        right["arm"] = "lost"

        raw = scene.to_json()
        detached = scene.snapshot()
        detached["canvas"]["width"] = 1
        detached_nodes = by_id(detached)
        detached_nodes["right--arm"]["motion"]["rotation"][0][2]["bezier"][0] = 1
        detached_nodes["left--cuff"]["shape"]["fill"][0] = 0
        self.assertEqual(scene.to_json(), raw)
        nodes = by_id(json.loads(raw))
        for side, order, color, start, end in [("left", 5, RED, 12, 22), ("right", -5, BLUE, 90, 80)]:
            self.assertEqual(nodes[side], {"id": side, "parent": stage, "order": order,
                                           "motion": {"x": [[0, start, "linear"], [1, end, "hold"]]}})
            self.assertEqual(nodes[f"{side}--arm"]["parent"], side)
            self.assertEqual(nodes[f"{side}--arm"]["pivot"], [1, 2])
            self.assertEqual(nodes[f"{side}--cuff"]["parent"], f"{side}--arm")
            self.assertEqual(nodes[f"{side}--cuff"]["shape"]["fill"], color)
        self.assertEqual(nodes["left--arm"]["motion"]["rotation"], [[0, 30, "hold"]])
        self.assertEqual(nodes["right--arm"]["motion"]["rotation"],
                         [[0, 5, {"bezier": [0.25, 0, 0.25, 1]}], [0.5, 10, "hold"]])
        longer = SceneGraph(100, 100, duration=4, fps=30)
        self.assertEqual(longer.instantiate(template, "right"), {"arm": "right--arm", "cuff": "right--cuff"})
        newer = by_id(longer.snapshot())
        self.assertEqual(newer["right--arm"]["motion"]["rotation"], [[0, -99, "hold"]])
        self.assertEqual(newer["right--cuff"]["shape"]["fill"], INK)
        self.assert_loads(scene.save(self.root / "twins", validator=self.validator))

    def test_serialization_is_sorted_and_seconds_rebase_to_destination_duration(self):
        documents = []
        for order in [("a", "b"), ("b", "a")]:
            template = Template()
            for name in order:
                template.group(name)
            for name in order:
                channel = {"a": "opacity", "b": "scale"}[name]
                template.set_keyframes("a", channel, [(1, 0.5, "linear"), (2, 1, "hold")])
            for duration in (2, 4):
                scene = SceneGraph(100, 100, duration=duration, fps=24)
                for namespace in order:
                    scene.instantiate(template, namespace)
                self.assertEqual(list(by_id(scene.snapshot())),
                                 ["a", "a--a", "a--b", "b", "b--a", "b--b"])
                for channel in ("opacity", "scale"):
                    self.assertEqual(by_id(scene.snapshot())["a--a"]["motion"][channel],
                                     [[1 / duration, 0.5, "linear"], [2 / duration, 1, "hold"]])
                documents.append(scene.to_json().encode("utf-8"))
        self.assertEqual(documents[:2], documents[2:])

    def test_duplicate_ids_and_invalid_namespace_leave_scene_unchanged(self):
        scene = SceneGraph(100, 100, duration=2, fps=24)
        scene.group("cast--arm")
        previous = scene.to_json()
        template = Template()
        template.group("body")
        template.group("arm", parent="body")
        for action, message in [
            (lambda: scene.group("cast--arm"), "duplicate node id 'cast--arm'"),
            (lambda: scene.instantiate(template, "cast"), "duplicate node id 'cast--arm'"),
            (lambda: scene.instantiate(template, "bad-name"), "namespace must match [A-Za-z0-9_]+"),
        ]:
            with self.subTest(message=message):
                with self.assertRaises(ValueError) as caught:
                    action()
                self.assertEqual(str(caught.exception), message)
                self.assertEqual(scene.to_json(), previous)
        self.assertEqual(scene.instantiate(template, "cast2"), {"body": "cast2--body", "arm": "cast2--arm"})

    def test_save_rejects_invalid_graph_and_never_replaces_a_directory(self):
        scene = SceneGraph(100, 100, duration=2, fps=24)
        scene.group("valid")
        previous = scene.save(self.root / "previous", validator=self.validator)
        before = (previous / "graph.json").read_bytes()
        empty = self.root / "empty"
        empty.mkdir()
        inode = empty.stat().st_ino
        new = self.root / "new"

        invalid = SceneGraph(100, 100, duration=2, fps=24)
        invalid.group("lost", parent="absent")
        invalid_before = invalid.to_json()
        for target in (previous, new):
            with self.subTest(target=target):
                with self.assertRaises(GraphError) as caught:
                    invalid.save(target, validator=self.validator)
                self.assertEqual(str(caught.exception), "error: node 'lost' refers to missing parent 'absent'")
                self.assertEqual(invalid.to_json(), invalid_before)
        for target in (previous, empty):
            with self.subTest(target=target):
                with self.assertRaises(FileExistsError) as caught:
                    scene.save(target, validator=self.validator)
                self.assertEqual((caught.exception.errno, caught.exception.filename), (errno.EEXIST, str(target)))
        with self.assertRaises(FileNotFoundError) as caught:
            scene.save(new, validator=self.root / "no validator")
        self.assertEqual(caught.exception.filename, str(self.root / "no validator"))
        self.assertEqual(set(self.root.iterdir()), {previous, empty})
        self.assertEqual(empty.stat().st_ino, inode)
        self.assertEqual(list(empty.iterdir()), [])
        self.assertEqual({p.name for p in previous.iterdir()}, {"graph.json"})
        self.assertEqual((previous / "graph.json").read_bytes(), before)

    def test_native_validator_reports_usage_and_reads_without_modifying(self):
        usage = subprocess.run([self.validator], capture_output=True)
        self.assertEqual((usage.returncode, usage.stdout, usage.stderr),
                         (2, b"", b"usage: validate_graph <project-directory>\n"))
        graph = self.root / "graph.json"
        data = b'{"version":3,"canvas":{"width":1,"height":1},"duration":1,"fps":0,"nodes":[]}'
        graph.write_bytes(data)
        result = subprocess.run([self.validator, self.root], capture_output=True)
        self.assertEqual((result.returncode, result.stdout, result.stderr),
                         (1, b"", b"error: fps must be in [1, 240]\n"))
        self.assertEqual(set(self.root.iterdir()), {graph})
        self.assertEqual(graph.read_bytes(), data)

    def test_duo_example_saves_two_distinct_characters_and_refuses_rerun(self):
        project = self.root / "example output"
        command = [sys.executable, "-B", EXAMPLE, "--validator", self.validator, project]
        result = subprocess.run(command, capture_output=True)
        self.assertEqual((result.returncode, result.stdout, result.stderr), (0, b"Saved graph.json.\n", b""))
        self.assert_loads(project)
        graph = project / "graph.json"
        before = graph.read_bytes()
        nodes = by_id(json.loads(before))
        self.assertEqual({name.split("--", 1)[1] for name in nodes if name.startswith("pip--")},
                         {name.split("--", 1)[1] for name in nodes if name.startswith("mox--")})
        self.assertNotEqual(nodes["pip--body"]["shape"]["fill"], nodes["mox--body"]["shape"]["fill"])
        self.assertNotEqual(nodes["pip--arm"]["motion"], nodes["mox--arm"]["motion"])
        self.assertNotEqual(nodes["pip"]["motion"]["x"], nodes["mox"]["motion"]["x"])
        rerun = subprocess.run(command, capture_output=True)
        error = str(FileExistsError(errno.EEXIST, os.strerror(errno.EEXIST), str(project)))
        self.assertEqual((rerun.returncode, rerun.stdout, rerun.stderr),
                         (1, b"", f"error: {error}\n".encode()))
        self.assertEqual(set(self.root.iterdir()), {project})
        self.assertEqual(set(project.iterdir()), {graph})
        self.assertEqual(graph.read_bytes(), before)
