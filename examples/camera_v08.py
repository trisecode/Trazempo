"""Generate editable A/B/C camera studies for the locked v0.7 Pip plate."""

import argparse
from bisect import bisect_right
from dataclasses import dataclass
from math import ceil, pi, sin
import os
from pathlib import Path
import subprocess

from trazempo.camera import Camera2D
from trazempo.camera_effects import Cue, apply_effects
from trazempo.camera_follow import follow_camera
from trazempo.camera_layers import ParallaxLayer, apply_parallax
from trazempo.graph import GraphError

if __package__:
    from .cast_v07 import build
else:
    from cast_v07 import build

ROOT = Path(__file__).resolve().parents[1]


@dataclass(frozen=True)
class Choreography:
    camera: Camera2D
    cut: int
    speed: Cue
    dust: Cue
    shake: Cue


def _mix(a, b, u):
    return a + (b - a) * u


def _ease(frame, start, end):
    u = min(1, max(0, (frame - start) / (end - start)))
    return u * u * (3 - 2 * u)


def _positions(motion, count, fps):
    # Body tracks are piecewise linear, in the court's world coordinates.
    tracks = {axis: keys for role, axis, keys in motion.tracks if role == 'hip'}

    def samples(keys):
        times, values = zip(*keys)
        for frame in range(count):
            t = frame / fps
            right = bisect_right(times, t)
            if right == 0 or right == len(times):
                yield values[right - 1 if right else 0]
            else:
                u = (t - times[right - 1]) / (times[right] - times[right - 1])
                yield _mix(values[right - 1], values[right], u)

    return tuple(tuple(samples(tracks[axis])) for axis in 'xy')


def choreograph(motion, *, fps, viewport):
    """Turn the shared cast score and world landmarks into sampled shot tracks."""
    width, height = viewport
    cx, cy = width / 2, height / 2
    count = round(motion.score.duration * fps)
    beats = {beat.action: round(motion.score.span(beat.action)[0] * fps) for beat in motion.score.beats}
    run, brake, squat, rise, punch, recover = (beats[name] for name in (
        'run', 'brake', 'squat', 'rise', 'punch', 'recover'))
    cut = punch + round(.4 * (recover - punch))  # loaded shoulder, not the hit
    heel = next(c for c in motion.contacts if (c.action, c.role) == ('brake', 'leg.near.heel'))
    hit = next(c for c in motion.contacts if (c.action, c.role) == ('punch', 'arm.near.hand'))
    impact = ceil(round(hit.start * fps, 9))  # first exposure at or after contact
    torso = motion.proportions.torso_length
    hip_x, hip_y = _positions(motion, count, fps)

    lead = .092 * width
    lane_y = cy + .02 * height
    stopped_x = hip_x[squat] + .052 * width
    stopped_y = hip_y[squat] - .42 * torso
    depth_y = hip_y[rise] - .42 * torso
    risen_y = hip_y[punch] - .52 * torso
    hit_x, hit_y = hit.point
    attack = (hit_x - .01 * width, hit_y + .42 * torso)
    release = recover + round(.1 * fps)
    settled = count - 1 - round(.125 * fps)
    targets, scales = [], []
    for frame in range(count):
        if frame < run:
            u = _ease(frame, run // 3, run)
            x, y, scale = _mix(cx, hip_x[frame] + lead, u), _mix(cy, lane_y, u), _mix(1, 1.18, u)
        elif frame < brake:
            u = _ease(frame, run, brake)
            x, y, scale = hip_x[frame] + lead, lane_y, _mix(1.18, 1.25, u)
        elif frame < squat:
            u = _ease(frame, brake, squat)
            coast = .028 * width * sin(pi * (frame - brake) / (squat - brake))
            x = _mix(hip_x[brake] + lead, stopped_x, u) + coast
            y, scale = _mix(lane_y, stopped_y, u), 1.25
        elif frame < rise:
            u = _ease(frame, squat, rise)
            x, y, scale = stopped_x, _mix(stopped_y, depth_y, u), _mix(1.25, 1.6, u)
        elif frame < cut:
            u = _ease(frame, rise, punch)
            x, y, scale = stopped_x, _mix(depth_y, risen_y, u), _mix(1.6, 1.52, u)
        else:
            u = _ease(frame, release, settled)
            x, y, scale = _mix(attack[0], cx, u), _mix(attack[1], cy, u), _mix(1.83, 1, u)
        targets.append((x, y))
        scales.append(scale)

    # Lead is built into the targets so the tiny backward settle never flips it.
    camera = follow_camera(targets, fps=fps, viewport=viewport, bounds=(0, 0, width, height),
                           smoothing=.38, cuts=(cut,), zoom=scales)
    speed = Cue(run, brake - run, .68, (hip_x[run], hip_y[run] - .16 * torso), hip_x[brake] - hip_x[run])
    dust = Cue(ceil(round(heel.start * fps, 9)), round(.625 * fps), .95, heel.point)
    return Choreography(camera, cut, speed, dust, Cue(impact, round(.2 * fps), .95, hit.point))


def compose(plate, plan):
    """Return the directed and effects scenes, leaving the plate untouched."""
    # Only the painted horizon moves late. Opaque sky, the entire floor and
    # the near buttresses stay on the bounded primary camera with the actor.
    distance = tuple(n['id'] for n in plate.snapshot()['nodes']
                     if n['parent'] == 'solstice-court' and -18 <= n['order'] <= -6)
    directed = apply_parallax(plate, plan.camera, reference_center=(plate.width / 2, plate.height / 2),
                              layers=(ParallaxLayer('court-distance', distance, .55),))
    return directed, apply_effects(directed, speed=plan.speed, dust=plan.dust, shake=plan.shake)


def write_pilot(output, *, validator):
    """Generate missing projects; verify but don't overwrite existing ones."""
    locked = ROOT / 'exports/trazempo-v07-live/short/project'
    plate, result, _ = build('short')
    if plate.to_json().encode() != (locked / 'graph.json').read_bytes():
        raise ValueError('Pip graph differs from the locked v0.7 plate')
    plan = choreograph(result.motion, fps=plate.fps, viewport=(plate.width, plate.height))
    for name, scene in zip(('fixed', 'directed', 'effects'), (plate, *compose(plate, plan))):
        project = Path(output) / name / 'project'
        if project.exists():
            if (project / 'graph.json').read_bytes() != scene.to_json().encode():
                raise ValueError(f'existing project does not match the authored take: {project}')
            subprocess.run([validator, project], check=True)
        else:
            project.parent.mkdir(parents=True, exist_ok=True)
            scene.save(project, validator=validator, edits_from=locked)
    return plan


def main():
    parser = argparse.ArgumentParser(description=__doc__, epilog=(
        'Run after sourcing target/v08/env.sh (TRAZEMPO_GRAPH must point to the '
        'cached native validator). Output: target/v08/pip/{fixed,directed,effects}/project.'))
    parser.parse_args()
    try:
        plan = write_pilot(ROOT / 'target/v08/pip', validator=os.environ['TRAZEMPO_GRAPH'])
    except (GraphError, KeyError, OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f'error: {error}\n')
    print(f'Pip A/B/C projects: anticipation f{plan.cut}, heel f{plan.dust.start}, '
          f'impact f{plan.shake.start} (zero-based).')


if __name__ == '__main__':
    main()
