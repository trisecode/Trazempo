"""Build the isolated, full-profile S7 punch and two-handed hammer studies.

    build('punch')   # 84 exposures, 3.5 s
    build('hammer')  # 108 exposures, 4.5 s

Beat times are exposures at 24 Hz. Angles are screen degrees (+X forward,
+Y down); both takes bake to editable v3 target and rotation tracks.
"""

from bisect import bisect_right

from trazempo.graph import SceneGraph, Template, rect
from trazempo.pose_blend import FixedArm, _slopes, _smooth
from trazempo.reach import BodyPose, PalmPose, reach_pose

if __package__:
    from . import anatomy_contacts as art
    from .anatomy_contours import paint_limb
    from .cartoon import contour, rgba
else:
    import anatomy_contacts as art
    from anatomy_contours import paint_limb
    from cartoon import contour, rgba

WIDTH, HEIGHT, FPS, FLOOR = art.WIDTH, art.HEIGHT, art.FPS, art.FLOOR
ARMS, LEGS = (30, 175), (25, 178)
SIDES = ('near', 'far')
FRAMES = {'punch': 84, 'hammer': 108}
STANCE = {'punch': (334, 488), 'hammer': (333, 487)}  # rear and front world-space heels
KNUCKLES = (38, 0)
PUNCH_EXTEND, HAMMER_STRIKE = 35, 57
BLOCK_X, BLOCK_TOP, BLOCK_WIDTH = 624, 493.25, 121
FACE_Y = 37.25  # flat T3 steel face at y=36, plus half its 2.5 px outline

# Hip goes first; shoulder translation is independent of torso pitch.
# frame, hip x/y, torso pitch, near shoulder local x/y
PUNCH_BODY = (
    (0, 418, 390, -1, 0, 0), (10, 418, 390, -1, 0, 0),
    (23, 398, 396, -8, -8, 1), (26, 400, 397, -8, -8, 1),
    (30, 428, 396, -2, -3, 0), (32, 441, 395, 5, 5, -1),
    (35, 451, 393, 13, 14, -2), (36, 453, 394, 13, 14, -2),
    (41, 443, 399, 7, 8, 1), (51, 422, 393, 1, 1, 0),
    (65, 418, 390, -1, 0, 0), (83, 418, 390, -1, 0, 0),
)
# frame, upper heading, elbow interior, wrist offset from the forearm
PUNCH_ARM = {
    'near': (
        (0, 73, 50, -2), (10, 73, 50, -2), (24, 126, 55, -8), (29, 122, 55, -8),
        (31, 105, 63, -6), (33, 62, 109, -3), (35, -5, 168, 0), (36, -3, 166, 0),
        (38, 37, 119, -2), (42, 82, 53, -5), (50, 68, 51, -2),
        (62, 73, 50, -2), (83, 73, 50, -2),
    ),
    'far': (
        (0, 58, 41, -2), (10, 58, 41, -2), (25, 52, 47, -4),
        (33, 69, 40, -5), (37, 71, 40, -3), (49, 62, 43, -3),
        (65, 58, 41, -2), (83, 58, 41, -2),
    ),
}
HAMMER_BODY = (
    (0, 410, 393, -2), (10, 410, 393, -2), (22, 398, 397, -6),
    (35, 404, 380, -4), (48, 396, 389, -9), (51, 416, 391, 0),
    (54, 441, 399, 11), (57, 448, 408, 16), (60, 449, 410, 15),
    (66, 438, 403, 9), (77, 419, 394, 1), (94, 410, 393, -2),
    (107, 410, 393, -2),
)
# frame, tool center x/y, shaft pitch, near and far palm angles relative to shaft.
# The low catch, loaded high silhouette, acceleration, impact and recoil are
# separate beats. The head is flat on the block at f57, not on a painted cue.
HAMMER_TOOL = (
    (0, 529, 345, -67, 90, 66), (10, 529, 345, -67, 90, 66),
    (21, 523, 331, -82, 86, 66), (34, 540, 213, -114, 83, 58),
    (43, 514, 112, -151, 83, 63), (48, 513, 112, -156, 84, 64),
    (51, 558, 183, -131, 77, 57), (54, 638, 317, -79, 65, 56),
    (55, 632, 369, -54, 60, 56), (56, 603, 416, -27, 60, 56),
    (HAMMER_STRIKE, 580, BLOCK_TOP-FACE_Y, 0, 63, 56), (59, 583, 430, -13, 63, 56),
    (63, 597, 408, -32, 67, 56), (68, 560, 417, -27, 73, 59),
    (76, 550, 369, -51, 81, 61), (94, 529, 345, -67, 90, 66),
    (107, 529, 345, -67, 90, 66),
)


def _guide(keys):
    """T4's shape-preserving tangents, shared by body, tool and FK guides."""
    times, *channels = zip(*keys)
    slopes = [_slopes(times, values) for values in channels]

    def sample(frame):
        i = min(bisect_right(times, frame) - 1, len(times) - 2)
        dt = times[i+1] - times[i]
        u = (frame - times[i]) / dt
        v = 1 - u
        return tuple(v*v*(1+2*u)*p[i] + u*u*(3-2*u)*p[i+1]
                     + dt*u*v*(v*m[i] - u*m[i+1]) for p, m in zip(channels, slopes))

    return sample


def _poses(guide, frames):
    for f in frames:
        x, y, lean, *shoulder = guide(f)
        yield BodyPose((x, y), lean, tuple(shoulder) if shoulder else (0, 0))


def _track(graph, node, channel, frames, values):
    # Keep the ends of constant runs and omit the identical interior samples.
    keys = [(f/FPS, v, 'linear') for i, (f, v) in enumerate(zip(frames, values))
            if i in (0, len(frames)-1) or not values[i-1] == v == values[i+1]]
    graph.set_keyframes(node, channel, keys)


def _xy(graph, node, frames, points):
    for axis, values in zip('xy', zip(*points)):
        _track(graph, node, axis, frames, values)


def _fist(rig, side, hand):
    glove, light = ('b46f47', 'e6ad70') if side == 'near' else ('925638', 'ce8b56')
    place = dict(parent=hand)
    contour(rig, f'{hand}-fist', glove, (-7, -10), (5, -12),
            (13, -15, 25, -18, 33, -15), (40, -14, 42, -9, 40, -5),
            (43, -2, 42, 2, 40, 5), (42, 10, 38, 14, 34, 14),
            (24, 18, 13, 15, 8, 11), (-7, 10), edge=(art.INK, 2), **place)
    contour(rig, f'{hand}-thumb', light, (8, -9), (13, -17, 22, -18, 26, -13),
            (29, -10, 29, -6, 25, -3), (21, -2, 17, -4, 14, -5),
            (11, -6, 9, -6, 8, -9), edge=('704630', 1.3), order=1, **place)
    contour(rig, f'{hand}-fold', None, (17, 9), (25, 4, 28, 5, 35, 7),
            edge=('704630', 1.5), order=1, **place)
    contour(rig, f'{hand}-cuff', '546164', (-9, -11), (-1, -12), (2, 11), (-8, 11),
            edge=(art.INK, 1.5), order=2, **place)
    art._mark(rig, f'{side}_knuckles', hand, KNUCKLES)


def _tool(rig):
    rig.group('hammer', order=-1)
    # Use exactly the T3 tool's shape data, not its joint/track setup.
    source = SceneGraph(WIDTH, HEIGHT, duration=1, fps=FPS)
    source.instantiate(art.contact_template(), 'source')
    for layer in source.snapshot()['nodes']:
        if layer['parent'] == 'source--hammer' and 'shape' in layer:
            rig.shape(layer['id'].removeprefix('source--'), layer['shape'],
                      parent='hammer', order=layer['order'])
    # Two ends of the flat T3 steel face, including the 2.5 px outline.
    art._mark(rig, 'face_left', 'hammer', (88, FACE_Y))
    art._mark(rig, 'face_right', 'hammer', (112, FACE_Y))


def _profile(name):
    rig = Template()
    rig.group('hip')
    rig.group('torso', parent='hip', order=30)
    if name == 'punch':
        rig.group('shoulder', parent='torso', order=40)
    else:
        _tool(rig)
    art._figure_art(rig)
    for side in ('far', 'near'):
        near = side == 'near'
        arm = rig.arm(f'{side}_arm', parent='shoulder' if near and name == 'punch' else 'torso',
                      shoulder=art.SHOULDERS[side], lengths=art.ARM_LENGTHS, bend='clockwise',
                      joint_limits=ARMS, order=40 if near else 12)
        leg = rig.leg(f'{side}_leg', parent='hip', hip_offset=(12, 0) if near else (-14, 3),
                      lengths=art.LEG_LENGTHS, bend='counterclockwise', joint_limits=LEGS,
                      order=18 if near else 12)
        paint_limb(rig, arm, kind='arm', side=side)
        paint_limb(rig, leg, kind='leg', side=side)
        hand = art._socket(rig, f'{side}_hand', arm, 'wrist', order=2)
        boot = art._socket(rig, f'{side}_boot', leg, 'wrist', order=2)
        art._boot_art(rig, side, boot)
        for label, point in art.SOLE.items():
            art._mark(rig, f'{side}_{label}', boot, point)
        if name == 'punch':
            _fist(rig, side, hand)
        else:
            art._hand_art(rig, side, hand)
            art._mark(rig, f'{side}_palm_grip', hand, art.PALM_GRIP)
            art._mark(rig, f'{side}_hammer_grip', 'hammer', art.SHAFT_GRIPS[side])
    return rig


def _arm_tracks(graph, ids, side, frames, wrists, pitches):
    _xy(graph, ids[f'{side}_arm'], frames, wrists)
    _track(graph, ids[f'{side}_hand'], 'rotation', frames, pitches)


def _punch(graph, ids, frames, body):
    _xy(graph, ids['shoulder'], frames, [p.shoulder for p in body])
    at_hit = body[2 * PUNCH_EXTEND]
    for side in SIDES:
        arm = FixedArm(art.ARM_LENGTHS, 'clockwise', ARMS, art.SHOULDERS[side])
        angles = _guide(PUNCH_ARM[side])
        if side == 'near':
            heading, elbow, wrist = angles(PUNCH_EXTEND)
            hit = art._offset(at_hit.hip, at_hit.shoulder, at_hit.lean)
            hit = art._offset(hit, arm.fk_wrist(heading, elbow), at_hit.lean)
            pitch = heading + elbow - 180 + wrist + at_hit.lean
            palm = PalmPose(art._offset(hit, KNUCKLES, pitch), pitch)
            # T5 radial reach preflight: the loaded stance cannot reach this
            # point; transfer and torso/shoulder advance must precede the snap.
            if reach_pose(palm, (body[52], at_hit), shoulder=arm.shoulder,
                          lengths=arm.lengths, limits=ARMS, palm_offset=KNUCKLES,
                          reserve=.65) != at_hit:
                raise ValueError('punch extension must use the transferred pose')

        wrists, pitches = [], []
        for frame, pose in zip(frames, body):
            heading, elbow, wrist = angles(frame)
            point = arm.fk_wrist(heading, elbow)
            pitch = heading + elbow - 180 + wrist
            delta = frame - PUNCH_EXTEND
            if side == 'near' and -.65 < delta < 1.75:
                # Briefly arrest the free FK arc in world space at its matched
                # extension, then release it back into the recoil arc.
                weight = _smooth(1 - abs(delta)/(.65 if delta < 0 else 1.75))
                pivot = art._offset(pose.hip, pose.shoulder, pose.lean)
                local = art._offset((0, 0), (hit[0]-pivot[0], hit[1]-pivot[1]), -pose.lean)
                point = art._mix(point, local, weight)
            wrists.append(point)
            pitches.append(pitch)
        _arm_tracks(graph, ids, side, frames, wrists, pitches)


def _hammer(graph, ids, frames, body):
    guide = _guide(HAMMER_TOOL)
    tool = [guide(f) for f in frames]
    _xy(graph, ids['hammer'], frames, [(x, y) for x, y, *_ in tool])
    _track(graph, ids['hammer'], 'rotation', frames, [row[2] for row in tool])
    for i, side in enumerate(SIDES):
        wrists, pitches = [], []
        for (x, y, shaft, *palms), pose in zip(tool, body):
            pitch = shaft + palms[i]
            grip = art._offset((x, y), art.SHAFT_GRIPS[side], shaft)
            wrist = art._offset(grip, art.PALM_GRIP, pitch, -1)
            wrists.append(art._offset((0, 0), (wrist[0]-pose.hip[0], wrist[1]-pose.hip[1]), -pose.lean))
            pitches.append(pitch - pose.lean)
        _arm_tracks(graph, ids, side, frames, wrists, pitches)


def build(name: str) -> SceneGraph:
    """Return a new 960 × 720, 24 fps isolated graph for 'punch' or 'hammer'."""
    if name not in FRAMES:
        raise ValueError("study must be 'punch' or 'hammer'")
    count = FRAMES[name]
    graph = SceneGraph(WIDTH, HEIGHT, duration=count/FPS, fps=FPS)
    graph.shape('paper', rect((0, 0), (WIDTH, HEIGHT), fill=rgba('f5ece0')), order=-10)
    if name == 'hammer':
        graph.shape('block', rect((BLOCK_X, BLOCK_TOP), (BLOCK_WIDTH, FLOOR-BLOCK_TOP),
                                  fill=rgba('8e7461')), order=-2)
    ids = graph.instantiate(_profile(name), 'actor')
    # Rigid contact offsets are nonlinear. Half-exposure keys keep the
    # subframe chord error small even on the rapid downswing.
    frames = [i/2 for i in range(2*count - 1)]
    body = list(_poses(_guide(PUNCH_BODY if name == 'punch' else HAMMER_BODY), frames))
    _xy(graph, ids['hip'], frames, [p.hip for p in body])
    _track(graph, ids['torso'], 'rotation', frames, [p.lean for p in body])
    for side, x in zip(('far', 'near'), STANCE[name]):
        ankle = art._ankle(art.Boot(0, 'heel', (x, FLOOR), 0))
        graph.set_leg_targets(ids[f'{side}_leg'], [(0, ankle, 'hold')])
    (_punch if name == 'punch' else _hammer)(graph, ids, frames, body)
    return graph
