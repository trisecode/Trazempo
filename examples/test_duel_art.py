"""Headless comparison of the clean study and its optional speed cel."""

from contextlib import ExitStack
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

import duel_study as study
from test_duel_study import VALIDATOR, VIEWER, checked, dodge_gap, rendered_rows


def raster_diffs(a, b):
    """Return (new ink, removed ink, changed color) counts by differing frame."""
    size = study.WIDTH * study.HEIGHT * 4
    with ExitStack() as stack:
        renders = [stack.enter_context(subprocess.Popen([VIEWER / "graph-frames", project],
                                                       stdout=subprocess.PIPE)) for project in (a, b)]
        result = {}
        for f in range(study.FRAMES):
            left, right = (render.stdout.read(size) for render in renders)
            if len(left) != size or len(right) != size:
                raise AssertionError(f"truncated frame {f}: {len(left)}/{len(right)} bytes")
            if left != right:
                pixels = [(x, y) for x, y in zip(left[::4], right[::4]) if x != y]
                result[f] = (sum(x == 255 for x, _ in pixels), sum(y == 255 for _, y in pixels),
                             sum(x != 255 and y != 255 for x, y in pixels))
        for render in renders:
            if render.stdout.read(1) or render.wait():
                raise AssertionError(f"graph-frames returned extra data or failed ({render.returncode})")
        return result


def hidden(*ids):
    return [{"id": node, "deltas": {"opacity": [[0, -1, "hold"]]}} for node in ids]


class DuelArtTest(unittest.TestCase):
    def test_smear_is_opt_in_and_replaces_only_two_native_exposures(self):
        with TemporaryDirectory(prefix="duel-speed-") as temp:
            root = Path(temp)
            clean, smear = root / "clean", root / "smear"
            command = [sys.executable, "-B", "examples/duel_study.py", "--validator", VALIDATOR]
            help_result = checked([*command, "--help"])
            self.assertIn("--smear", help_result.stdout)
            for project, options in ((clean, []), (smear, ["--smear"])):
                run = checked([*command, project, *options])
                self.assertEqual((run.stdout, run.stderr), ("Saved graph.json.\n", ""))
            self.assertEqual((clean / "graph.json").read_text(), study.build().to_json())
            self.assertEqual((smear / "graph.json").read_text(), study.build(smear=True).to_json())
            changes = raster_diffs(clean, smear)
            self.assertEqual(set(changes), {28, 29})
            for f, (added, removed, _) in changes.items():
                self.assertGreater(added, 1000, f"no visible elongation on f{f}")
                self.assertGreater(removed, 100, f"additive trail instead of replacement on f{f}")
            art = study.build(smear=True)
            courier, bearer = root / "courier", root / "bearer"
            art.save(courier, validator=VALIDATOR, edits=hidden("hammer_bearer"))
            art.save(bearer, validator=VALIDATOR, edits=hidden("courier"))
            c, b = rendered_rows(courier), rendered_rows(bearer)
            self.assertGreaterEqual(min(dodge_gap(c[f], b[f]) for f in range(25, 35)), 50)
            self.assertTrue(all(max(frame) == 867 for frame in b))
            self.assertEqual([f for f, frame in enumerate(b) if frame[867][0] < 1000], [32, 33, 34])

    def test_quarter_turn_draws_a_face_and_chest_plate_above_far_sleeve(self):
        with TemporaryDirectory(prefix="duel-turn-") as temp:
            root = Path(temp)
            art = study.build()
            face, chest = "hammer_bearer--quarter_face", "hammer_bearer--front_coat"
            clean = root / "clean"
            art.save(clean, validator=VALIDATOR)
            for node in (face, chest):
                unpainted = root / node
                art.save(unpainted, validator=VALIDATOR, edits=hidden(node))
                changes = raster_diffs(clean, unpainted)
                self.assertEqual(set(changes), set(range(13, 25)))
                self.assertTrue(all(recolored > 0 for _, _, recolored in changes.values()))
            nodes = {node["id"]: node for node in art.snapshot()["nodes"]}
            far_arm = nodes["hammer_bearer--left_arm"]
            self.assertEqual(nodes[chest]["parent"], far_arm["parent"])
            self.assertGreater(nodes[chest]["order"], far_arm["order"])


if __name__ == "__main__":
    unittest.main()
