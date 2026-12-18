"""Two prop-free profile studies: walk into a run, and squat then rise.

    from anatomy_lower import build
    graph = build('walk')                  # or 'squat'
    graph.save(new_directory, validator=prebuilt_validate_graph)

Beats are in exposures, angles are screen-space degrees. The walk feet are
placed in world coordinates; actor and ground ticks share a tracking camera.
"""

from bisect import bisect_right
from dataclasses import dataclass
from math import cos, hypot, pi, radians, sin

from trazempo.graph import SceneGraph, Template, line, rect, stroke
from trazempo.pose_blend import FixedArm

if __package__:
    from . import anatomy_contacts as art
    from .anatomy_contours import paint_limb
    from .cartoon import rgba
else:
    import anatomy_contacts as art
    from anatomy_contours import paint_limb
    from cartoon import rgba

WIDTH, HEIGHT, FPS, FLOOR = 960, 720, 24, 648
FRAMES = {'walk': 136, 'squat': 120}
SIDES = ('near', 'far')
ARMS, LEGS = (30, 175), (25, 178)
SQUAT_HEELS = (479, 427)


@dataclass(frozen=True)
class Step:
    strike: int
    stance: int
    heel: float
    effort: float

    @property
    def flat(self):
        return self.strike + (3 if self.effort > .6 else 5)

    @property
    def roll(self):
        return art._lerp(self.flat, self.off, .56)

    @property
    def off(self):
        return self.strike + self.stance

    @property
    def strike_pitch(self):
        return art._lerp(-17, -13, self.effort)

    @property
    def off_pitch(self):
        return art._lerp(31, 39, self.effort)


def _ease(u):
    return u*u*(3 - 2*u)


def _effort(f):
    return _ease(min(1, max(0, (f - 34)/57)))


def _travel(f):
    """Integral of the eased speed ramp (7.6 to 20 world px per exposure)."""
    u = min(1, max(0, (f - 34)/57))
    return 450 + 7.6*f + 12.4*(57*u**3*(1 - .5*u) + max(0, f - 91))


# Alternate sides. Opening overlap becomes suspension as contact time shortens.
STEPS = tuple(Step(f, duration, _travel(f) + art._lerp(63, 77, _effort(f)), _effort(f))
              for f, duration in ((-42, 24), (-21, 24), (0, 24), (21, 24), (41, 22),
                                  (60, 18), (77, 13), (92, 10), (106, 10), (119, 10),
                                  (132, 10), (145, 10), (158, 10)))


def _curve(keys):
    """Shape-preserving cubic: carry velocity through beats, stop at extrema."""
    times, values = zip(*keys)
    rates = [(b - a)/(s - t) for (t, a), (s, b) in zip(keys, keys[1:])]
    tangents = [0, *(2*a*b/(a+b) if a*b > 0 else 0 for a, b in zip(rates, rates[1:])), 0]

    def sample(f):
        i = bisect_right(times, f) - 1
        if i < 0 or i == len(times) - 1:
            return values[max(0, i)]
        span = times[i+1] - times[i]
        u = (f - times[i])/span
        return (art._lerp(values[i], values[i+1], _ease(u))
                + span*u*(1-u)*((1-u)*tangents[i] - u*tangents[i+1]))
    return sample


def _pivot(x, landmark, pitch):
    return art._offset((x, FLOOR), art.SOLE[landmark], pitch, -1), pitch


def _swing(step, landing, u):
    """Draw one airborne arc between the exact released and landing ankles."""
    p, _ = _pivot(step.heel + 69, 'toe', step.off_pitch)
    q, _ = _pivot(landing.heel, 'heel', landing.strike_pitch)
    x, y = art._mix(p, q, _ease(u))
    lift = art._lerp(72, 99, step.effort)*sin(pi*u)**2*(1.20 - .40*u)
    # Fold the trailing boot, then present the heel forward before impact.
    pitch = art._lerp(step.off_pitch, landing.strike_pitch, _ease(u))
    pitch += art._lerp(5, 24, step.effort)*sin(pi*u)**2*(1.45 - .90*u)
    return (x, y - lift), pitch


def _walk_boot(f, steps):
    i = bisect_right([s.strike for s in steps], f) - 1
    s = steps[i]
    if f <= s.flat:
        p = s.strike_pitch*(1 - _ease((f - s.strike)/(s.flat - s.strike)))
        return _pivot(s.heel, 'heel', p)
    if f <= s.roll:
        return _pivot(s.heel, 'heel', 0)
    if f <= s.off:
        p = s.off_pitch*_ease((f - s.roll)/(s.off - s.roll))
        return _pivot(s.heel + 69, 'toe', p)
    landing = steps[i+1]
    return _swing(s, landing, (f - s.off)/(landing.strike - s.off))


def _bake_walk_boot(frames, steps):
    keys = [(f, *_walk_boot(f, steps)) for f in frames]
    # Refine fast rolls, then bound the remaining vertical chord error as in T3.
    dense = []
    for key, next_key in zip(keys, keys[1:]):
        dense.append(key)
        if abs(key[2] - next_key[2]) > 8:
            f = key[0] + .5
            dense.append((f, *_walk_boot(f, steps)))
    dense.append(keys[-1])
    radius = max(hypot(*point) for point in art.SOLE.values())
    guards = [radius*radians(q[2] - p[2])**2/8 for p, q in zip(dense, dense[1:])]
    return [(f, (x, y - max(a, b)), p)
            for (f, (x, y), p), a, b in zip(dense, [0, *guards], [*guards, 0])]


def _walk_body():
    beats = []
    for s, following in zip(STEPS, STEPS[1:]):
        e = s.effort
        high_at = art._lerp(s.strike + .63*(following.strike-s.strike),
                            .5*(s.off+following.strike), e)
        beats.extend(((s.strike, art._lerp(387, 391, e)),
                      (s.strike + art._lerp(4, 3, e), art._lerp(396, 417, e)),
                      (high_at, art._lerp(370, 378, e))))
    return _curve(beats)


def _walk_arm(phase, effort):
    rear = (1 + cos(phase))*.5
    heading = art._lerp(art._lerp(76, 66, effort), art._lerp(112, 137, effort), rear)
    interior = art._lerp(art._lerp(143, 87, effort), art._lerp(158, 135, effort), rear)
    return heading, interior, 7 + 12*sin(phase - .22)


def _squat_tracks():
    # Hips go back under the torso; hands lead the descent and lag the recovery.
    body = ((0, 474, 360, 2), (12, 474, 360, 2), (22, 469, 379, 7),
            (42, 432, 483, 29), (56, 417, 519, 36), (65, 418, 521, 36),
            (75, 426, 492, 31), (90, 458, 393, 13), (99, 475, 358, 0),
            (108, 473, 362, 3), (119, 474, 360, 2))
    arms = ((0, 104, 151, 5), (10, 103, 151, 5), (23, 84, 137, 10),
            (43, 47, 147, -8), (58, 34, 150, -9), (67, 35, 149, -6),
            (81, 50, 137, 2), (95, 87, 141, 12), (105, 110, 149, 9),
            (119, 104, 151, 5))
    return tuple(tuple(_curve(tuple(zip(keys[0], values))) for values in keys[1:])
                 for keys in (tuple(zip(*body)), tuple(zip(*arms))))


def _profile():
    rig = Template()
    rig.group('hip')
    rig.group('torso', parent='hip', order=30)
    art._figure_art(rig)
    for side in reversed(SIDES):
        near = side == 'near'
        arm = rig.arm(f'{side}_arm', parent='torso', shoulder=art.SHOULDERS[side],
                      lengths=art.ARM_LENGTHS, bend='clockwise', joint_limits=ARMS,
                      order=40 if near else 12)
        leg = rig.leg(f'{side}_leg', parent='hip', hip_offset=(12, 0) if near else (-14, 3),
                      lengths=art.LEG_LENGTHS, bend='counterclockwise', joint_limits=LEGS,
                      order=18 if near else 12)
        for kind, limb in (('arm', arm), ('leg', leg)):
            paint_limb(rig, limb, kind=kind, side=side)
        hand = art._socket(rig, f'{side}_hand', arm, 'wrist', order=2)
        boot = art._socket(rig, f'{side}_boot', leg, 'wrist', order=2)
        art._hand_art(rig, side, hand)
        art._boot_art(rig, side, boot)
        art._mark(rig, f'{side}_palm_grip', hand, art.PALM_GRIP)
        for label, point in art.SOLE.items():
            art._mark(rig, f'{side}_{label}', boot, point)
    return rig


def build(name):
    """Build an independent 960×720, 24 fps graph for 'walk' or 'squat'."""
    if name not in ('walk', 'squat'):
        raise ValueError("study must be 'walk' or 'squat'")
    count = FRAMES[name]
    scene = SceneGraph(WIDTH, HEIGHT, duration=count/FPS, fps=FPS)
    scene.shape('paper', rect((0, 0), (WIDTH, HEIGHT), fill=rgba('f5ece0')), order=-10)
    scene.shape('ground', rect((0, FLOOR), (WIDTH, HEIGHT-FLOOR), fill=rgba('e8dbc9')), order=-9)
    scene.shape('floor-edge', line((0, FLOOR), (WIDTH, FLOOR), stroke=stroke(rgba('c7b8a7'), 1)), order=-8)
    walking = name == 'walk'
    camera = scene.group('camera') if walking else None
    ids = scene.instantiate(_profile(), 'actor', parent=camera, order=1)

    def track(node, axis, values):
        scene.set_keyframes(node, axis, [(f/FPS, v, 'linear') for f, v in enumerate(values)])

    frames = range(count + 1)
    if walking:
        for x in range(0, int(_travel(count)) + WIDTH, 76):
            scene.shape(f'ground-mark-{x}', line((x, FLOOR+6), (x, FLOOR+15),
                        stroke=stroke(rgba('b8a692'), 2)), parent=camera)
        track(camera, 'x', [406 + 114*f/count - _travel(f) for f in frames])
        phase = _curve(tuple((s.strike, i*pi) for i, s in enumerate(STEPS, start=-2)))
        track(ids['hip'], 'x', [_travel(f) for f in frames])
        track(ids['hip'], 'y', map(_walk_body(), frames))
        track(ids['torso'], 'rotation', [3 + 11*_effort(f) + 1.8*cos(2*phase(f)-.7) for f in frames])
    else:
        body, arm_curves = _squat_tracks()
        for node, axis, curve in zip(('hip', 'hip', 'torso'), ('x', 'y', 'rotation'), body):
            track(ids[node], axis, map(curve, frames))

    for i, side in enumerate(SIDES):
        if walking:
            feet = _bake_walk_boot(frames, STEPS[i::2])
            angles = [_walk_arm(phase(f) + i*pi, _effort(f)) for f in frames]
        else:
            feet = [(0, *_pivot(SQUAT_HEELS[i], 'heel', 0))]
            angles = [tuple(c(max(0, f + 2*i)) + shift*i
                            for c, shift in zip(arm_curves, (-6, -3, 2))) for f in frames]
        scene.set_leg_targets(ids[f'{side}_leg'], [(f/FPS, p, 'linear') for f, p, _ in feet])
        scene.set_keyframes(ids[f'{side}_boot'], 'rotation',
                            [(f/FPS, pitch, 'linear') for f, _, pitch in feet])
        arm = FixedArm(art.ARM_LENGTHS, 'clockwise', ARMS, art.SHOULDERS[side])
        wrists = [arm.fk_wrist(heading, interior) for heading, interior, _ in angles]
        for axis, values in zip('xy', zip(*wrists)):
            track(ids[f'{side}_arm'], axis, values)
        track(ids[f'{side}_hand'], 'rotation', [a - (180-b) + wrist for a, b, wrist in angles])
    return scene
