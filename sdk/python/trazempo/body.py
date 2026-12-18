"""Build reusable body controls for the native Trazempo graph evaluator."""

from .graph import Template


_Pair = tuple[float, float]


def body_template(*, torso_offset: _Pair = (0, -24),
                  left_shoulder_offset: _Pair = (-14, -18),
                  right_shoulder_offset: _Pair = (14, -18),
                  arm_lengths: _Pair = (22, 18)) -> Template:
    """Return a blank rig whose local IDs become namespaced on instantiation.

    Offsets are parent-local pixels. The hip sits at the instance origin;
    each arm has fixed (upper, forearm) lengths and a shoulder-local target.
    Attach lower-body parts to ``hip`` and hands to the solved ``*_wrist`` groups.
    """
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
                      lengths=arm_lengths, bend=bend)
        # The longer segment length lies between the folded and extended limits.
        rig.set_keyframes(arm, "y", [(0, max(arm_lengths), "hold")])
        wrist = rig.group(f"{side}_wrist", parent=arm)
        rig.set_socket(wrist, "wrist")
    return rig
