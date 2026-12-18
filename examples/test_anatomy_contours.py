"""Public graph and headless raster checks for the T3 cloth painter."""

from math import cos, radians, sin
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

from trazempo.graph import SceneGraph, Template, rect
from trazempo.pose_blend import FixedArm

from anatomy_contacts import ARM_LENGTHS, LEG_LENGTHS
from cartoon import rgba

ROOT = Path(__file__).resolve().parents[1]
VALIDATOR = ROOT / 'target/debug/examples/validate_graph'
RENDERER = ROOT / 'apps/viewer/target/debug/graph-frames'
WIDTH, HEIGHT, FPS = 330, 344, 24
PAPER, INK = rgba('f5ece0'), rgba('2c343c')
KINDS = ('arm', 'leg')
LENGTHS = dict(zip(KINDS, (ARM_LENGTHS, LEG_LENGTHS)))
LIMITS = {'arm': (30, 175), 'leg': (25, 178)}
# Interior angles, then a deliberately too-close target on the same ray as the limit.
ANGLES = ((175, 178), (155, 155), (135, 135), (115, 115), (90, 90), (70, 70),
          (55, 55), (45, 45), (38, 35), (32, 27), (30, 25), (None, None))


def bend_study(side):
    """Use fixed native controllers; the far study exercises reflected bends."""
    from anatomy_contours import paint_limb

    scene = SceneGraph(WIDTH, HEIGHT, duration=len(ANGLES)/FPS, fps=FPS)
    scene.shape('paper', rect((0, 0), (WIDTH, HEIGHT), fill=PAPER), order=-1)
    mirrored = side == 'far'
    heading = 180 if mirrored else 0
    samples = {}
    for index, kind in enumerate(KINDS):
        root = (WIDTH - 44 if mirrored else 44, (125, 188)[index])
        clockwise = (kind == 'arm') != mirrored
        bend = 'clockwise' if clockwise else 'counterclockwise'
        fixed = FixedArm(LENGTHS[kind], bend, LIMITS[kind], root)
        if kind == 'arm':
            controller = scene.arm(kind, shoulder=root, lengths=fixed.lengths,
                                   bend=bend, joint_limits=fixed.joint_limits)
        else:
            scene.group('hip')
            controller = scene.leg(kind, parent='hip', hip_offset=root, lengths=fixed.lengths,
                                   bend=bend, joint_limits=fixed.joint_limits)
        paint_limb(scene, controller, kind=kind, side=side, **({'bend': bend} if mirrored else {}))
        targets = []
        for frame, pair in enumerate(ANGLES):
            interior = pair[index]
            solved = fixed.fk_wrist(heading, LIMITS[kind][0] if interior is None else interior)
            points = (root, step(root, heading, fixed.lengths[0]), solved)
            samples[frame, kind] = points, heading, clockwise
            target = solved if interior is not None else tuple((a + b)/2 for a, b in zip(root, solved))
            targets.append((frame/FPS, target, 'linear'))
        if kind == 'leg':
            scene.set_leg_targets(controller, targets)
        else:
            for i, axis in enumerate('xy'):
                scene.set_keyframes(controller, axis, [(t, p[i], curve) for t, p, curve in targets])
    return scene, samples


def step(point, angle, distance):
    x, y = point
    a = radians(angle)
    return x + cos(a)*distance, y + sin(a)*distance


def mix(p, q, t):
    return tuple(a + (b-a)*t for a, b in zip(p, q))


class ContourTests(unittest.TestCase):
    def test_paint_copies_with_template_without_rewriting_controls_or_sockets(self):
        from anatomy_contours import paint_limb

        actor = Template()
        arm = actor.arm('reach', shoulder=(35, 130), lengths=ARM_LENGTHS, bend='clockwise',
                        joint_limits=LIMITS['arm'])
        actor.set_keyframes(arm, 'x', [(0, 210, 'hold')])
        actor.set_keyframes(arm, 'y', [(0, 90, 'hold')])
        wrist = actor.group('fist', parent=arm, order=2)
        actor.set_socket(wrist, 'wrist')
        combo = SceneGraph(WIDTH, HEIGHT, duration=1, fps=FPS)
        plain = combo.instantiate(actor, 'plain')
        base = {n['id']: n for n in combo.snapshot()['nodes']}
        layers = paint_limb(actor, arm, kind='arm', side='near')
        first = combo.instantiate(actor, 'first')
        second = combo.instantiate(actor, 'second')
        nodes = {n['id']: n for n in combo.snapshot()['nodes']}
        self.assertEqual({k: nodes[k] for k in base}, base)
        self.assertEqual(set(first) - set(plain), set(layers))
        for instance in (first, second):
            self.assertEqual(nodes[instance[arm]]['motion'], base[plain[arm]]['motion'])
            self.assertEqual(nodes[instance[wrist]]['socket'], 'wrist')
            self.assertEqual(nodes[instance[wrist]]['order'], 2)
            cloth = [nodes[instance[name]] for name in layers]
            outline, = [n for n in cloth if 'stroke' in n['shape']]
            self.assertEqual(outline['shape']['geometry']['commands'][-1], {'op': 'close'})
            for layer in cloth:
                self.assertEqual(layer['parent'], instance[arm])
                self.assertIn('deform', layer)
                self.assertIn('bend', layer['deform'])
                self.assertNotIn('socket', layer)
                self.assertLess(layer['order'], nodes[instance[wrist]]['order'])
        with TemporaryDirectory(prefix='anatomy-contours-test-') as scratch:
            destination = combo.save(Path(scratch) / 'instances', validator=VALIDATOR)
            checked = subprocess.run([VALIDATOR, destination], capture_output=True, timeout=15)
            self.assertEqual((checked.returncode, checked.stdout, checked.stderr), (0, b'', b''))

    def test_invalid_style_does_not_add_art_or_edit_controller(self):
        from anatomy_contours import paint_limb

        scene = SceneGraph(WIDTH, HEIGHT, duration=1, fps=FPS)
        limb = scene.arm('arm', shoulder=(35, 130), lengths=ARM_LENGTHS, bend='clockwise')
        before = scene.to_json()
        for keys, message in (
                (dict(kind='sleeve'), "kind must be 'arm' or 'leg'"),
                (dict(side='left'), "side must be 'near' or 'far'"),
                (dict(bend='left'), "bend must be 'clockwise' or 'counterclockwise'")):
            with self.subTest(keys=keys):
                with self.assertRaises(ValueError) as caught:
                    paint_limb(scene, limb, **({'kind': 'arm', 'side': 'near'} | keys))
                self.assertEqual(str(caught.exception), message)
                self.assertEqual(scene.to_json(), before)

    def test_native_rasters_keep_cloth_volume_and_no_hinge_seam(self):
        frame_size = WIDTH*HEIGHT*4
        fill = {'near': ('527d77', '625f60'), 'far': ('304d50', '434850')}
        light = {'near': ('779991', '828077'), 'far': ('426467', '545964')}
        fold = {'near': ('3e6460', '504d50'), 'far': ('243d42', '363b43')}
        for side in ('near', 'far'):
            with self.subTest(side=side), TemporaryDirectory(prefix='anatomy-contours-test-') as scratch:
                scene, samples = bend_study(side)
                project = scene.save(Path(scratch) / 'study', validator=VALIDATOR)
                result = subprocess.run([RENDERER, project], capture_output=True, timeout=30)
                self.assertEqual((result.returncode, result.stderr), (0, b''))
                self.assertEqual(len(result.stdout), frame_size*len(ANGLES))
                # Subpixel round-off in the clamp can change a few antialiased samples.
                limit, clamped = result.stdout[-2*frame_size:-frame_size], result.stdout[-frame_size:]
                changed = sum(limit[k:k+4] != clamped[k:k+4] for k in range(0, frame_size, 4))
                self.assertLess(changed, 40, 'too-close request diverged from the clamped limit')
                for f, angles in enumerate(ANGLES[:-1]):
                    raw = result.stdout[f*frame_size:(f+1)*frame_size]

                    def pixel(point):
                        x, y = (int(v) for v in point)
                        offset = 4*(x + y*WIDTH)
                        return tuple(raw[offset:offset+4])

                    for i, kind in enumerate(KINDS):
                        with self.subTest(angle=angles[i], kind=kind):
                            (root, hinge, end), heading, cw = samples[f, kind]
                            fabric = rgba(fill[side][i])
                            # Keep the sampled centerline and hinge free of paper or outline ink.
                            for p, q in ((root, hinge), (hinge, end)):
                                for t in range(0, 20):
                                    self.assertNotIn(pixel(mix(p, q, t/20)), (PAPER, INK))
                            outside = heading + (90 if cw else -90)
                            radius = (15, 19)[i]
                            for distance in (radius*.6, radius*.8):
                                self.assertNotIn(pixel(step(hinge, outside, distance)), (PAPER, INK))
                            self.assertEqual(pixel(step(hinge, outside, radius+5)), PAPER)
                            self.assertIn(fabric, (pixel(step(hinge, outside, k)) for k in range(radius)))
                            self.assertIn(rgba(light[side][i]),
                                          (pixel(step(hinge, outside, k)) for k in range(radius)))
                            if angles[i] == LIMITS[kind][0]:
                                theta = (180 + angles[i]/2)*(1 if cw else -1)
                                self.assertEqual(pixel(step(hinge, heading+theta, (82, 106)[i])), PAPER)
                    for i, kind in enumerate(KINDS):
                        # Fold accents are not cross-joint outlines, and grow out of extended cloth.
                        count = sum(raw[k:k+4] == bytes(rgba(fold[side][i])) for k in range(0, frame_size, 4))
                        if f == 0:
                            self.assertEqual(count, 0, kind)
                        elif angles[i] == LIMITS[kind][0]:
                            self.assertGreater(count, 25, kind)


if __name__ == '__main__':
    unittest.main()
