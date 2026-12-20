"""Exercise the offscreen facing fixture command on a fresh directory."""

import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from examples.cast_v07 import BODIES, FLOOR, WIDTH, build, stage_only


def nodes(document):
    return {node['id']: node for node in document['nodes']}


class FacingActionFixtures(unittest.TestCase):
    def test_generated_profiles_keep_the_court_and_authored_score(self):
        with TemporaryDirectory(prefix='facing-actions-test-') as scratch:
            output = Path(scratch) / 'fixtures'
            command = [sys.executable, '-B', '-m', 'examples.facing_actions', str(output)]
            run = subprocess.run(command, capture_output=True, text=True, timeout=30)
            self.assertEqual((run.returncode, run.stdout, run.stderr),
                             (0, 'Wrote 3 cast profiles in both directions.\n', ''))
            self.assertEqual(sorted(p.name for p in output.iterdir()), sorted(BODIES))
            stage = nodes(json.loads(stage_only().to_json()))
            for body in BODIES:
                with self.subTest(body=body):
                    take = output / body
                    self.assertEqual(sorted(p.name for p in take.iterdir()),
                                     ['left.json', 'right.json', 'score.json'])
                    scene, result, actor = build(body)
                    motion = result.motion
                    right = json.loads((take / 'right.json').read_bytes())
                    left = json.loads((take / 'left.json').read_bytes())
                    score = json.loads((take / 'score.json').read_bytes())
                    self.assertEqual((take / 'right.json').read_text(encoding='utf-8'), scene.to_json())
                    self.assertEqual(score['floor'], FLOOR)
                    self.assertEqual(score['mirror_offset'], WIDTH)
                    self.assertEqual(score['root'], actor.root_id)
                    self.assertEqual(score['stage'], sorted(stage))
                    self.assertEqual(score['spans'], {beat.action: list(motion.score.span(beat.action))
                                                     for beat in motion.score.beats})
                    self.assertEqual(score['flights'], [list(flight) for flight in motion.flights])
                    self.assertEqual(score['contacts'], [
                        dict(action=c.action, role=c.role, point=list(c.point), start=c.start, end=c.end)
                        for c in motion.contacts
                    ])
                    self.assertEqual({role: score['landmarks'][role] for role in {c.role for c in motion.contacts}},
                                     {role: actor.node_id(role) for role in {c.role for c in motion.contacts}})
                    self.assertEqual({key: left[key] for key in left if key != 'nodes'},
                                     {key: right[key] for key in right if key != 'nodes'})
                    rnodes, lnodes = nodes(right), nodes(left)
                    self.assertEqual(rnodes.keys(), lnodes.keys())
                    for key in stage:
                        self.assertEqual(lnodes[key], stage[key])
                    for i in range(2):
                        key = f'actor-wash-{i}'
                        self.assertEqual(lnodes.pop(key)['motion']['x'],
                                         [[t, WIDTH - x, curve] for t, x, curve in rnodes.pop(key)['motion']['x']])
                    self.assertEqual(lnodes.pop(actor.root_id), {
                        **rnodes.pop(actor.root_id), 'facing': {'initial': 'left', 'turns': []},
                        'motion': {'x': [[0, WIDTH, 'hold']]},
                    })
                    self.assertEqual(lnodes, rnodes)

            before = {p: p.read_bytes() for p in output.glob('*/*.json')}
            run = subprocess.run(command, capture_output=True, text=True, timeout=30)
            self.assertEqual((run.returncode, run.stdout, run.stderr),
                             (1, '', f'error: output already exists: {output}\n'))
            self.assertEqual({p: p.read_bytes() for p in output.glob('*/*.json')}, before)


if __name__ == '__main__':
    unittest.main()
