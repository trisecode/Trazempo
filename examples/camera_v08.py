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
    from .cast_v07 import CAST, build
    from .character_rigs import CAST as PROFILES
else:
    from cast_v07 import CAST, build
    from character_rigs import CAST as PROFILES

ROOT = Path(__file__).resolve().parents[1]
TAKES = ('fixed', 'directed', 'effects')
_PIP = next(profile for body, _, profile in PROFILES if body == 'short')
_PUNCH_SCALE = 1.83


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


def _extra_room(proportions, width, height):
    """Measure growth from the approved Pip frame, in world pixels."""
    vertical = proportions.torso_length + sum(proportions.leg_lengths) - _PIP.torso_length - sum(_PIP.leg_lengths)
    horizontal = sum(proportions.arm_lengths) - sum(_PIP.arm_lengths) + 2 * (proportions.torso_width - _PIP.torso_width)
    # Compare the extra vertical span to the equivalent room for a wide
    # shoulder-and-arm silhouette at the viewport's fixed aspect ratio.
    room = max(0, .82 * vertical, horizontal * height / width)
    punch_crop = height * (1 - 1 / _PUNCH_SCALE)
    return max(0, vertical), room / punch_crop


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
    extra_height, lens_room = _extra_room(motion.proportions, width, height)

    def fit_scale(scale):
        # Give back part of the crop, not part of the beat. Neutral and Pip
        # retain their exact scale.
        return scale / (1 + (scale - 1) * lens_room)

    hip_x, hip_y = _positions(motion, count, fps)

    lead = .092 * width
    lane_y = cy + .02 * height - .25 * extra_height
    stopped_x = hip_x[squat] + .052 * width
    stopped_y = hip_y[squat] - .42 * torso + .12 * extra_height
    depth_y = hip_y[rise] - .42 * torso + .12 * extra_height
    # Keep the planted soles in frame as taller heads rise and arms extend.
    risen_y = hip_y[punch] - .52 * torso + .18 * extra_height
    hit_x, hit_y = hit.point
    # Reserve 12 screen pixels of opaque court around the held attack shot:
    # enough for the lens translation (up to 10 px) and edge antialiasing.
    half_w, half_h = ((center + 12) / fit_scale(_PUNCH_SCALE) for center in (cx, cy))
    attack = (min(width - half_w, max(half_w, hit_x - .01 * width)),
              min(height - half_h, max(half_h, hit_y + .42 * torso + .21 * extra_height)))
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
            # A little more release before the cut protects a taller standing
            # silhouette and keeps the cut distinct with the adapted lens.
            x, y, scale = stopped_x, _mix(depth_y, risen_y, u), _mix(1.6, 1.52 - .23 * lens_room, u)
        else:
            u = _ease(frame, release, settled)
            x, y, scale = _mix(attack[0], cx, u), _mix(attack[1], cy, u), _mix(_PUNCH_SCALE, 1, u)
        targets.append((x, y))
        scales.append(fit_scale(scale))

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


def write_take(body, output, *, validator):
    """Generate one body's missing projects; verify but don't overwrite existing ones."""
    locked = ROOT / 'exports/trazempo-v07-live' / body / 'project'
    plate, result, _ = build(body)
    if plate.to_json().encode() != (locked / 'graph.json').read_bytes():
        raise ValueError(f'{CAST[body].name} graph differs from the locked v0.7 plate')
    plan = choreograph(result.motion, fps=plate.fps, viewport=(plate.width, plate.height))
    for name, scene in zip(TAKES, (plate, *compose(plate, plan))):
        project = Path(output) / name / 'project'
        if project.exists():
            if (project / 'graph.json').read_bytes() != scene.to_json().encode():
                raise ValueError(f'existing project does not match the authored take: {project}')
            subprocess.run([validator, project], check=True)
        else:
            project.parent.mkdir(parents=True, exist_ok=True)
            scene.save(project, validator=validator, edits_from=locked)
    return plan


def write_pilot(output, *, validator):
    """Generate missing projects; verify but don't overwrite existing ones."""
    return write_take('short', output, validator=validator)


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
