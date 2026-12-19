"""Reusable stage props with stable grips, supports and hand poses (v0.11).

A ``PropDefinition`` paints parametric furniture into any ``SceneGraph`` under
a namespace, so the same box can sit on a table, ride in a hand or rest on the
floor without repainting. Grips and supports are local points; ``world`` maps
them through the instance placement. Hand poses are presets consumed by the
motion layer, never baked into the prop.
"""

from dataclasses import dataclass

from .graph import SceneGraph, rect

_KINDS = ('box', 'door', 'bench', 'table')
# wrist pitch in degrees and finger curl 0..1, applied to arm.<side>.hand.
HAND_POSES = {
    'open': {'wrist_pitch': 0.0, 'curl': 0.0},
    'grip': {'wrist_pitch': -18.0, 'curl': 1.0},
    'release': {'wrist_pitch': 8.0, 'curl': 0.0},
}


@dataclass(frozen=True)
class PropDefinition:
    kind: str
    width: float = 160.0
    height: float = 140.0
    depth: float = 20.0
    handle_radius: float = 130.0
    handle_height: float = 420.0

    def __post_init__(self):
        if self.kind not in _KINDS:
            raise ValueError(f'unknown prop kind: {self.kind}')
        if min(self.width, self.height, self.depth) <= 0:
            raise ValueError('prop dimensions must be positive')
        if self.kind == 'door' and not 0 < self.handle_radius < self.width:
            raise ValueError('door handle must lie on the leaf')

    @property
    def grips(self):
        """Local contact points a hand may hold, keyed by stable name."""
        if self.kind == 'box':
            return {'left': (-self.width / 2, -self.height / 2),
                    'right': (self.width / 2, -self.height / 2)}
        if self.kind == 'door':
            return {'handle': (self.handle_radius, -self.handle_height)}
        return {}

    @property
    def supports(self):
        """Local surfaces the prop or a body may rest on."""
        if self.kind == 'box':
            return {'bottom': (0.0, 0.0), 'top': (0.0, -self.height)}
        if self.kind == 'table':
            return {'top': (0.0, -self.height)}
        if self.kind == 'bench':
            return {'seat': (0.0, -self.height)}
        return {'floor': (0.0, 0.0)}

    def instantiate(self, scene: SceneGraph, namespace: str, *, at, parent=None, order=0):
        """Add the prop under ``namespace`` and return its placement record."""
        root = f'{namespace}-{self.kind}'
        if root in {n['id'] for n in scene.snapshot()['nodes']}:
            raise ValueError(f'duplicate prop instance: {root}')
        scene.group(root, parent=parent, order=order)
        for channel, value in (('x', at[0]), ('y', at[1])):
            scene.set_keyframes(root, channel, [(0, value, 'hold')])
        w, h, d = self.width, self.height, self.depth
        if self.kind == 'box':
            scene.shape(f'{root}-body', rect((-w / 2, -h), (w, h), fill=(176, 137, 84, 255)), parent=root)
            scene.shape(f'{root}-lid', rect((-w / 2 - 4, -h - 10), (w + 8, 10), fill=(143, 108, 63, 255)), parent=root)
            for side, x in (('left', -w / 2), ('right', w / 2)):
                scene.shape(f'{root}-handle-{side}', rect((x - 9, -h / 2 - 8), (18, 16),
                                                          fill=(76, 58, 38, 255)), parent=root)
        elif self.kind == 'door':
            scene.shape(f'{root}-leaf', rect((0, -h), (w, h), fill=(125, 106, 85, 255)), parent=root)
            scene.shape(f'{root}-handle', rect((self.handle_radius - 8, -self.handle_height - 8), (16, 16),
                                               fill=(217, 194, 122, 255)), parent=root)
        elif self.kind == 'table':
            scene.shape(f'{root}-top', rect((-w / 2, -h), (w, d), fill=(109, 88, 68, 255)), parent=root)
            for i, x in enumerate((-w / 2 + 20, w / 2 - 40)):
                scene.shape(f'{root}-leg-{i}', rect((x, -h + d), (20, h - d), fill=(87, 69, 47, 255)), parent=root)
        else:
            scene.shape(f'{root}-seat', rect((-w / 2, -h), (w, d), fill=(109, 88, 68, 255)), parent=root)
            for i, x in enumerate((-w / 2 + 20, w / 2 - 40)):
                scene.shape(f'{root}-leg-{i}', rect((x, -h + d), (20, h - d), fill=(87, 69, 47, 255)), parent=root)
        return PropInstance(self, root, tuple(at), parent)


@dataclass(frozen=True)
class PropInstance:
    definition: PropDefinition
    root_id: str
    at: tuple
    parent: object = None

    @property
    def grips(self):
        return self.definition.grips

    @property
    def supports(self):
        return self.definition.supports

    def node_id(self, part: str) -> str:
        return f'{self.root_id}-{part}'

    def world(self, point) -> tuple:
        """Map a local grip/support through the placement (rotation added later)."""
        return (self.at[0] + point[0], self.at[1] + point[1])

    def grip_world(self, name: str) -> tuple:
        return self.world(self.definition.grips[name])

    def support_world(self, name: str) -> tuple:
        return self.world(self.definition.supports[name])


def apply_hand_pose(scene, actor, side: str, pose: str, t: float) -> None:
    """Key one hand into open/grip/release without touching the prop."""
    if pose not in HAND_POSES:
        raise ValueError(f'unknown hand pose: {pose}')
    if side not in ('near', 'far'):
        raise ValueError(f'unknown hand side: {side}')
    preset = HAND_POSES[pose]
    node_id = actor.node_id(f'arm.{side}.hand')
    node = next(n for n in scene.snapshot()['nodes'] if n['id'] == node_id)
    keys = [(k[0] * scene.duration, k[1], k[2])
            for k in node.get('motion', {}).get('rotation', []) if k[0] * scene.duration != t]
    keys.append((t, preset['wrist_pitch'], 'hold'))
    keys.sort(key=lambda k: k[0])
    scene.set_keyframes(node_id, 'rotation', keys)