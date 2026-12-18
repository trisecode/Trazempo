"""Build a profile reach study: short, lean, then transfer and take one step.

T7 reuse: keep body, wrist and sole timing on the same seconds grid. For a punch,
select the end pose from the world pad target; for a hammer, derive that target
from the prop socket (T3). Compose this with a swing before baking, not by writing
FK/IK tracks over the same arm x/y channels afterward (T4). For locomotion, reuse
load → toe roll → swing → heel → flat as a contact recipe; this helper's single
near-foot step is not a cyclic walk/run planner. Native-probe every new beat.
"""

import argparse
from pathlib import Path

from trazempo.graph import GraphError, SceneGraph, Template, ellipse, line, rect, stroke
from trazempo.reach import BodyPose, PalmPose, Step, author_reach, reach_pose

if __package__:
    from . import anatomy_contacts as art
    from .cartoon import contour, rgba
else:
    import anatomy_contacts as art
    from cartoon import contour, rgba

WIDTH, HEIGHT, FPS, FRAMES = 900, 680, 24, 200
FLOOR = 620
ARM_LIMITS, LEG_LIMITS = (30, 175), (25, 178)
PALM_OFFSET = (42, 0)  # fingertip/pad of the open hand, measured by the native probe
SUPPORT, SWING = (248, FLOOR), (333, FLOOR)
NEUTRAL = BodyPose((320, 352))
LEAN = BodyPose(NEUTRAL.hip, 16, (16, -2))
STEP_REACH = BodyPose((428, 376), 17, (14, -2))
STEP = Step(*(frame/FPS for frame in (102, 107, 118, 138, 146)), landing_heel=(455, FLOOR))

HOME = PalmPose((410, 329), 14)
SHORT = PalmPose((514, 251), -23)
LONG = PalmPose((607, 251), -13)
FAR = PalmPose((708, 251), -20)
PALM = (
    (0, HOME), (19, SHORT), (29, SHORT), (43, PalmPose((452, 312), -12)),
    (62, LONG), (72, LONG), (88, HOME), (102, PalmPose((377, 340), 14)),
    (118, PalmPose((381, 338), 14)), (138, PalmPose((463, 317), -10)),
    (146, PalmPose((520, 307), -18)), (165, FAR), (181, FAR),
    (199, PalmPose((544, 317), -4)),
)


def reach_template() -> Template:
    """Build the T3 profile silhouette and oriented boots, without the hammer."""
    rig = Template()
    rig.group('hip')
    rig.group('torso', parent='hip', order=30)
    rig.group('shoulder', parent='torso', order=40)
    art._figure_art(rig)
    for side in ('far', 'near'):
        near = side == 'near'
        arm = rig.arm(f'{side}_arm', parent='shoulder' if near else 'torso',
                      shoulder=art.SHOULDERS[side], lengths=art.ARM_LENGTHS,
                      bend='clockwise', joint_limits=ARM_LIMITS, order=40 if near else 12)
        leg = rig.leg(f'{side}_leg', parent='hip', hip_offset=(12, 0) if near else (-14, 3),
                      lengths=art.LEG_LENGTHS, bend='counterclockwise',
                      joint_limits=LEG_LIMITS, order=18 if near else 12)
        for controller, lengths, widths, colors in (
            (leg, art.LEG_LENGTHS, ((27, 18), (19, 12)),
             ('625f60', '828077') if near else ('434850', '545964')),
            (arm, art.ARM_LENGTHS, ((23, 14), (15, 10)),
             ('527d77', '779991') if near else ('304d50', '426467')),
        ):
            for index, (label, socket, length, width) in enumerate(zip(
                    ('upper', 'lower'), ('upper', 'forearm'), lengths, widths)):
                node = art._socket(rig, f'{controller}-{label}', controller, socket, order=index)
                art._limb_art(rig, node, length, width, *colors, 0)
        hand = art._socket(rig, f'{side}_hand', arm, 'wrist', order=2)
        boot = art._socket(rig, f'{side}_boot', leg, 'wrist', order=2)
        art._boot_art(rig, side, boot)
        for label, point in art.SOLE.items():
            art._mark(rig, f'{side}_{label}', boot, point)
        if near:
            _open_hand(rig, hand)
            art._mark(rig, 'palm_pad', hand, PALM_OFFSET)
        else:
            art._hand_art(rig, side, hand)
            for axis, value in (('x', 28), ('y', 20)):
                rig.set_keyframes(arm, axis, [(0, value, 'hold')])
            rig.set_keyframes(hand, 'rotation', [(0, 54, 'hold')])
    return rig


def _open_hand(rig, hand):
    contour(rig, 'reach-hand', art.LIGHT_SKIN, (-7, -9), (8, -11),
            (13, -19, 20, -22, 21, -19), (23, -16, 18, -13, 17, -10),
            (23, -9, 40, -7, 42, -4), (45, -1, 43, 2, 39, 2),
            (41, 4, 37, 7, 33, 7), (31, 10, 26, 11, 22, 11),
            (15, 12, 5, 11, -7, 9), parent=hand, edge=(art.INK, 2))
    contour(rig, 'reach-knuckles', None, (17, -4), (27, -4, 33, -2, 38, -1),
            (33, 2), (25, 2, 25, 6, 21, 7), parent=hand, edge=('aa6e5c', 1.3), order=1)
    contour(rig, 'reach-cuff', '546164', (-10, -12), (1, -11), (1, 11), (-10, 12),
            edge=(art.INK, 1.4), order=2, parent=hand)
    rig.shape('reach-pad-dot', ellipse((40, -2), (4, 4), fill=rgba('167d74')), parent=hand, order=3)


def _body_beats():
    poses = (NEUTRAL, LEAN, STEP_REACH)
    # The step is last resort. Selection never mutates or clamps the palm request.
    short, long, far = (reach_pose(palm, poses, shoulder=art.SHOULDERS['near'],
                                   lengths=art.ARM_LENGTHS, limits=ARM_LIMITS, palm_offset=PALM_OFFSET)
                        for palm in (SHORT, LONG, FAR))
    loaded = BodyPose((283, 360), -3, (-2, 1))
    return ((0, NEUTRAL), (29, short), (42, NEUTRAL), (62, long), (72, long), (88, NEUTRAL),
            (102, loaded), (118, loaded), (138, BodyPose((353, 372), -1, (4, 0))),
            (146, BodyPose((370, 387), 6, (7, 1))), (165, far), (181, far),
            (199, BodyPose((412, 377), 9, (3, 0))))


def build(*, uncompensated=False) -> SceneGraph:
    scene = SceneGraph(WIDTH, HEIGHT, duration=FRAMES/FPS, fps=FPS)
    scene.shape('paper', rect((0, 0), (WIDTH, HEIGHT), fill=rgba('f5ece0')), order=-10)
    scene.shape('ground', rect((0, FLOOR), (WIDTH, HEIGHT-FLOOR), fill=rgba('e8dbc9')), order=-9)
    scene.shape('floor-edge', line((0, FLOOR), (WIDTH, FLOOR), stroke=stroke(rgba('c7b8a7'), 1)), order=-8)
    for index, pose in enumerate((SHORT, LONG, FAR), start=1):
        x, y = pose.point
        scene.shape(f'goal-{index}', ellipse((x-13, y-13), (26, 26),
                    stroke=stroke(rgba('bd9b75'), 2)), order=-2)
        scene.shape(f'goal-stem-{index}', line((x, y-14), (x, y-31),
                    stroke=stroke(rgba('bd9b75'), 1)), order=-2)
        for tick in range(index):
            dx = 6*tick - 3*(index-1)
            scene.shape(f'goal-tick-{index}-{tick}', line((x+dx, y-37), (x+dx, y-43),
                        stroke=stroke(rgba('926e54'), 2)), order=-2)
    for start, name in ((SUPPORT[0], 'support'), (SWING[0], 'release'), (STEP.landing_heel[0], 'land')):
        scene.shape(f'{name}-footprint', line((start, FLOOR+5), (start+69, FLOOR+5),
                    stroke=stroke(rgba('987d65'), 2)), order=-2)
    request = scene.group('request', order=10)
    scene.shape('request-ring', ellipse((-8, -8), (16, 16), stroke=stroke(rgba('b06a38'), 2)),
                parent=request)
    ids = scene.instantiate(reach_template(), 'actor')
    body = ((0, NEUTRAL),) if uncompensated else _body_beats()
    author_reach(scene, ids, body=[(f/FPS, pose) for f, pose in body],
                 palm=[(f/FPS, pose) for f, pose in PALM], palm_offset=PALM_OFFSET,
                 support_heel=SUPPORT, swing_heel=SWING, step=None if uncompensated else STEP,
                 marker=request)
    return scene


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n', 1)[0])
    parser.add_argument('output', type=Path, help='new project directory for graph.json')
    parser.add_argument('--validator', required=True, type=Path, help='prebuilt validate_graph executable')
    parser.add_argument('--uncompensated', action='store_true', help='keep the neutral body and stance as a control')
    args = parser.parse_args()
    try:
        build(uncompensated=args.uncompensated).save(args.output, validator=args.validator)
    except (GraphError, OSError, ValueError) as error:
        parser.exit(1, f'error: {error}\n')
    print('Saved graph.json.')


if __name__ == '__main__':
    main()
