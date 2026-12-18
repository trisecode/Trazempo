"""Public authoring/export tests for the profile reach study."""

import errno
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from trazempo.graph import SceneGraph

ROOT = Path(__file__).resolve().parents[1]
VALIDATOR = ROOT / 'target/debug/examples/validate_graph'
EXAMPLE = ROOT / 'examples/anatomy_reach.py'


class ReachTests(unittest.TestCase):
    def test_uses_first_reachable_body_and_rejects_both_ends_of_envelope(self):
        from trazempo.reach import BodyPose, PalmPose, reach_pose

        neutral = BodyPose((320, 352))
        lean_only = BodyPose(neutral.hip, 16)
        lean = BodyPose(neutral.hip, 16, (16, -2))
        stepped = BodyPose((428, 376), 17, (14, -2))
        poses = (neutral, lean_only, lean, stepped)
        profile = dict(shoulder=(6, -144), lengths=(104, 96), limits=(30, 175), palm_offset=(42, 0))
        for target, expected in (((514, 251), neutral), ((607, 251), lean), ((708, 251), stepped)):
            with self.subTest(target=target):
                self.assertIs(reach_pose(PalmPose(target, -18), poses, **profile), expected)
        for target in ((900, 251), (368, 208)):
            with self.subTest(target=target), self.assertRaisesRegex(
                    ValueError, '^no candidate body pose reaches the palm target$'):
                reach_pose(PalmPose(target, 0), (neutral,), **profile)

    def test_step_without_prior_weight_transfer_does_not_modify_graph(self):
        from anatomy_reach import NEUTRAL, PALM_OFFSET, reach_template, STEP, SUPPORT, SWING
        from trazempo.reach import PalmPose, author_reach

        graph = SceneGraph(900, 680, duration=9, fps=24)
        ids = graph.instantiate(reach_template(), 'actor')
        before = graph.to_json()
        with self.assertRaisesRegex(ValueError, '^move the body over the support sole before toe roll$'):
            author_reach(graph, ids, body=[(0, NEUTRAL)], palm=[(0, PalmPose((410, 329), 14))],
                         palm_offset=PALM_OFFSET, support_heel=SUPPORT, swing_heel=SWING, step=STEP)
        self.assertEqual(graph.to_json(), before)

    def test_public_export_and_control_keep_same_world_request(self):
        with TemporaryDirectory(prefix='anatomy-reach-test-') as temp:
            projects = []
            for mode, flag in (('reach', []), ('control', ['--uncompensated'])):
                project = Path(temp) / mode
                command = [sys.executable, '-B', EXAMPLE, project, '--validator', VALIDATOR, *flag]
                result = subprocess.run(command, capture_output=True, text=True, timeout=20)
                self.assertEqual((result.returncode, result.stdout, result.stderr),
                                 (0, 'Saved graph.json.\n', ''))
                graph = project / 'graph.json'
                before = graph.read_bytes()
                result = subprocess.run(command, capture_output=True, text=True, timeout=20)
                self.assertEqual((result.returncode, result.stdout, result.stderr),
                                 (1, '', f"error: [Errno {errno.EEXIST}] {os.strerror(errno.EEXIST)}: '{project}'\n"))
                self.assertEqual(graph.read_bytes(), before)
                self.assertEqual(list(project.iterdir()), [graph])
                projects.append({node['id']: node for node in json.loads(before)['nodes']})
            reach, control = projects
            self.assertEqual(reach['request'], control['request'])
            for control_id in ('hip', 'torso', 'shoulder', 'near_leg', 'near_boot'):
                node = f'actor--{control_id}'
                self.assertNotEqual(reach[node]['motion'], control[node]['motion'])
            for graph in projects:
                for node, limits in (('near_arm', [30, 175]), ('far_arm', [30, 175]),
                                     ('near_leg', [25, 178]), ('far_leg', [25, 178])):
                    self.assertEqual(graph[f'actor--{node}']['arm']['joint_limits'], limits)
                    self.assertNotIn('max_stretch', graph[f'actor--{node}'])
            self.assertEqual(sorted(p.name for p in Path(temp).iterdir()), ['control', 'reach'])


if __name__ == '__main__':
    unittest.main()
