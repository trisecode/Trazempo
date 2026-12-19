"""Show weight with a two-hand carry: one shared path, planted feet (v0.11 T4).

Both wrists are keyed to the two box grips over one shared world path, so
contact is continuous at every phase boundary by construction. The body
answers the load through a :class:`CarryProfile`: an anticipatory torso coil
timed before the rise, a slower rise for heavy loads, and a knee-bend hip sink
in step with the braked settle before the release. The hips sink on the same
beat times as the load, so the leg targets can hold the neutral ankle
positions and both feet stay planted while the knees flex. Wrist targets are
shoulder-local, so the authored world path is converted through the instance
placement and the rotating torso frame before keying.
"""

from dataclasses import dataclass
from math import cos, radians, sin

from .manipulation import _PHASES, _root_placement, _shoulder_local
from .props import apply_hand_pose

__all__ = ['CarryProfile', 'apply_two_hand_carry', 'carry_profile']


@dataclass(frozen=True)
class CarryProfile:
    """Effort parameters for one weight class.

    ``anticipation`` holds both grips for that many seconds while the body
    coils; ``lift_scale`` stretches the authored lift window so heavy loads
    reach the apex later; ``lean`` pitches the torso toward the load in
    degrees; ``knee_bend`` sinks the hips by that fraction of the summed leg
    lengths; ``brake`` is the fraction of the final descent that decelerates
    through an ease-out settle instead of dropping linearly.
    """

    weight: str
    anticipation: float
    lift_scale: float
    lean: float
    knee_bend: float
    brake: float

    def __post_init__(self):
        if self.weight not in ('light', 'heavy'):
            raise ValueError(f'unknown weight: {self.weight}')
        if self.anticipation <= 0 or self.lift_scale <= 0 or self.knee_bend <= 0:
            raise ValueError('anticipation, lift_scale and knee_bend must be positive')
        if not 0 < self.brake < 1:
            raise ValueError('brake must be a fraction in (0, 1)')


_PROFILES = {
    'light': CarryProfile('light', 0.04, 1.0, 4.0, 0.08, 0.10),
    'heavy': CarryProfile('heavy', 0.22, 1.6, 14.0, 0.18, 0.30),
}


def carry_profile(weight: str) -> CarryProfile:
    """Return the effort profile for ``'light'`` or ``'heavy'``."""
    try:
        return _PROFILES[weight]
    except KeyError:
        raise ValueError(f'unknown weight: {weight}') from None


def apply_two_hand_carry(scene, actor, prop, proportions, *, times, rest, place,
                         lift, weight='light'):
    """Key both wrists, the box, the torso and the legs for a two-hand carry.

    The near arm takes the ``right`` grip and the far arm the ``left`` grip.
    ``times`` maps reach/grip/lift/place/release/end to increasing seconds;
    ``rest`` and ``place`` are box-root world positions. Returns a plan dict
    with the profile, the derived beats and the shared root path for testing.
    """
    order = [times[name] for name in _PHASES]
    if order != sorted(order) or len(set(order)) != len(order):
        raise ValueError('phase times must strictly increase')
    for grip in ('left', 'right'):
        if grip not in prop.grips:
            raise ValueError(f'prop needs a {grip} grip for a two-hand carry')
    if lift <= 0:
        raise ValueError('lift must be positive')
    profile = carry_profile(weight)
    grip_t, lift_t, place_t, release_t = (times[name] for name in
                                          ('grip', 'lift', 'place', 'release'))
    antic_t = grip_t + profile.anticipation
    apex_t = antic_t + profile.lift_scale * (lift_t - grip_t)
    settle_t = place_t + (1.0 - profile.brake) * (release_t - place_t)
    if not antic_t < apex_t < place_t:
        raise ValueError('the lift window does not fit between grip and place')
    if not place_t < settle_t < release_t:
        raise ValueError('the brake window does not fit between place and release')
    drop = profile.knee_bend * sum(proportions.leg_lengths)

    def lean_at(t):
        if t <= grip_t:
            return 0.0
        if t <= antic_t:
            return profile.lean * (t - grip_t) / (antic_t - grip_t)
        if t <= release_t:
            return profile.lean
        return profile.lean * (1.0 - (t - release_t) / (times['end'] - release_t))

    def hip_at(t):
        # The knees answer the load while LOWERING: the hips sink toward the
        # planted ankles in step with the braked descent, hold through the
        # release, and straighten once the hands let go.
        if t <= place_t:
            return 0.0
        if t <= settle_t:
            return drop * (t - place_t) / (settle_t - place_t)
        if t <= release_t:
            return drop
        return drop * (1.0 - (t - release_t) / (times['end'] - release_t))

    # The box path from the grip to the release is the shared spine: both
    # wrist targets and the prop root key the same times, so contact holds
    # at every boundary by construction. The settle segment is eased on the
    # tracks that ride it (arms and box alike), keeping the brake exact.
    root_path = [
        (grip_t, rest, 'linear'),
        (antic_t, rest, 'linear'),
        (apex_t, (rest[0], rest[1] - lift), 'linear'),
        (place_t, (place[0], place[1] - lift), 'linear'),
        (settle_t, (place[0], place[1] - profile.brake * lift), 'ease_out'),
        (release_t, place, 'linear'),
    ]
    prop_keys = [(0.0, rest, 'hold'), (times['reach'], rest, 'linear')] + root_path
    prop_keys[-1] = (release_t, place, 'hold')
    scene.set_keyframes(prop.root_id, 'x', [(t, v[0], c) for t, v, c in prop_keys])
    scene.set_keyframes(prop.root_id, 'y', [(t, v[1], c) for t, v, c in prop_keys])

    (rx, ry), scale = _root_placement(scene, actor)
    neutral = proportions.neutral_targets()

    def target(world, lean, hip_y, shoulder):
        """Convert a world wrist point into shoulder-local units under lean."""
        ux = (world[0] - rx) / scale
        uy = (world[1] - ry) / scale - hip_y
        c, s = cos(radians(lean)), sin(radians(lean))
        return (ux * c + uy * s - shoulder[0], -ux * s + uy * c - shoulder[1])

    for side, grip in (('near', 'right'), ('far', 'left')):
        shoulder = _shoulder_local(proportions, side)
        offset = prop.grips[grip]
        hand = neutral[f'arm.{side}.target']
        neutral_world = (rx + scale * (shoulder[0] + hand[0]),
                         ry + scale * (shoulder[1] + hand[1]))
        path = ([(0.0, neutral_world, 'hold'), (times['reach'], neutral_world, 'linear')]
                + [(t, (w[0] + offset[0], w[1] + offset[1]), c) for t, w, c in root_path]
                + [(times['end'], neutral_world, 'linear')])
        keys = [(t, target(w, lean_at(t), hip_at(t), shoulder), c) for t, w, c in path]
        for channel, axis in (('x', 0), ('y', 1)):
            scene.set_keyframes(actor.node_id(f'arm.{side}.target'), channel,
                                [(t, v[axis], c) for t, v, c in keys])

    # The body keys ride the same beats: the torso coils toward the load while
    # the grips hold, the hips sink against the braked descent, and both
    # settle back once the hands let go.
    beats = (0.0, times['reach'], grip_t, antic_t, apex_t, place_t, settle_t,
             release_t, times['end'])
    lean_keys = [(0.0, 0.0, 'hold')] + [(t, lean_at(t), 'linear') for t in beats[1:]]
    hip_keys = [(0.0, 0.0, 'hold')] + [(t, hip_at(t), 'linear') for t in beats[1:]]
    scene.set_keyframes(actor.node_id('torso'), 'rotation', lean_keys)
    scene.set_keyframes(actor.node_id('head'), 'rotation',
                        [(t, -0.5 * v, c) for t, v, c in lean_keys])
    scene.set_keyframes(actor.node_id('hip'), 'y', hip_keys)

    # Feet stay planted: hold both ankle targets at neutral while the hips
    # sink toward them, which flexes the knees without lifting a sole.
    for side in ('near', 'far'):
        scene.set_leg_targets(actor.node_id(f'leg.{side}.target'),
                              [(0.0, neutral[f'leg.{side}.target'], 'hold')])
        apply_hand_pose(scene, actor, side, 'open', 0.0)
        apply_hand_pose(scene, actor, side, 'grip', grip_t)
        apply_hand_pose(scene, actor, side, 'release', release_t)

    return {
        'profile': profile,
        'beats': {'reach': times['reach'], 'grip': grip_t, 'anticipation': antic_t,
                  'apex': apex_t, 'place': place_t, 'settle': settle_t,
                  'release': release_t, 'end': times['end']},
        'root_path': prop_keys,
    }
