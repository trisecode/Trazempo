"""Write offscreen cast fixtures for the native 96 Hz facing-actions probe."""

import argparse
from dataclasses import asdict
import json
from pathlib import Path

from .cast_v07 import BODIES, FLOOR, WIDTH, build, stage_only

SIDES = ('near', 'far')
LANDMARKS = ('hip', 'torso', 'head') + tuple(role for side in SIDES for role in (
    f'arm.{side}.shoulder', f'arm.{side}.elbow', f'arm.{side}.hand', f'arm.{side}.palm',
    f'leg.{side}.root', f'leg.{side}.knee', f'leg.{side}.boot', f'leg.{side}.heel', f'leg.{side}.toe',
))


def write_fixtures(output):
    """Write six SDK snapshots and the authored intervals; Rust validates the graphs."""
    output = Path(output)
    try:
        output.mkdir()
    except FileExistsError:
        raise FileExistsError(f'output already exists: {output}') from None
    stage = sorted(node['id'] for node in stage_only().snapshot()['nodes'])
    for body in BODIES:
        scene, result, actor = build(body)
        motion = result.motion
        take = output / body
        take.mkdir()
        (take / 'right.json').write_text(scene.to_json(), encoding='utf-8')
        actor.face('left')
        # The SDK faces about the root pivot. Explicitly place that root at
        # WIDTH so the existing instance-space travel and plants map to WIDTH-x.
        scene.set_keyframes(actor.root_id, 'x', [(0, WIDTH, 'hold')])
        hip = next(keys for role, axis, keys in motion.tracks if (role, axis) == ('hip', 'x'))
        for i in range(2):  # The cast's actor wash is outside the actor, but isn't part of the court.
            scene.set_keyframes(f'actor-wash-{i}', 'x', [(t, WIDTH-x, 'linear') for t, x in hip])
        (take / 'left.json').write_text(scene.to_json(), encoding='utf-8')
        score = dict(root=actor.root_id, floor=FLOOR, mirror_offset=WIDTH, stage=stage,
                     landmarks={role: actor.node_id(role) for role in LANDMARKS},
                     limbs={f'{kind}.{side}': actor.node_id(f'{kind}.{side}.target')
                            for kind in ('arm', 'leg') for side in SIDES},
                     spans={beat.action: motion.score.span(beat.action) for beat in motion.score.beats},
                     contacts=[asdict(c) for c in motion.contacts], flights=motion.flights)
        (take / 'score.json').write_text(json.dumps(score, sort_keys=True, allow_nan=False) + '\n', encoding='utf-8')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, help='new directory under private scratch')
    try:
        write_fixtures(parser.parse_args().output)
    except OSError as error:
        parser.exit(1, f'error: {error}\n')
    print(f'Wrote {len(BODIES)} cast profiles in both directions.')


if __name__ == '__main__':
    main()
