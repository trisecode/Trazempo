"""Build reusable body controls for the native Trazempo graph evaluator."""

from typing import Optional

from .graph import Template


_Pair = tuple[float, float]


def body_template(*, torso_offset: _Pair = (0, -24),
                  left_shoulder_offset: _Pair = (-14, -18),
                  right_shoulder_offset: _Pair = (14, -18),
                  arm_lengths: _Pair = (22, 18),
                  leg_lengths: Optional[_Pair] = None,
                  left_leg_offset: _Pair = (-8, 0),
                  right_leg_offset: _Pair = (8, 0),
                  profile: Optional[str] = None,
                  elbow_limits: Optional[_Pair] = None,
                  knee_limits: Optional[_Pair] = None) -> Template:
    """Return a blank rig whose local IDs become namespaced on instantiation.

    Offsets are parent-local pixels. The hip sits at the instance origin;
    each arm has fixed (upper, forearm) lengths and a shoulder-local target.
    Attach hands to the solved ``*_wrist`` groups.

    Pass (thigh, shin) lengths to add ``*_leg`` controllers under the hip
    and ``*_ankle`` groups for feet. Leg offsets are hip-local and their
    ankle targets are instance-local. Without lengths, no leg nodes are added.

    Use profile="human" to bound the interior angles of both elbows (30–175°)
    and any knees (25–178°). These are artistic starting points, not medical
    limits. Override either pair with elbow_limits or knee_limits; without a
    profile, only explicitly supplied pairs are applied. A knee_limits override
    requires leg_lengths.
    """
    if knee_limits is not None and leg_lengths is None:
        raise ValueError("knee_limits requires leg_lengths")
    if profile == "human":
        if elbow_limits is None:
            elbow_limits = (30, 175)
        if knee_limits is None and leg_lengths is not None:
            knee_limits = (25, 178)
    elif profile is not None:
        raise ValueError("profile must be 'human' or None")

    rig = Template()
    hip = rig.group("hip")
    torso = rig.group("torso", parent=hip)

    def place(node: str, offset: _Pair) -> None:
        x, y = offset
        rig.set_keyframes(node, "x", [(0, x, "hold")])
        rig.set_keyframes(node, "y", [(0, y, "hold")])

    place(torso, torso_offset)
    for side, offset, bend in (("left", left_shoulder_offset, "counterclockwise"),
                               ("right", right_shoulder_offset, "clockwise")):
        shoulder = rig.group(f"{side}_shoulder", parent=torso)
        place(shoulder, offset)
        arm = rig.arm(f"{side}_arm", parent=shoulder, shoulder=(0, 0),
                      lengths=arm_lengths, bend=bend, joint_limits=elbow_limits)
        # Keep the historical target; custom limits may clamp the solved wrist.
        rig.set_keyframes(arm, "y", [(0, max(arm_lengths), "hold")])
        wrist = rig.group(f"{side}_wrist", parent=arm)
        rig.set_socket(wrist, "wrist")
    if leg_lengths is not None:
        for side, offset, bend in (("left", left_leg_offset, "counterclockwise"),
                                   ("right", right_leg_offset, "clockwise")):
            leg = rig.leg(f"{side}_leg", parent=hip, hip_offset=offset,
                          lengths=leg_lengths, bend=bend, joint_limits=knee_limits)
            x, y = offset
            rig.set_leg_targets(leg, [(0, (x, y + max(leg_lengths)), "hold")])
            ankle = rig.group(f"{side}_ankle", parent=leg)
            rig.set_socket(ankle, "wrist")
    return rig
