import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest


EXAMPLE = Path(__file__).resolve().with_name("short.py")
WIDTH, HEIGHT, COUNT = 32, 24, 240
RENDERER = """#!/usr/bin/env python3
import json
from pathlib import Path
import sys

project = Path(sys.argv[1] if len(sys.argv) == 2 else sys.argv[2])
assert json.loads((project / "scene.json").read_text())["duration"] == 10
assert json.loads((project / "edits.json").read_text())[0]["joint"] == "wrist"
if sys.argv[1] == "load":
    print("<svg/>")
    sys.exit(0)
assert len(sys.argv) == 2
mode = Path(__file__).name
for i in range(239 if mode == "short" else 240):
    sys.stdout.buffer.write(bytes((i, 20, 60, 255)) * (32 * 12))
    sys.stdout.buffer.write(bytes((30, i, 70, 255)) * (32 * 12))
if mode in ("short", "long"):
    sys.stdout.buffer.write(b"!")
if mode == "broken":
    sys.exit("fixture render failed")
"""


class ShortTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.output = self.root / "Scout 100%"
        self.pose = self.executable("pose", RENDERER)
        self.renderer = self.executable("scout-frames", RENDERER)

    def executable(self, name, script):
        path = self.root / name
        path.write_text(script, encoding="utf-8")
        path.chmod(0o700)
        return path

    def run_short(self, *, renderer=None, env=None, full_size=False):
        # Keep the same CLI, frame count and timings, but encode tiny frames for tests.
        entry = [EXAMPLE] if full_size else [
            "-c", f"import short; short.WIDTH, short.HEIGHT = {WIDTH}, {HEIGHT}; short.main()",
        ]
        environment = dict(os.environ if env is None else env,
                           PYTHONPATH=str(EXAMPLE.parents[1] / "sdk" / "python"),
                           PYTHONDONTWRITEBYTECODE="1")
        return subprocess.run(
            [sys.executable, *entry, "--pose", self.pose, "--renderer",
             renderer or self.renderer, self.output],
            cwd=EXAMPLE.parent, env=environment, capture_output=True, timeout=30,
        )

    def assert_rejected(self, error, **kwargs):
        before = set(self.root.iterdir())
        result = self.run_short(**kwargs)
        self.assertEqual((result.returncode, result.stdout, result.stderr), (1, b"", error))
        self.assertEqual(set(self.root.iterdir()), before)
        self.assertFalse(self.output.exists())

    def test_saves_the_corrected_wave_and_exports_a_decodable_ten_second_short(self):
        result = self.run_short()
        self.assertEqual((result.returncode, result.stdout, result.stderr), (
            0, b"Saved project, 240 PNG frames, and hello-scout.mp4.\n", b"",
        ))
        self.assertEqual({p.name for p in self.output.iterdir()},
                         {"project", "frames", "hello-scout.mp4"})
        project = self.output / "project"
        scene = json.loads((project / "scene.json").read_text())
        self.assertEqual(scene["pivots"], [[192, 171], [0, -45], [0, -35]])
        self.assertEqual(scene["duration"], 10)
        shoulder, elbow, wrist = [dict(track) for track in scene["rotation"]]
        self.assertAlmostEqual(shoulder[0], 165, delta=5)
        self.assertEqual(shoulder[0.48], 165)
        self.assertLess(shoulder[0.52], shoulder[0.48])
        self.assertLess(shoulder[0.6], 60)
        self.assertTrue(any(0.6 <= t <= 0.9 and angle < 0 for t, angle in elbow.items()))
        self.assertGreater(len({angle for t, angle in wrist.items() if 0.6 <= t <= 0.9}), 2)
        self.assertEqual(json.loads((project / "edits.json").read_text()), [{
            "character": scene["character"], "action": scene["action"], "joint": "wrist",
            "rotation": [[0.7, 0], [0.75, 30], [0.8, 0]],
        }])

        self.assertEqual({p.name for p in (self.output / "frames").iterdir()},
                         {f"frame-{i:03d}.png" for i in range(COUNT)})
        png = subprocess.run([
            "ffmpeg", "-v", "error", "-framerate", "24", "-start_number", "0",
            "-i", "frames/frame-%03d.png", "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1",
        ], cwd=self.output, capture_output=True, timeout=30)
        expected = b"".join(
            bytes((i, 20, 60, 255)) * (WIDTH * HEIGHT // 2)
            + bytes((30, i, 70, 255)) * (WIDTH * HEIGHT // 2) for i in range(COUNT)
        )
        self.assertEqual((png.returncode, png.stderr, png.stdout), (0, b"", expected))
        mp4 = subprocess.run([
            "ffprobe", "-v", "error", "-select_streams", "v:0", "-count_frames",
            "-show_entries", "stream=codec_name,width,height,pix_fmt,r_frame_rate,duration,nb_read_frames",
            "-of", "json", "hello-scout.mp4",
        ], cwd=self.output, capture_output=True, timeout=30)
        self.assertEqual((mp4.returncode, mp4.stderr), (0, b""))
        self.assertEqual(json.loads(mp4.stdout)["streams"], [{
            "codec_name": "h264", "width": WIDTH, "height": HEIGHT, "pix_fmt": "yuv420p",
            "r_frame_rate": "24/1", "duration": "10.000000", "nb_read_frames": str(COUNT),
        }])

    def test_refuses_even_an_empty_existing_output_without_changing_it(self):
        self.output.mkdir()
        identity = self.output.stat().st_ino
        for contents in (False, True):
            with self.subTest(contents=contents):
                if contents:
                    (self.output / "hello-scout.mp4").write_bytes(b"do not overwrite")
                before = {p.name: p.read_bytes() for p in self.output.iterdir()}
                entries = set(self.root.iterdir())
                result = self.run_short()
                self.assertEqual((result.returncode, result.stdout, result.stderr), (
                    1, b"", f"error: output already exists: {self.output}\n".encode(),
                ))
                self.assertEqual(self.output.stat().st_ino, identity)
                self.assertEqual({p.name: p.read_bytes() for p in self.output.iterdir()}, before)
                self.assertEqual(set(self.root.iterdir()), entries)

    def test_rejects_a_short_or_overlong_rgba_stream(self):
        for name, description in (("short", "239 complete frames (trailing bytes: 1)"),
                                  ("long", "more than 240 frames' worth of bytes")):
            with self.subTest(name=name):
                self.assert_rejected(f"error: scout-frames returned {description}; expected 240 RGBA frames\n".encode(),
                                     renderer=self.executable(name, RENDERER))

    def test_default_frame_size_rejects_the_tiny_stream(self):
        self.assert_rejected(
            b"error: scout-frames returned 0 complete frames (trailing bytes: 737280); expected 240 RGBA frames\n",
            full_size=True,
        )

    def test_renderer_failure_does_not_publish_even_after_a_full_stream(self):
        self.assert_rejected(b"error: scout-frames exited with status 1: fixture render failed\n",
                             renderer=self.executable("broken", RENDERER))

    def test_ffmpeg_failure_does_not_publish(self):
        self.executable("ffmpeg", "#!/usr/bin/env python3\nimport sys\nsys.exit('fixture encode failed')\n")
        env = dict(os.environ, PATH=str(self.root) + os.pathsep + os.environ["PATH"])
        self.assert_rejected(b"error: ffmpeg exited with status 1: fixture encode failed\n", env=env)
