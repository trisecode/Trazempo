"""Discrete Spanish articulation for the three painted profile rigs."""

from .character import CharacterInstance
from .expressions import _LIP_VARIANTS
from .face import _sequence
from .graph import Template, path, stroke

__all__ = ['VISEMES', 'apply_visemes']

VISEMES = ('rest', 'MBP', 'F', 'A', 'EI', 'O', 'U', 'L')

# Mouth center, width and depth units, forward tilt, and lip rim color. Oro's
# aperture rides higher and shallower to clear the rising beard line.
_FITS = {
    'pip': (25.8, .5, 7.5, 5.35, -.44, (164, 83, 79, 255)),
    'vela': (25.1, 1.6, 7.3, 8.35, -.73, (148, 74, 80, 255)),
    'oro': (25.1, .55, 7.65, 5.4, .22, (160, 88, 67, 255)),
}
_TEETH = (255, 232, 202, 255)

# Asymmetric profile contours, back corner to front (+X). The interior paths
# are inset from their own cavity; teeth and tongue never need a skin mask.
_MOUTHS = {
    'MBP': ((-.98, .05), (-.56, -.07, .02, -.32, .91, -.05),
            (.73, .18, .1, .32, -.98, .05)),
    'F': ((-.94, -.03), (-.62, -.40, .12, -.52, .94, -.29),
          (.95, -.03, .73, .10, .68, .22), (.29, .55, -.47, .36, -.94, -.03)),
    'A': ((-.99, -.10), (-.70, -.74, .26, -.89, .94, -.48),
          (1.06, .02, .79, .66, .37, .81), (-.20, 1., -.71, .61, -.99, -.10)),
    'EI': ((-1.03, .07), (-.62, -.44, .09, -.55, 1.11, -.31),
           (1.07, -.06, .88, .15, .66, .23), (.19, .48, -.59, .39, -1.03, .07)),
    'O': ((-.60, -.06), (-.66, -.51, -.14, -.87, .37, -.79),
          (.89, -.70, 1., -.24, .82, .19), (.70, .59, .41, .83, .01, .72),
          (-.37, .62, -.58, .31, -.60, -.06)),
    'U': ((-.13, -.02), (-.18, -.34, .26, -.58, .68, -.48),
          (.98, -.42, 1.12, -.13, .96, .13), (.77, .36, .26, .46, .04, .24),
          (-.07, .18, -.12, .06, -.13, -.02)),
    'L': ((-.90, .04), (-.51, -.56, .20, -.68, 1.01, -.50),
          (.99, -.12, .72, .41, .38, .56), (-.12, .77, -.69, .49, -.90, .04)),
}
_UPPER_TEETH = {
    'F': ((-.47, -.16), (-.05, -.29, .48, -.40, .81, -.27),
          (.74, -.04, .63, .13, .50, .18), (.20, .16, -.19, -.02, -.47, -.16)),
    'A': ((-.61, -.37), (-.31, -.53, .42, -.70, .79, -.48),
          (.74, -.31, .55, -.24, .39, -.23), (-.04, -.24, -.41, -.27, -.61, -.37)),
    'EI': ((-.77, .025), (-.33, -.25, .38, -.36, .93, -.25),
           (.73, -.03, .41, .055, .16, .09), (-.15, .125, -.53, .15, -.77, .025)),
    'L': ((-.52, -.24), (-.24, -.39, .30, -.55, .85, -.47),
          (.80, -.29, .65, -.20, .49, -.18), (.12, -.15, -.28, -.16, -.52, -.24)),
}
# The front edge of F's teeth meets the turned-up lower lip, unlike EI's
# stretched opening. The warm inner lip is painted over that contact.
_BITE_LIP = ((-.28, .19), (.12, .27, .48, .21, .72, .09),
             (.63, .32, .09, .45, -.28, .19))
_TONGUES = {
    'A': ((-.56, .29), (-.35, .11, .23, .14, .51, .37),
          (.39, .66, -.19, .78, -.56, .29)),
    'O': ((-.34, .33), (-.08, .22, .38, .27, .56, .39),
          (.44, .60, -.08, .69, -.34, .33)),
    'L': ((-.55, .28), (-.15, .22, .21, -.08, .39, -.33),
          (.59, -.44, .78, -.29, .67, -.08), (.56, .20, .37, .39, .17, .45),
          (-.09, .55, -.36, .46, -.55, .28)),
}


def _paint(contour, fit, color, rim=None):
    x, y, width, depth, tilt, _ = fit

    def point(u, v):
        return x + u * width, y + v * depth + u * tilt

    start, *segments = contour
    commands = [{'op': 'move_to', 'to': point(*start)}]
    for ax, ay, bx, by, cx, cy in segments:
        commands.append({'op': 'cubic_to', 'control1': point(ax, ay),
                         'control2': point(bx, by), 'to': point(cx, cy)})
    return path([*commands, {'op': 'close'}], fill=color, stroke=rim)


def _art(profile, mouth, tongue):
    fit = _FITS[profile]
    art = Template()
    art.group('rest')
    art.group('legacy', order=1)
    bank = art.group(f'profile-{profile}', order=2)
    for name, contour in _MOUTHS.items():
        art.group(name, parent=bank)
        rim = stroke(fit[-1], .75 if name in ('MBP', 'U') else .54)
        art.shape(f'{name}-mouth', _paint(contour, fit, mouth, rim), parent=name)
        if name in _UPPER_TEETH:
            art.shape(f'{name}-teeth', _paint(_UPPER_TEETH[name], fit, _TEETH), parent=name, order=1)
        if name in _TONGUES:
            art.shape(f'{name}-tongue', _paint(_TONGUES[name], fit, tongue), parent=name, order=2)
        if name == 'F':
            art.shape('F-lower-lip', _paint(_BITE_LIP, fit, fit[-1]), parent=name, order=2)
    return art


def _validate_keys(keys, duration):
    if type(duration) not in (int, float) or not 0 < duration < float('inf'):
        raise ValueError('scene duration must be finite and positive')
    if not _sequence(keys) or not 1 <= len(keys) <= 256:
        raise ValueError('visemes require 1 to 256 keys')
    score, last = [], -1
    for key in keys:
        if not _sequence(key) or len(key) != 2:
            raise ValueError('viseme keys must be (seconds, name) pairs')
        time, name = key
        if type(time) not in (int, float) or not (0 <= time <= duration and time / duration > last):
            raise ValueError('viseme key times must strictly increase within the scene')
        if not isinstance(name, str) or name not in VISEMES:
            raise ValueError(f'unknown viseme: {name!r}')
        last = time / duration
        score.append((time, name))
    return score


def _install(actor, profile, ns, nodes):
    scene, root = actor._scene, actor.root_id
    lip, expr = f'{root}--face-lip', f'{root}_expr'
    aperture = actor.node_id('face.mouth')
    parent = nodes[actor.node_id('face.brow')]['parent']
    resting = [lip]
    if expr in nodes:
        if not all(nodes.get(f'{expr}--{name}', {}).get('parent') == expr for name in _LIP_VARIANTS):
            raise ValueError('visemes require the profile expression lip layer')
        resting.append(expr)
    bank = f'{ns}--profile-{profile}'
    relatives = {**dict.fromkeys(resting, f'{ns}--rest'), aperture: f'{ns}--legacy'}
    if ns in nodes:
        expected = {**relatives, ns: parent, f'{ns}--rest': ns, f'{ns}--legacy': ns,
                    bank: ns, **{f'{ns}--{name}': bank for name in _MOUTHS}}
        if all(node in nodes and nodes[node]['parent'] == host for node, host in expected.items()):
            return
        raise ValueError(f'viseme artwork namespace already in use: {ns!r}')

    mouth = nodes.get(lip, {}).get('shape', {}).get('stroke', {}).get('color')
    tongue = nodes.get(f'{root}--face-tongue', {}).get('shape', {}).get('fill')
    if mouth is None or tongue is None or any(nodes[node]['parent'] != parent for node in relatives):
        raise ValueError('visemes require the painted profile mouth and resting lip')
    order = nodes[lip]['order']
    siblings = sorted((node['order'], node['id']) for node in nodes.values() if node['parent'] == parent)
    first = siblings.index((order, lip))
    end = first + len(relatives)
    replacement = siblings[:first] + [(order, ns)] + siblings[end:]
    if ([node for _, node in siblings[first:end]] != [*resting, aperture]
            or replacement != sorted(replacement)):
        raise ValueError('visemes require the painted mouths to be adjacent in draw order')
    art = _art(profile, mouth, tongue)
    if len(nodes) + 1 + len(art._nodes) > 4096 or any(len(f'{ns}--{node}') > 64 for node in art._nodes):
        raise ValueError('viseme artwork would exceed graph node limits')
    scene.instantiate(art, ns, parent=parent, order=order)
    # As in camera layers, insert through SceneGraph, then change only parent
    # links. Identity wrappers multiply opacity without touching child deltas.
    for node, host in relatives.items():
        scene._nodes[node]['parent'] = host


def apply_visemes(actor: CharacterInstance, keys, *, profile: str) -> None:
    """Key one painted profile mouth at a time, in scene seconds, with holds.

    Choose ``pip``, ``vela``, or ``oro`` for the matching painter, independently
    of the actor ID. Author expression edits first, then pass those same edits
    unchanged to ``scene.save``. A score using speech supersedes the old
    aperture; ``rest`` shows the original expression lip. This only edits the
    supplied scene in memory. Re-key the same profile to revise a score.
    """
    if not isinstance(profile, str) or profile not in _FITS:
        raise ValueError(f'unknown viseme profile: {profile!r}')
    scene = actor._scene
    score = _validate_keys(keys, scene.duration)
    speaking = any(name != 'rest' for _, name in score)
    ns = f'{actor.root_id}_viseme'
    nodes = {node['id']: node for node in scene.snapshot()['nodes']}
    if not speaking and ns not in nodes:
        return
    _install(actor, profile, ns, nodes)
    for name in VISEMES:
        scene.set_keyframes(f'{ns}--{name}', 'opacity',
                            [(time, int(name == value), 'hold') for time, value in score])
    scene.set_keyframes(f'{ns}--legacy', 'opacity', [(0, int(not speaking), 'hold')])
