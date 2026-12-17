from contextlib import contextmanager
import errno
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
import xml.etree.ElementTree as ET

from trazempo import PoseError, Scene, render_svg


SCENE = {
    "character": "studio-scout", "action": "studio-wave", "duration": 2,
    "pivots": [[192, 171], [0, -45], [0, -35]],
    "rotation": [[[0, 40], [1, 40]], [], [[0, -10], [0.5, 5], [1, -10]]],
}
EDITS = [{"character": "studio-scout", "action": "studio-wave", "joint": "wrist",
          "rotation": [[0.375, 0], [0.5, 30], [0.625, 0]]}]
RAW_EDITS = json.dumps(EDITS, indent=1).replace("\n", "\r\n").encode() + b" \t\r\n"
EXAMPLE = Path(__file__).resolve().parents[3] / "examples" / "wave.py"


def wave():
    scene = Scene("studio-scout", "studio-wave", [(192, 171), (0, -45), (0, -35)])
    scene.set_rotation("wrist", iter([(0, -10), (0.5, 5), (1, -10)]))
    scene.set_rotation("shoulder", [(0, 40), (1, 40)])
    return scene


def snapshot(directory):
    return {path.name: path.read_bytes() for path in directory.iterdir()}


class SceneTests(unittest.TestCase):
    def setUp(self):
        self.pose = Path(os.environ["TRAZEMPO_POSE"])
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)

    def test_seconds_normalize_once_and_preserve_old_joint_keys(self):
        scene = wave()
        scene.duration = 4
        scene.set_keyframes('rotation', [(0, 0, 'ease_in'), (2, 180, 'hold'), (4, 360, 'linear')])
        for duration in (4, 8):
            scene.duration = duration
            path = scene.save(self.root / str(duration), pose=self.pose)
            saved = json.loads((path / 'scene.json').read_text())
            self.assertEqual(saved, dict(SCENE, duration=duration, motion={
                'rotation': [[0, 0, 'ease_in'], [0.5, 180, 'hold'], [1, 360, 'linear']]}))

    def load(self, directory):
        loaded = subprocess.run([self.pose, "load", directory], capture_output=True)
        self.assertEqual((loaded.returncode, loaded.stderr), (0, b""))
        return loaded.stdout

    def assert_midpoint(self, svg, seconds):
        tracks = ET.fromstring(svg).findall(".//{http://www.w3.org/2000/svg}animateTransform")
        self.assertEqual([track.get("dur") for track in tracks],
                         [f"{seconds}s"] * 6 + [f"{2 * seconds}s"] * 3)
        midpoint = []
        for track in (tracks[2], tracks[5], tracks[8]):
            index = track.attrib["keyTimes"].split(";").index("0.5")
            midpoint.append(float(track.attrib["values"].split(";")[index]))
        self.assertEqual((midpoint[1] - midpoint[0], midpoint[2] - midpoint[0]), (30, 30))

    def test_authors_and_renders_a_scene(self):
        directory = self.root / "new project"
        self.assertEqual(wave().save(directory, pose=self.pose, edits=EDITS), directory)
        files = snapshot(directory)
        self.assertEqual(set(files), {"scene.json", "edits.json"})
        self.assertEqual(json.loads(files["scene.json"]), SCENE)
        self.assertEqual(json.loads(files["edits.json"]), EDITS)
        svg = render_svg(directory, pose=self.pose)
        self.assertEqual(svg, self.load(directory))
        self.assert_midpoint(svg, 2)
        self.assertEqual(snapshot(directory), files)

    def test_retimes_without_changing_the_original_edit_bytes(self):
        original = self.root / "previous project"
        original.mkdir()
        (original / "scene.json").write_text(json.dumps(SCENE), encoding="utf-8")
        (original / "edits.json").write_bytes(RAW_EDITS)
        before = snapshot(original)
        self.assert_midpoint(self.load(original), 2)
        retimed = self.root / "slower project"
        scene = wave()
        scene.duration = 4
        self.assertEqual(scene.save(retimed, pose=self.pose, edits_from=original), retimed)
        self.assertEqual(snapshot(original), before)
        after = snapshot(retimed)
        self.assertEqual(set(after), set(before))
        self.assertEqual(after["edits.json"], before["edits.json"])
        self.assertEqual(json.loads(after["scene.json"]), dict(SCENE, duration=4))
        self.assert_midpoint(self.load(retimed), 4)

    def test_optional_edits_stay_absent(self):
        first = wave().save(self.root / "base", pose=self.pose)
        second = wave().save(self.root / "still base", pose=self.pose, edits_from=first)
        self.assertEqual(snapshot(first), snapshot(second))
        self.assertEqual(set(snapshot(first)), {"scene.json"})
        self.assertEqual(self.load(first), self.load(second))

    def test_rejection_preserves_previous_projects(self):
        good = self.root / "known good"
        saved = subprocess.run([self.pose, "save", good], capture_output=True)
        self.assertEqual((saved.returncode, saved.stdout, saved.stderr), (0, b"", b""))
        before = snapshot(good)
        existing = self.root / "existing empty"
        existing.mkdir()
        existing_identity = existing.stat().st_ino
        invalid_edits = self.root / "bad edits"
        invalid_edits.mkdir()
        (invalid_edits / "edits.json").write_bytes(b"{\r\n")
        bad_before = snapshot(invalid_edits)
        names = set(self.root.iterdir())
        bad_duration = wave()
        bad_duration.duration = 0
        bad_keys = wave()
        bad_keys.set_rotation("wrist", [(0, 2), (0, 3)])
        nonfinite = wave()
        nonfinite.duration = float("nan")
        new = self.root / "must not exist"
        cases = [
            (bad_duration, new, {}, PoseError, "error: duration must be in [0.001, 3600] seconds"),
            (bad_duration, good, {}, PoseError, "error: duration must be in [0.001, 3600] seconds"),
            (bad_keys, new, {}, PoseError, "error: scene key times must be strictly increasing in [0, 1]"),
            (wave(), new, {"edits_from": invalid_edits}, PoseError, "error: invalid JSON in edits.json"),
            (nonfinite, new, {}, ValueError, "Out of range float values are not JSON compliant: nan"),
            (wave(), new, {"edits": [], "edits_from": good}, ValueError,
             "pass edits or edits_from, not both"),
        ]
        for scene, target, kwargs, error, message in cases:
            with self.subTest(message=message, target=target):
                with self.assertRaises(error) as caught:
                    scene.save(target, pose=self.pose, **kwargs)
                self.assertEqual(str(caught.exception), message)
                self.assertEqual(set(self.root.iterdir()), names)
                self.assertEqual(snapshot(good), before)
                self.assertEqual(snapshot(existing), {})
                self.assertEqual(snapshot(invalid_edits), bad_before)
        for target in (good, existing):
            with self.subTest(existing=target):
                with self.assertRaises(FileExistsError) as caught:
                    wave().save(target, pose=self.pose)
                self.assertEqual((caught.exception.errno, caught.exception.filename),
                                 (errno.EEXIST, str(target)))
                self.assertEqual(set(self.root.iterdir()), names)
                self.assertEqual(snapshot(good), before)
                self.assertEqual(snapshot(existing), {})
                self.assertEqual(existing.stat().st_ino, existing_identity)

        missing_pose = self.root / "missing pose"
        with self.assertRaises(FileNotFoundError) as caught:
            wave().save(new, pose=missing_pose)
        self.assertEqual((caught.exception.errno, caught.exception.filename),
                         (errno.ENOENT, str(missing_pose)))
        with self.assertRaises(ValueError) as caught:
            wave().set_rotation("neck", [])
        self.assertEqual(str(caught.exception), "unknown joint: 'neck'")
        self.assertEqual(set(self.root.iterdir()), names)
        self.assertEqual(snapshot(good), before)
        self.assertEqual(snapshot(existing), {})
        self.assertEqual(snapshot(invalid_edits), bad_before)

    def test_second_file_write_failure_never_exposes_a_partial_version(self):
        scene = wave()
        previous = scene.save(self.root / "previous", pose=self.pose, edits=EDITS)
        before = snapshot(previous)
        target = self.root / "next version"
        open_path = Path.open
        visible_during_write = []

        @contextmanager
        def open_with_fault(path, mode="r"):
            with open_path(path, mode) as stream:
                if mode == "xb" and path.name == "edits.json" and target.parent in path.parents:
                    self.assertEqual(path.parent.stat().st_dev, target.parent.stat().st_dev)
                    self.assertTrue(path.with_name("scene.json").is_file())

                    def fail_write(data):
                        visible_during_write.append(target.exists())
                        stream.write(data[:1])
                        raise OSError(errno.ENOSPC, "edits write failed")

                    yield mock.Mock(write=fail_write)
                else:
                    yield stream

        with mock.patch.object(Path, "open", open_with_fault):
            with self.assertRaises(OSError) as caught:
                scene.save(target, pose=self.pose, edits_from=previous)
        self.assertEqual((caught.exception.errno, caught.exception.strerror),
                         (errno.ENOSPC, "edits write failed"))
        self.assertEqual(visible_during_write, [False])
        self.assertEqual(set(self.root.iterdir()), {previous})
        self.assertEqual(snapshot(previous), before)
        self.assertEqual(scene.save(target, pose=self.pose, edits_from=previous), target)
        self.assertEqual(snapshot(target), before)
        self.assertEqual(snapshot(previous), before)
        self.assertEqual(set(self.root.iterdir()), {previous, target})

    def test_target_with_nul_is_not_published_at_its_prefix(self):
        target = self.root / "prefix"
        with self.assertRaisesRegex(ValueError, "^embedded null byte$"):
            wave().save(str(target) + "\0suffix", pose=self.pose)
        self.assertEqual(list(self.root.iterdir()), [])

    def test_example_creates_two_versions_and_preview_and_refuses_a_rerun(self):
        output = self.root / "example output"
        command = [sys.executable, EXAMPLE, "--pose", self.pose, output]
        result = subprocess.run(command, capture_output=True)
        self.assertEqual((result.returncode, result.stdout, result.stderr),
                         (0, b"Saved wave-2s, wave-4s, and preview.svg.\n", b""))
        original, retimed = output / "wave-2s", output / "wave-4s"
        preview = output / "preview.svg"
        self.assertEqual(set(output.iterdir()), {original, retimed, preview})
        before = snapshot(original), snapshot(retimed), preview.read_bytes()
        self.assertEqual(before[0]["edits.json"], before[1]["edits.json"])
        self.assert_midpoint(self.load(original), 2)
        self.assert_midpoint(before[2], 4)
        self.assertEqual(before[2], self.load(retimed))
        rerun = subprocess.run(command, capture_output=True)
        error = str(FileExistsError(errno.EEXIST, os.strerror(errno.EEXIST), str(output)))
        self.assertEqual((rerun.returncode, rerun.stdout, rerun.stderr),
                         (1, b"", f"error: {error}\n".encode()))
        self.assertEqual(set(output.iterdir()), {original, retimed, preview})
        self.assertEqual((snapshot(original), snapshot(retimed), preview.read_bytes()), before)
