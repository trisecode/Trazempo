"""Bake explicit cut continuity into an ordinary v3 scene graph."""

from bisect import bisect_left
from collections.abc import Iterable
from copy import deepcopy

from .graph import SceneGraph

__all__ = ['transfer_continuity']

# (neutral value, first and last legal v3 key values)
_CHANNELS = {
    'x': (0, -10_000, 10_000), 'y': (0, -10_000, 10_000),
    'rotation': (0, -3_600, 3_600), 'scale': (1, 0, 10_000), 'opacity': (1, 0, 1),
}
_RIG_FIELDS = ('pivot', 'arm', 'max_stretch', 'parent_space_target', 'socket', 'deform')


def transfer_continuity(source: SceneGraph, incoming: SceneGraph,
                        bindings: Iterable[tuple[str, str]], *, exit_time: float,
                        entry_time: float = 0) -> SceneGraph:
    """Return a detached incoming scene with the explicitly paired exit pose.

    Each (source ID, incoming ID) pair matches the given IDs and their dash-
    delimited suffixes one-to-one. Times are local seconds, before applying
    either shot's camera. Pair the actor and its prop to carry an authored grip.
    Only graph motion is sampled: this does not retarget rigs or read sidecars.
    Incompatible bindings or out-of-range times raise ValueError.
    """
    if not isinstance(source, SceneGraph) or not isinstance(incoming, SceneGraph):
        raise TypeError('continuity requires two SceneGraph objects')
    progress = _progress(source, exit_time, 'exit')
    entry = _progress(incoming, entry_time, 'entry')
    pairs = _resolve(source._nodes, incoming._nodes, bindings)
    result = deepcopy(incoming)
    targets = set(pairs.values())
    for source_id, incoming_id in pairs.items():
        before, after = source._nodes[source_id], incoming._nodes[incoming_id]
        _check_rig(source._nodes, incoming._nodes, before, after, pairs, targets)
        outgoing, existing = before.get('motion', {}), after.get('motion', {})
        channels = outgoing.keys() | existing.keys()
        if channels - _CHANNELS.keys():
            raise ValueError(f'unsupported continuity motion on {incoming_id!r}')
        for channel, (default, low, high) in _CHANNELS.items():
            if channel not in channels:
                continue
            value = _sample(outgoing[channel], progress, source.duration) if channel in outgoing else default
            # The renderer clamps these channels after sampling, including on
            # a Bezier overshoot. Other channels must be representable as keys.
            if channel == 'scale':
                value = max(value, 0)
            elif channel == 'opacity':
                value = min(max(value, 0), 1)
            if not low <= value <= high:
                raise ValueError(f'sampled continuity value outside key range on {incoming_id}.{channel}')
            keys = list(existing.get(channel, ()))
            times = [key[0] / incoming.duration for key in keys]
            index = bisect_left(times, entry)
            if index < len(keys) and times[index] == entry:
                keys[index] = (entry_time, value, keys[index][2])
            else:
                keys.insert(index, (entry_time, value, 'linear'))
            if len(keys) > 256:
                raise ValueError(f'continuity would exceed 256 keys on {incoming_id}.{channel}')
            result.set_keyframes(incoming_id, channel, keys)
    return result


def _progress(scene, seconds, name):
    if (type(scene.duration) not in (int, float) or not .001 <= scene.duration <= 3600
            or type(seconds) not in (int, float) or not 0 <= seconds <= scene.duration):
        raise ValueError(f'{name} time must be within its scene')
    return seconds / scene.duration


def _suffixes(nodes, prefix):
    if not isinstance(prefix, str) or prefix not in nodes:
        raise ValueError(f'missing continuity prefix {prefix!r}')
    return {node_id[len(prefix):]: node_id for node_id in sorted(nodes)
            if node_id == prefix or node_id.startswith(prefix + '-')}


def _resolve(source, incoming, bindings):
    pairs, targets = {}, set()
    for pair in bindings:
        if not isinstance(pair, (list, tuple)) or len(pair) != 2:
            raise ValueError('continuity bindings must be pairs of node ID prefixes')
        old, new = pair
        left, right = _suffixes(source, old), _suffixes(incoming, new)
        if left.keys() != right.keys():
            raise ValueError(f'continuity prefixes {old!r} and {new!r} have different node suffixes')
        if pairs.keys() & left.values() or targets.intersection(right.values()):
            raise ValueError('overlapping continuity bindings')
        pairs.update((node_id, right[suffix]) for suffix, node_id in left.items())
        targets.update(right.values())
    return pairs


def _check_rig(source, incoming, before, after, pairs, targets):
    if any(before.get(field) != after.get(field) for field in _RIG_FIELDS) or (
            before.get('shape', {}).get('geometry') != after.get('shape', {}).get('geometry')):
        raise ValueError(f"incompatible continuity node {before['id']!r} -> {after['id']!r}")
    old, new = before.get('visual_link'), after.get('visual_link')
    if (old is not None or new is not None) and (old not in pairs or pairs[old] != new):
        raise ValueError(f"incompatible continuity visual link on {after['id']!r}")

    old, new = before['parent'], after['parent']
    seen = set()
    while old is not None or new is not None:
        if old in pairs and pairs[old] == new:
            return
        if (old != new or old in pairs or new in targets or old in seen
                or old not in source or new not in incoming
                or any(field in node for node in (source[old], incoming[new])
                       for field in ('motion', 'shape', 'arm', 'socket', 'visual_link'))):
            raise ValueError(f"unbound parent frame for continuity node {after['id']!r}")
        seen.add(old)
        old, new = source[old]['parent'], incoming[new]['parent']


def _sample(keys, progress, duration):
    # Match native Channel::sample: normalize authoring seconds, hold the
    # endpoints, and take the new key (not the left hold) at an exact key time.
    first = keys[0]
    for second in keys[1:]:
        if progress < second[0] / duration:
            start = first[0] / duration
            if progress <= start:
                return first[1]
            weight = _weight(first[2], (progress - start) / (second[0] / duration - start))
            return first[1] * (1 - weight) + second[1] * weight
        first = second
    return first[1]


def _weight(curve, t):
    if curve == 'linear':
        return t
    if curve == 'hold':
        return 0
    if curve == 'ease_in':
        return t * t
    if curve == 'ease_out':
        return t * (2 - t)
    if curve == 'ease_in_out':
        return t * t * (3 - 2 * t)
    x1, y1, x2, y2 = curve['bezier']

    def cubic(u, a, b):
        v = 1 - u
        return 3 * v * u * (v * a + u * b) + u * u * u

    lo, hi = 0., 1.
    for _ in range(52):
        mid = (lo + hi) * .5
        x = cubic(mid, x1, x2)
        if x == t:
            return cubic(mid, y1, y2)
        if x < t:
            lo = mid
        else:
            hi = mid
    return cubic((lo + hi) * .5, y1, y2)
