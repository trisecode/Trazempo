import math
import unittest

from trazempo.graph import SceneGraph
from trazempo.pose_blend import FixedArm


class PoseBlendTests(unittest.TestCase):
    def test_shortest_wrap_and_fixed_bend_on_both_sides(self):
        for bend, sign in (("clockwise", 1), ("counterclockwise", -1)):
            with self.subTest(bend=bend):
                arm = FixedArm((3, 4), bend, (30, 175), shoulder=(2, -1))
                # Upper heads left at the midpoint (not right); a 90° interior
                # puts the forearm vertically on the selected side of the ray.
                contact = arm.fk_wrist(190, 90)
                tracks = arm.bake([(0, 170, 90), (1, -170, 90), (3, -170, 90)],
                                  [(1, contact)], engage=(.75, 1), release=(2, 2.25),
                                  max_step=.25)
                for axis, expected in (("x", -1), ("y", -1 + 4 * sign)):
                    values = {time: value for time, value, _ in tracks[axis]}
                    self.assertAlmostEqual(values[.5], expected, places=12)

    def test_weighted_approach_moving_contact_and_release_bake_as_editable_tracks(self):
        arm = FixedArm((8, 6), "clockwise", (30, 175))
        first, last = arm.fk_wrist(20, 110), arm.fk_wrist(25, 120)
        fk = [(0, 80, 125), (1, 20, 110), (2, 25, 120), (3, 75, 125)]
        tracks = arm.bake(fk, [(1, first), (2, last)], engage=(.5, 1),
                         release=(2, 2.5), max_step=.25)
        graph = SceneGraph(80, 60, duration=3, fps=24)
        node = graph.arm("arm", shoulder=(0, 0), lengths=(8, 6), bend="clockwise",
                         joint_limits=(30, 175))
        for axis, keys in tracks.items():
            graph.set_keyframes(node, axis, keys)
        motion = graph.snapshot()["nodes"][0]["motion"]
        self.assertEqual(set(motion), {"x", "y"})
        for i, axis in enumerate(("x", "y")):
            keys = motion[axis]
            self.assertEqual([key[0] for key in keys], [j / 12 for j in range(13)])
            values = {time: value for time, value, _ in keys}
            for time, point in ((1, first), (1.5, tuple((a + b) / 2 for a, b in zip(first, last))),
                                (2, last), (.75, tuple((a + b) / 2 for a, b in
                                    zip(arm.fk_wrist(29.375, 112.34375), first))),
                                (2.25, tuple((a + b) / 2 for a, b in
                                    zip(arm.fk_wrist(32.8125, 120.78125), last)))):
                self.assertAlmostEqual(values[time / 3], point[i], places=12)
            for before, middle, after in zip(keys, keys[1:], keys[2:]):
                def slope(left, right, at_end):
                    t, v, curve = left
                    u, w, _ = right
                    if curve == "hold":
                        return 0
                    _, p, _, q = curve["bezier"]
                    return (w - v) * 3 * (1 - q if at_end else p) / (u - t)
                self.assertAlmostEqual(slope(before, middle, True), slope(middle, after, False))

    def test_rejects_outside_angles_targets_and_unmatched_switches(self):
        arm = FixedArm((8, 6), "clockwise", (30, 175))
        pose = [(0, 0, 90), (3, 0, 90)]
        matched = arm.fk_wrist(0, 90)
        for angle in (29.99, 175.01):
            with self.subTest(angle=angle), self.assertRaisesRegex(ValueError, "FK interior outside joint_limits"):
                arm.bake([(0, 0, angle), pose[1]], [(1, matched)], engage=(.5, 1), release=(2, 2.5))
        for target in ((2.1, 0), (13.999, 0)):
            with self.subTest(target=target), self.assertRaisesRegex(ValueError, "contact target outside safe reach"):
                arm.bake(pose, [(1, target)], engage=(.5, 1), release=(2, 2.5))
        for contact, time in (([(1, (10, 0)), (2, matched)], 1), ([(1, matched), (2, (10, 0))], 2)):
            with self.subTest(time=time), self.assertRaisesRegex(ValueError, f"FK and contact do not match at {time}s"):
                arm.bake(pose, contact, engage=(.5, 1), release=(2, 2.5))

    def test_rejects_curve_crossing_inner_reach_even_if_its_keys_are_reachable(self):
        arm = FixedArm((8, 6), "clockwise", (60, 175))
        first, last = arm.fk_wrist(0, 90), arm.fk_wrist(180, 90)
        fk = [(0, 0, 90), (1, 0, 90), (2, 180, 90), (3, 180, 90)]
        with self.assertRaisesRegex(ValueError, "baked curve leaves safe reach"):
            arm.bake(fk, [(1, first), (2, last)], engage=(.5, 1), release=(2, 2.5), max_step=1)

    def test_rejects_invalid_timeline_and_key_budget(self):
        arm = FixedArm((8, 6), "clockwise", (30, 175))
        fk = [(0, 0, 90), (3, 0, 90)]
        point = [(1, arm.fk_wrist(0, 90))]
        with self.assertRaisesRegex(ValueError, "expected ordered engage and release windows inside FK keys"):
            arm.bake(fk, point, engage=(.5, 2.5), release=(2, 3))
        with self.assertRaisesRegex(ValueError, "bake exceeds 256 keys"):
            arm.bake(fk, point, engage=(.5, 1), release=(2, 2.5), max_step=.001)

    def test_fk_rejects_invalid_geometry_and_unrepresentable_margin(self):
        for lengths, bend in (((0, 6), "clockwise"), ((8, 6), "forward")):
            with self.subTest(lengths=lengths, bend=bend), self.assertRaises(ValueError):
                FixedArm(lengths, bend, (30, 175))
        arm = FixedArm((8, 6), "clockwise", (30, 175))
        point = arm.fk_wrist(0, 90)
        self.assertAlmostEqual(math.hypot(*point), 10)
        with self.assertRaisesRegex(ValueError, "contact target outside safe reach"):
            arm.bake([(0, 0, 175), (3, 0, 175)], [(1, arm.fk_wrist(0, 175))],
                     engage=(.5, 1), release=(2, 2.5))
