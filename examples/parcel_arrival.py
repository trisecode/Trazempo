"""Author the three 1080p24 arrival sources for El paquete equivocado.

With ``PYTHONPATH=sdk/python:.``, call ``build(1)``, ``build(2)`` or
``build(3)``. Write the first result as graph.json and the second as
``{'version': 1, 'contacts': records}`` in contacts.json. Dialogue timing
below is provisional visual acting only; replace the base aperture's scale
track (``pip--face-mouth``, ``vela--face-mouth``) without changing the body
or props. The original resting lips are ``pip--face-lip`` / ``vela--face-lip``.
"""
from dataclasses import dataclass

from trazempo.camera import Camera2D
from trazempo.doors import _handle_world, open_door
from trazempo.expressions import expression_edits
from trazempo.face import apply_face
from trazempo.gait import Boot, SIDES, Stride, ease, mix
from trazempo.graph import SceneGraph, rect
from trazempo.manipulation import sample_keys
from trazempo.props import PropDefinition

from .cartoon import oval, rgba
from .cast_v07 import FPS, HEIGHT, WIDTH
from .objects_feet import _fit_shoe
from .objects_hands import fit_hands
from .objects_showcase import (
    BOX_HEIGHT, BOX_WIDTH, _PROFILES, _actor, _contacts_document, _hip_of,
    _lean_of, _seconds_tracks, _shoulder_local, _target_from_world,
)
from .parcel_entrance import FLOOR, exterior, interior

DURATIONS = (8, 10, 10)
PIP_SCALE, VELA_SCALE = 1.68, 1.32
PIP_START, VELA_START = 160, 1310
PIP_STRIDE, VELA_STRIDE = .84, .53
PIP_STOP = PIP_START + 6 * Stride(0, sum(_PROFILES['short'].leg_lengths), 0).travel * PIP_STRIDE * PIP_SCALE
DOOR_TIMES = dict(reach=22/FPS, contact=39/FPS, open=44/FPS, release=80/FPS, end=91/FPS)
DOOR_ANGLE = -14


def _keys(scene, node, channel, values, curve='linear'):
    scene.set_keyframes(node, channel, [(t, v, curve) for t, v in values])


def _eased(knots, t):
    for (a, first), (b, last) in zip(knots, knots[1:]):
        if a <= t <= b:
            return mix(first, last, ease((t-a)/(b-a)))
    return knots[0 if t < knots[0][0] else -1][1]


@dataclass(frozen=True)
class Blocking:
    body: str
    origin: float
    scale: float
    stride: float
    steps: tuple = ()  # one timestamp at each heel strike, plus the last one
    lean: tuple = ((0, 0),)
    nod: tuple = ((0, 0),)

    @property
    def profile(self):
        return _PROFILES[self.body]

    @property
    def length(self):
        return sum(self.profile.leg_lengths)

    @property
    def root_y(self):
        return FLOOR - self.scale * (24 + .936 * self.length)

    def pose(self, t):
        """SDK support phases in local units, with shot-specific stride length."""
        n, steps = self.length, self.steps
        travel = Stride(0, n, 0).travel
        x, y, gait_lean, drive = 0, 0, 0, 0
        boots = (Boot(travel/2), Boot(-travel/2))
        if steps and t >= steps[-1]:
            x = (len(steps)-1)*travel
            relax = 1-ease(min(1, (t-steps[-1])/.42))
            boots = (Boot(x+travel/2, -12*relax), Boot(x-travel/2, 18*relax))
            gait_lean = 5*relax
        elif steps and t >= steps[0]:
            i = next(i for i, end in enumerate(steps[1:]) if t < end)
            u = (t-steps[i])/(steps[i+1]-steps[i])
            first, last = i == 0, i == len(steps)-2
            u = u*u*(2-u) if first else u+u*u*(1-u) if last else u
            step = Stride(i*travel, n, i % 2)
            (x, hip), gait_lean, drive, _ = step.body(u)
            y = hip + 24 + .936*n
            boots = step.feet(u)
            if first:
                # Ease off both soles from the previous shot's flat stance.
                ramp = ease(min(1, u/.15))
                boots = tuple(Boot(b.x, b.pitch*ramp, b.lift) for b in boots)
                gait_lean *= ramp
                drive *= ramp
        lean = gait_lean + _eased(self.lean, t)
        pitch = -.52*lean + _eased(self.nod, t)
        root_x = self.origin + x*self.stride*self.scale
        # Scale only stride length, not the rigid sole offsets around each hinge.
        boots = tuple(Boot((b.x-x)*self.stride, b.pitch, b.lift) for b in boots)
        return root_x, y, lean, pitch, drive, boots


def _body(scene, plan, clock):
    actor = _actor(scene, plan.body, plan.origin, plan.scale)
    poses = [(t, *plan.pose(t)) for t in clock]
    channels = ((actor.root_id, 'x', 1), (actor.node_id('hip'), 'y', 2),
                (actor.node_id('torso'), 'rotation', 3), (actor.node_id('head'), 'rotation', 4))
    for node, axis, column in channels:
        _keys(scene, node, axis, [(p[0], p[column]) for p in poses])
    _keys(scene, actor.root_id, 'y', [(0, plan.root_y)], 'hold')
    for i, side in enumerate(SIDES):
        leg = actor.node_id(f'leg.{side}.target')
        boot = actor.node_id(f'leg.{side}.boot')
        _keys(scene, boot, 'rotation', [(p[0], p[-1][i].pitch) for p in poses])
        scene.set_leg_targets(leg, [(p[0], (ax, ay+(FLOOR-plan.root_y)/plan.scale), 'linear')
                                    for p in poses for ax, ay in (p[-1][i].ankle,)])
        _fit_shoe(scene, actor, actor.root_id, side, leg, boot, f'{boot}-shaft',
                  plan.profile.leg_lengths[1])
    shadow = f'{actor.root_id}-ground-shadow'
    oval(scene, shadow, 9, FLOOR-2, 78*plan.scale, 12, '111e3060', order=-7)
    _keys(scene, shadow, 'x', [(p[0], p[1]) for p in poses])
    return actor, poses


def _parcel(scene, pip, plan, poses, index):
    parcel = PropDefinition('box', width=BOX_WIDTH, height=BOX_HEIGHT).instantiate(
        scene, 'parcel', at=(0, 0), order=1)
    scene.set_fill(parcel.node_id('body'), rgba('cf9c64'))
    scene.set_fill(parcel.node_id('lid'), rgba('a87453'))
    for name, x, y, w, h, color in (
            ('label', -26, -119, 59, 32, 'f0d9a7'), ('lid-edge', -52, -147, 104, 3, 'd8af7a'),
            ('tape', -16, -84, 22, 84, 'ddb779'), ('tape-light', -15, -83, 3, 82, 'e8c38a'),
            ('chamfer', 41, -137, 9, 137, 'ab7855'), ('base-seam', -49, -7, 98, 6, '986542')):
        scene.shape(f'parcel-{name}', rect((x, y), (w, h), fill=rgba(color)),
                    parent=parcel.root_id, order=2)
    oval(scene, 'parcel-seal', 21, -103, 9, 9, 'a86552', parent=parcel.root_id, order=3)
    clock = []
    for t, x, hip, _, _, drive, _ in poses:
        settle = ((2.2, 0), (2.95, 1), (3.48, 0)) if index == 3 else ((0, 0),)
        adjust = _eased(settle, t)
        clock.append((t, x+145+3.5*drive+4*adjust,
                      plan.root_y+5+.72*hip*plan.scale-9*adjust, 2*drive-2.5*adjust))
    for column, axis in enumerate(('x', 'y', 'rotation'), 1):
        _keys(scene, parcel.root_id, axis, [(p[0], p[column]) for p in clock])
    for side, grip in zip(SIDES, ('right', 'left')):
        targets = []
        shoulder = _shoulder_local(plan.profile, side)
        for pose, (t, px, py, rotation) in zip(poses, clock):
            _, x, hip, lean, _, _, _ = pose
            world = _handle_world((px, py), parcel.grips[grip], rotation)
            targets.append((t, *_target_from_world(world, (x, plan.root_y), plan.scale,
                                                     shoulder, lean, hip)))
        for i, axis in enumerate('xy', 1):
            _keys(scene, pip.node_id(f'arm.{side}.target'), axis, [(p[0], p[i]) for p in targets])
    return parcel


def _vela_arms(scene, actor, plan, poses, door):
    near = actor.node_id('arm.near.target')
    far = actor.node_id('arm.far.target')
    ends = plan.profile.neutral_targets()
    nx, ny = ends['arm.near.target']
    fx, fy = ends['arm.far.target']
    if door:
        # Keep the v0.11 reach path; ease the same hinge arc and reproject its
        # hardware centre onto the wrist on every exposure of the pull.
        open_door(scene, actor, door, plan.profile, DOOR_TIMES, DOOR_ANGLE)
        base = _seconds_tracks(scene)[near]
        angle = ((DOOR_TIMES['open'], 0), (DOOR_TIMES['release'], DOOR_ANGLE))
        _keys(scene, door.root_id, 'rotation', [(p[0], _eased(angle, p[0])) for p in poses])
        near_beats = ((DOOR_TIMES['release'], None), (3.78, (112, 70)), (4.0, (88, -61)),
                      (4.25, (-22, -89)), (4.58, (-111, -57)), (5.18, (38, -96)),
                      (5.75, (141, -34)), (6.16, (131, 64)), (6.83, (nx, ny)))
    else:
        near_beats = ((0, (nx, ny)), (1.6, (46, 186)), (2.45, (91, 164)),
                      (3.4, (nx, ny)), (5.12, (40, 171)), (5.65, (116, 40)),
                      (6.08, (166, -58)), (6.45, (178, -91)), (7.02, (175, -71)),
                      (7.6, (131, 57)), (8.28, (nx, ny)))
    if door:
        exact = tuple(sample_keys(base[a], DOOR_TIMES['release']) for a in 'xy')
        near_beats = ((near_beats[0][0], exact), *near_beats[1:])
    for i, axis in enumerate('xy'):
        near_keys, far_keys = [], []
        for t, x, hip, lean, _, drive, _ in poses:
            if door and DOOR_TIMES['contact'] <= t <= DOOR_TIMES['release']:
                grip = _handle_world(door.at, door.grips['handle'], _eased(angle, t))
                wrist = _target_from_world(grip, (x, plan.root_y), plan.scale,
                                           _shoulder_local(plan.profile, 'near'), lean, hip)[i]
            elif door and t < DOOR_TIMES['contact']:
                # Preserve the path endpoints and shape the speed of the reach.
                wrist = _eased(((DOOR_TIMES['reach'], base[axis][0][1]),
                                (DOOR_TIMES['contact'], sample_keys(base[axis], DOOR_TIMES['contact']))), t)
            else:
                wrist = _eased(tuple((time, point[i]) for time, point in near_beats), t)
                if not door:
                    wrist += (33 if i == 0 else -9) * drive
            brace = _eased(((0, 0), (1.3, 0), (2.1, 1), (3.42, .48), (4.1, 0)), t) if door else 0
            rear = (fx - 37*drive - 27*brace, fy - 11*abs(drive) - 22*brace)
            near_keys.append((t, wrist))
            far_keys.append((t, rear[i]))
        _keys(scene, near, axis, near_keys)
        _keys(scene, far, axis, far_keys)


def _front_sleeve(scene, actor):
    # The v0.11 paint-only clutch layer: borrow the actual near-arm solve,
    # keeping the control tree and the native prop/wrist bindings unduplicated.
    hand = actor.node_id('arm.near.hand')
    arm = actor.node_id('arm.near.target')
    chain, source = [], hand
    while source is not None:
        chain.append(source)
        source = scene._nodes[source]['parent']
    mount = None
    for source in reversed(chain):
        mount = scene.group(f'front-{source}', parent=mount, visual_link=source,
                            order=2 if mount is None else scene._nodes[source]['order'])
        if source in (arm, hand):
            for node in scene._nodes.values():
                if node['parent'] == source and 'shape' in node:
                    node['parent'] = mount


def _expression(scene, actor, beats):
    """Bake SDK expression deltas into their constant base channels."""
    for entry in expression_edits(actor, beats):
        node = scene._nodes[entry['id']]
        for axis, keys in entry['deltas'].items():
            track = node.get('motion', {}).get(axis, ())
            if len(track) > 1:
                raise ValueError(f'non-constant expression base: {node["id"]}.{axis}')
            base = track[0][1] if track else int(axis in ('scale', 'opacity'))
            scene.set_keyframes(node['id'], axis, [(p*scene.duration, base+v, c) for p, v, c in keys])


def _look_back(scene, actor):
    """Reflect Vela's painted portrait (not the solved body or foot guides)."""
    def flip(p):
        return [-p[0], p[1]]

    head = actor.node_id('head')
    # The head's pitch is already keyed in world-facing coordinates. Reflect
    # only descendants, including the talk bank and resting lip.
    descendants = {head}
    pending = [head]
    while pending:
        parent = pending.pop()
        for node in scene._nodes.values():
            if node['parent'] != parent:
                continue
            name = node['id']
            if name in descendants:
                continue
            descendants.add(name)
            pending.append(name)
            if 'pivot' in node:
                node['pivot'] = flip(node['pivot'])
            for axis in ('x', 'rotation'):
                keys = node.get('motion', {}).get(axis)
                if keys:
                    scene.set_keyframes(name, axis, [(t, -v, c) for t, v, c in keys])
            if 'shape' not in node:
                continue
            geo = node['shape']['geometry']
            if geo['kind'] == 'path':
                for command in geo['commands']:
                    for key in command.keys() - {'op'}:
                        command[key] = flip(command[key])
            elif geo['kind'] in ('ellipse', 'rect'):
                x, y = geo['origin']
                geo['origin'] = [-x-geo['size'][0], y]
            else:
                geo['from'], geo['to'] = flip(geo['from']), flip(geo['to'])


# Relative frames on the 24 fps acting score. Translate these provisional
# syllables to the original aperture, keeping the actual voice sync replaceable.
_APERTURE = {'rest': 0, 'MBP': 0, 'A': .91, 'EI': .4, 'L': .5, 'O': .72}
_SPEECH = {
    (2, 'vela'): (96, ((0, 'MBP'), (2, 'EI'), (5, 'MBP'), (9, 'rest'), (13, 'MBP'),
                      (15, 'A'), (20, 'A'), (26, 'rest'), (30, 'EI'), (33, 'A'),
                      (38, 'MBP'), (40, 'A'), (45, 'O'), (50, 'EI'), (54, 'MBP'),
                      (57, 'EI'), (63, 'A'), (68, 'O'), (73, 'rest'))),
    (3, 'pip'): (48, ((0, 'A'), (5, 'EI'), (9, 'L'), (12, 'MBP'), (15, 'A'),
                     (20, 'EI'), (26, 'EI'), (30, 'MBP'), (32, 'A'), (39, 'O'),
                     (45, 'O'), (50, 'rest'))),
    (3, 'vela'): (144, ((0, 'MBP'), (2, 'O'), (8, 'A'), (14, 'A'), (19, 'rest'),
                       (22, 'EI'), (26, 'A'), (31, 'EI'), (35, 'L'), (39, 'A'),
                       (45, 'EI'), (49, 'rest'))),
}


def _act(scene, actor, shot):
    who = actor.root_id
    if who == 'pip':
        if shot == 1:
            blinks = (.54, 3.6, 6.9)
            expression = ((0, 'effort'), (2.4, 'effort'), (3.1, 'neutral'),
                          (5.05, 'neutral'), (5.67, 'surprise'), (6.4, 'joy'))
            gaze = ((0, (.8, -.1)), (2.4, (.12, .85)), (2.9, (.7, -.3)),
                    (5.67, (.9, -.7)), (7.45, (.9, -.75)))
        elif shot == 2:
            blinks = (2.75, 6.45, 8.7)
            expression = ((0, 'joy'), (1.3, 'neutral'), (3.3, 'surprise'),
                          (4.2, 'joy'), (7.25, 'joy'), (9.55, 'neutral'))
            gaze = ((0, (.9, -.75)), (1.8, (.7, -.6)), (3.45, (1, -.8)),
                    (6.15, (.75, -.6)), (8.45, (1, -.45)), (9.6, (.7, -.55)))
        else:
            blinks = (1.48, 4.8, 7.95)
            expression = ((0, 'neutral'), (1.5, 'effort'), (2, 'neutral'), (3.85, 'joy'),
                          (5.65, 'neutral'), (6.48, 'surprise'), (7.16, 'joy'))
            gaze = ((0, (.7, -.55)), (1.15, (.75, .42)), (1.9, (.9, -.65)),
                    (5.7, (.85, -.58)), (7.5, (1, -.24)))
    elif shot == 2:
        blinks = (1.07, 3.57, 6.75, 9.05)
        expression = ((0, 'neutral'), (1.6, 'effort'), (2.93, 'effort'), (3.64, 'surprise'),
                      (4.2, 'joy'), (6.52, 'joy'), (7.03, 'neutral'), (8.8, 'joy'))
        gaze = ((0, (-.7, .62)), (1.4, (-.82, .78)), (2.84, (-.86, .55)),
                (3.8, (.8, .55)), (5.2, (.97, .6)), (9.75, (.78, .58)))
    else:
        blinks = (1.34, 3.86, 5.72, 8.53)
        expression = ((0, 'joy'), (1.73, 'neutral'), (2.54, 'surprise'), (3.43, 'joy'),
                      (5.45, 'neutral'), (6.16, 'joy'), (8.2, 'neutral'), (9, 'joy'))
        gaze = ((0, (.78, .58)), (1.07, (-.85, -.1)), (1.85, (.85, .65)),
                (4.2, (.96, .83)), (5.55, (-.6, -.3)), (6.35, (-.95, -.17)), (8.12, (.8, .62)))
    eyes = [(0, 1)]
    for t in blinks:
        eyes.extend(((t-2/FPS, 1), (t, 0), (t+1/FPS, .23), (t+3/FPS, 1)))
    mouth = None
    if (shot, who) in _SPEECH:
        start, beats = _SPEECH[shot, who]
        mouth = [(0, 0), ((start-1)/FPS, 0)] + [((start+f)/FPS, _APERTURE[shape]) for f, shape in beats]
    apply_face(actor, eye=eyes, gaze=gaze, mouth=mouth)
    _expression(scene, actor, expression)
    if who == 'vela':
        _look_back(scene, actor)


def _camera(scene, index):
    if index == 1:
        # End on the courier before the reverse reveals the host. The entry
        # jamb is just outside the right crop instead of popping behind Vela.
        focus = ((0, (845, FLOOR), 'ease_in_out'), (3.6, (861, FLOOR), 'ease_in_out'),
                 (7.75, (590, 826), 'hold'))
        zoom = ((0, 1, 'hold'), (3.6, 1, 'ease_in_out'), (7.75, 1.6, 'hold'))
    elif index == 2:
        focus = ((0, (1172, FLOOR), 'ease_in_out'), (7.4, (1180, FLOOR), 'hold'))
        zoom = ((0, 1.08, 'ease_in_out'), (7.4, 1.11, 'hold'))
    else:
        focus = ((0, (1240, FLOOR), 'ease_in_out'), (3.5, (1481, FLOOR), 'hold'))
        zoom = ((0, 1.04, 'ease_in_out'), (3.5, 1.13, 'hold'))
    return Camera2D(screen_anchor=[(0, (WIDTH/2, 960), 'hold')], focus=focus, zoom=zoom).apply(scene)


def build(index: int) -> tuple[dict, list[dict]]:
    """Return a detached v3 graph and ordered native v1 contact records."""
    if type(index) is not int or index not in (1, 2, 3):
        raise ValueError('shot index must be 1, 2, or 3')
    scene = SceneGraph(WIDTH, HEIGHT, duration=DURATIONS[index-1], fps=FPS)
    clock = [f/FPS for f in range(round(scene.duration*FPS)+1)]
    door = exterior(scene) if index < 3 else None
    if index == 3:
        interior(scene)

    pip_steps = {1: (.25, .98, 1.79, 2.61, 3.51, 4.47, 5.55), 2: (),
                 3: (.15, .98, 1.76)}[index]
    pip_lean = {1: ((0, 0), (5.55, 0), (5.99, -3), (6.48, 1), (7.33, 0)),
                2: ((0, 0), (3.5, 3.6), (4.26, 1), (7.42, -2.3), (9.5, 0)),
                3: ((0, 0), (1.5, .6), (2.8, 3.3), (3.68, 0), (6.15, -3), (8.4, 1))}[index]
    pip_nod = {1: ((0, 0), (2.52, 4), (5.75, -9), (7.75, -6)),
               2: ((0, -6), (4.3, -10), (5.12, -3), (5.48, -9), (8.33, -5), (9.65, -4)),
               3: ((0, -4), (1.48, 4), (2.06, -9), (2.75, -4), (3.08, -10),
                   (4.06, -6), (6.55, -10), (7.79, -2), (8.25, -7))}[index]
    pip_plan = Blocking('short', PIP_START if index == 1 else PIP_STOP, PIP_SCALE,
                        PIP_STRIDE, pip_steps, pip_lean, pip_nod)
    pip, pip_poses = _body(scene, pip_plan, clock)
    parcel = _parcel(scene, pip, pip_plan, pip_poses, index)
    actors = {'pip': pip}
    if index != 1:
        vela_plan = Blocking('tall', VELA_START, VELA_SCALE, VELA_STRIDE,
                             () if door else (.67, 1.58, 2.53),
                             ((0, 0), (3.35, 0), (4.25, -5), (5.7, 4), (6.6, 0)) if door else
                             ((0, 0), (3.25, 0), (5.62, 4), (6.77, 8), (7.93, 0)),
                             ((0, -5), (1.7, -12), (3.42, -3), (4.1, -18), (5.33, -6),
                              (6.52, -11), (8.25, -5), (9.6, -8)) if door else
                             ((0, -8), (1.73, -9), (2.86, -15), (4.5, -8), (6.02, 1),
                              (6.77, 4), (7.5, -9), (9, -5)))
        vela, vela_poses = _body(scene, vela_plan, clock)
        scene._nodes[vela.root_id]['order'] = -1  # behind Pip and the parcel
        _vela_arms(scene, vela, vela_plan, vela_poses, door)
        actors['vela'] = vela
    fit_hands(scene, actors)
    _front_sleeve(scene, pip)
    for actor in actors.values():
        _act(scene, actor, index)

    tracks = _seconds_tracks(scene)
    windows = [(f'carry-{side}', 'pip', side, parcel, grip, 0, scene.duration,
                _lean_of(tracks, pip, 'torso'), _hip_of(tracks, pip))
               for side, grip in zip(SIDES, ('right', 'left'))]
    if index == 2:
        windows.append(('door-handle', 'vela', 'near', door, 'handle', DOOR_TIMES['contact'],
                        DOOR_TIMES['release'], 0, 0))
    return _camera(scene, index).snapshot(), _contacts_document(scene, tracks, actors, windows)['contacts']
