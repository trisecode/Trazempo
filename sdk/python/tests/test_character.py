from collections import Counter
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from trazempo.graph import SceneGraph, Template, rect

ROOT = Path(__file__).resolve().parents[3]
VALIDATOR = ROOT / "target/debug/examples/validate_graph"
FRAMES = ROOT / "apps/viewer/target/debug/graph-frames"
BLUE, RED = (36, 70, 140, 255), (210, 70, 50, 255)


def fixture():
    from trazempo.character import CharacterDefinition

    art = Template()
    torso = art.group("body", pivot=(1, 2))
    art.group("joint", parent=torso, pivot=(5, 7))
    art.shape("patch", rect((0, 0), (5, 5), fill=BLUE), parent=torso)
    for garment in ("vest", "coat"):
        art.group(garment, parent=torso)
        art.shape(f"{garment}-art", rect((0, 0), (10, 10), fill=BLUE), parent=garment)
    art.set_keyframes("joint", "x", [(0, 2, "hold"), (1, 4, "linear")])
    definition = CharacterDefinition(art, controls={"arm.right": "joint", "accent": "patch"},
                                     garments={"coat": "coat", "vest": "vest"}, default_garment="vest")
    return art, definition


def by_id(scene):
    return {node["id"]: node for node in scene.snapshot()["nodes"]}


def fingerprint(scene, cast):
    nodes = by_id(scene)
    channel = lambda node, axis: nodes[f"{cast}--{node}"].get("motion", {}).get(axis)
    return (channel("vest", "opacity"), channel("coat", "opacity"),
            nodes[f"{cast}--patch"]["shape"]["fill"], channel("joint", "rotation"))


def still(value):
    return [[0, value, "hold"]]


class CharacterTests(unittest.TestCase):
    def test_variants_and_local_overrides_are_independent_for_each_control(self):
        art, definition = fixture()
        scene = SceneGraph(100, 100, duration=2, fps=24)
        stage = scene.group("stage")
        default = (still(1), still(0), list(BLUE), None)
        color = list(RED)
        dressed = definition.variant(garment="coat")
        tinted = dressed.variant(colors={"accent": color})
        posed = tinted.variant(pose={"arm.right": -38})
        color[0] = 0
        art.set_fill("patch", (0, 0, 0, 255))
        left = definition.instantiate(scene, "left", parent=stage, order=3)
        right = posed.instantiate(scene, "right", parent=stage, order=-3)
        self.assertEqual((left.root_id, left.node_id("arm.right"), right.node_id("accent")),
                         ("left", "left--joint", "right--patch"))
        nodes = by_id(scene)
        self.assertEqual(nodes["left"], {"id": "left", "parent": stage, "order": 3})
        self.assertEqual(nodes["left--body"]["parent"], "left")
        self.assertEqual(nodes["left--joint"]["parent"], "left--body")
        self.assertEqual(nodes["left--joint"]["pivot"], [5, 7])
        self.assertEqual(fingerprint(scene, "left"), default)
        right_before = (still(0), still(1), list(RED), still(-38))
        self.assertEqual(fingerprint(scene, "right"), right_before)
        for kwargs, expected in (
            ({"garment": "coat"}, (still(0), still(1), list(BLUE), None)),
            ({"colors": {"accent": RED}}, (still(0), still(1), list(RED), None)),
            ({"pose": {"arm.right": 38}}, (still(0), still(1), list(RED), still(38))),
        ):
            before = by_id(scene)
            left.override(**kwargs)
            self.assertEqual(fingerprint(scene, "left"), expected)
            self.assertEqual({k: v for k, v in by_id(scene).items() if k.startswith("right")},
                             {k: v for k, v in before.items() if k.startswith("right")})
        self.assertEqual(by_id(scene)[left.node_id("arm.right")]["motion"]["x"],
                         [[0, 2, "hold"], [0.5, 4, "linear"]])
        for name, source, expected in (
            ("original", definition, default),
            ("dressed", dressed, (still(0), still(1), list(BLUE), None)),
            ("tinted", tinted, (still(0), still(1), list(RED), None)),
            ("posed", posed, right_before),
        ):
            fresh = SceneGraph(100, 100, duration=2, fps=24)
            source.instantiate(fresh, name)
            self.assertEqual(fingerprint(fresh, name), expected)
        raw = SceneGraph(100, 100, duration=2, fps=24)
        raw.instantiate(art, "raw")
        self.assertEqual(fingerprint(raw, "raw"), (None, None, [0, 0, 0, 255], None))

    def test_rejected_calls_leave_the_whole_scene_unchanged(self):
        _, definition = fixture()
        scene = SceneGraph(100, 100, duration=2, fps=24)
        scene.group("collision--patch")
        left = definition.instantiate(scene, "left")
        before = scene.to_json()
        for func, message in (
            (lambda: definition.instantiate(scene, "bad-name"), "namespace must match [A-Za-z0-9_]+"),
            (lambda: definition.instantiate(scene, "collision"), "duplicate node id 'collision--patch'"),
            (lambda: definition.instantiate(scene, "left"), "duplicate node id 'left'"),
            (lambda: left.node_id("knee"), "unknown control: 'knee'"),
            (lambda: left.override(garment="hat"), "unknown garment: 'hat'"),
            (lambda: left.override(garment="coat", colors={"arm.right": RED}),
             "control 'arm.right' is not a fillable shape"),
            (lambda: left.override(colors={"accent": (256, 0, 0, 255)}),
             "color for 'accent' must be four RGBA bytes"),
            (lambda: left.override(garment="coat", colors={"accent": RED}, pose={"knee": 20}),
             "unknown control: 'knee'"),
            (lambda: left.override(pose={"arm.right": float("nan")}),
             "rotation for 'arm.right' must be a number in [-3600, 3600]"),
            (lambda: definition.variant(garment="coat", pose={"arm.right": True}),
             "rotation for 'arm.right' must be a number in [-3600, 3600]"),
        ):
            with self.subTest(message=message):
                with self.assertRaises(ValueError) as caught:
                    func()
                self.assertEqual(str(caught.exception), message)
                self.assertEqual(scene.to_json(), before)
        other = SceneGraph(100, 100, duration=2, fps=24)
        definition.instantiate(other, "left")
        self.assertEqual(fingerprint(other, "left"), fingerprint(scene, "left"))

    def test_example_regenerates_and_edits_only_the_left_pixels(self):
        with TemporaryDirectory() as scratch:
            base = Path(scratch)
            for name, flags in (("before", []), ("after", ["--edited"])):
                paths = [base / name, base / f"{name}-again"]
                for output in paths:
                    command = [sys.executable, "-B", ROOT / "examples/character_pair.py", output,
                               "--validator", VALIDATOR, *flags]
                    run = subprocess.run(command, capture_output=True)
                    self.assertEqual((run.returncode, run.stdout, run.stderr), (0, b"Saved graph.json.\n", b""))
                    validation = subprocess.run([VALIDATOR, output], capture_output=True)
                    self.assertEqual((validation.returncode, validation.stdout, validation.stderr), (0, b"", b""))
                self.assertEqual(*(path.joinpath("graph.json").read_bytes() for path in paths))
            buffers = []
            for name in ("before", "after"):
                rendered = subprocess.run([FRAMES, base / name], capture_output=True)
                self.assertEqual((rendered.returncode, rendered.stderr), (0, b""))
                self.assertEqual(len(rendered.stdout), 320 * 180 * 4 * 2)
                buffers.append(rendered.stdout)
            before, after = buffers
            for frame in range(2):
                start = frame * 320 * 180 * 4
                counts = [Counter(), Counter()]
                changes = [0, 0]
                for y in range(180):
                    for x in range(320):
                        i = start + (y * 320 + x) * 4
                        prior, later = before[i:i+4], after[i:i+4]
                        changes[x // 160] += prior != later
                        counts[x // 160][later] += 1
                self.assertGreater(changes[0], 500)
                self.assertEqual(changes[1], 0)
                self.assertGreater(counts[0][bytes((62, 224, 173, 255))], 50)
                self.assertGreater(counts[1][bytes((255, 195, 93, 255))], 50)
