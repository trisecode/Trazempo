"""Bake fixed-arm FK/IK authoring to ordinary native X/Y target tracks."""

from bisect import bisect_right
from dataclasses import dataclass
from math import ceil, cos, hypot, radians, sin, sqrt
from sys import float_info
from typing import Sequence

from .graph import _joint_limits_pair

__all__ = ["FixedArm"]

_Point = tuple[float, float]
_Key = tuple[float, float, object]


def _smooth(u):
    return u * u * (3 - 2 * u)


def _mix(a, b, u):
    return a + u * (b - a)


def _point_mix(a, b, u):
    return _mix(a[0], b[0], u), _mix(a[1], b[1], u)


def _finite(value):
    return (isinstance(value, (float, int)) and not isinstance(value, bool)
            and -float_info.max <= value <= float_info.max)


def _pair(value, label, low, high):
    if (not isinstance(value, Sequence) or len(value) != 2
            or not all(_finite(v) and low <= v <= high for v in value)):
        raise ValueError(f"{label} must be two numbers in [{low}, {high}]")
    return tuple(value)


def _times(keys):
    times = [key[0] for key in keys]
    if (not times or not all(_finite(t) and t >= 0 for t in times)
            or any(a >= b for a, b in zip(times, times[1:]))):
        raise ValueError("expected nonnegative, strictly increasing key times in seconds")
    return times


def _segment(times, time):
    i = bisect_right(times, time) - 1
    if i < 0:
        return 0, 0, 0.
    if i == len(times) - 1:
        return i, i, 0.
    return i, i + 1, _smooth((time - times[i]) / (times[i + 1] - times[i]))


def _slopes(times, values):
    """Shape-preserving shared tangents; stop on plateaus and at axis extrema."""
    secants = [(b - a) / (t1 - t0) for a, b, t0, t1 in
               zip(values, values[1:], times, times[1:])]
    slopes = [0.]
    for a, b in zip(secants, secants[1:]):
        if a > 0 and b > 0 or a < 0 and b < 0:
            lo, hi = sorted((a, b), key=abs)
            slopes.append(lo * (2 / (1 + lo / hi)))
        else:
            slopes.append(0.)
    return [*slopes, 0.]


def _safe_curve(points, inner, outer, depth=10):
    """Certify a cubic via its convex hull, splitting inconclusive hulls."""
    a, b, c, d = points
    if not all(inner <= hypot(*p) <= outer for p in (a, d)):
        return False
    rx, ry = _point_mix(a, d, .5)
    ray = hypot(rx, ry)
    if (ray and all(x * (rx / ray) + y * (ry / ray) >= inner for x, y in points)
            and all(hypot(*p) <= outer for p in points)):
        return True
    if not depth:
        return False
    ab, bc, cd = (_point_mix(p, q, .5) for p, q in zip(points, points[1:]))
    left, right = _point_mix(ab, bc, .5), _point_mix(bc, cd, .5)
    mid = _point_mix(left, right, .5)
    return (_safe_curve((a, ab, left, mid), inner, outer, depth - 1)
            and _safe_curve((mid, right, cd, d), inner, outer, depth - 1))


@dataclass(frozen=True)
class FixedArm:
    """A rigid graph arm, using the same configuration and parent-local pixels."""

    lengths: _Point
    bend: str
    joint_limits: _Point
    shoulder: _Point = (0, 0)

    def __post_init__(self):
        object.__setattr__(self, "lengths", _pair(self.lengths, "lengths", .001, 10000))
        object.__setattr__(self, "shoulder", _pair(self.shoulder, "shoulder", -10000, 10000))
        object.__setattr__(self, "joint_limits", tuple(_joint_limits_pair(self.joint_limits)))
        if self.bend not in ("clockwise", "counterclockwise"):
            raise ValueError("expected clockwise or counterclockwise bend")

    def fk_wrist(self, heading: float, interior: float) -> _Point:
        """Project one pose forward (degrees, +X right, +Y down, 180° straight)."""
        if not _finite(heading):
            raise ValueError("FK heading must be finite")
        if not _finite(interior) or not self.joint_limits[0] <= interior <= self.joint_limits[1]:
            raise ValueError("FK interior outside joint_limits")
        upper, lower = self.lengths
        sign = 1 if self.bend == "clockwise" else -1
        a = radians(heading % 360)
        b = a - sign * radians(180 - interior)
        return (self.shoulder[0] + upper * cos(a) + lower * cos(b),
                self.shoulder[1] + upper * sin(a) + lower * sin(b))

    def bake(self, fk: Sequence[tuple[float, float, float]], contact: Sequence[tuple[float, _Point]],
             *, engage: _Point, release: _Point, max_step: float = 1/48) -> dict[str, list[_Key]]:
        """Return X/Y graph keys from FK poses and one window of contact targets.

        FK keys are (seconds, upper heading, elbow interior). Contact keys are
        (seconds, parent-local wrist); ends hold. Engage and release each give
        the start/end seconds of a smooth weight ramp. At both full-contact
        boundaries the FK wrist must match the contact track.
        """
        ft, ct = _times(fk), _times(contact)
        a, b = engage
        c, d = release
        if not (all(_finite(t) for t in (a, b, c, d)) and ft[0] <= a < b < c < d <= ft[-1]):
            raise ValueError("expected ordered engage and release windows inside FK keys")
        if not b <= ct[0] <= ct[-1] <= c:
            raise ValueError("contact keys must be within the full-contact interval")
        if not _finite(max_step) or max_step <= 0:
            raise ValueError("max_step must be positive and finite")
        for _, heading, interior in fk:
            self.fk_wrist(heading, interior)  # Validate source angles before interpolation.

        upper, lower = self.lengths
        sx, sy = self.shoulder
        span = upper + lower
        # Forward reach as a function of interior angle, not an inverse solve.
        chord = 2 * sqrt(upper * lower)
        near, far = (hypot(upper - lower, chord * sin(radians(a / 2))) for a in self.joint_limits)
        pad = 1e-9 * span + 1e-11 * max(abs(sx), abs(sy))
        inner, outer = near + pad, far - pad
        targets = [_pair(p, "contact target", -10000, 10000) for _, p in contact]
        if not all(inner <= hypot(x - sx, y - sy) <= outer for x, y in targets):
            raise ValueError("contact target outside safe reach")

        def free(t):
            i, j, u = _segment(ft, t)
            _, heading, interior = fk[i]
            _, end, bend = fk[j]
            heading %= 360
            delta = (end % 360 - heading + 180) % 360 - 180
            return self.fk_wrist(heading + u * delta, _mix(interior, bend, u))

        def planted(t):
            i, j, u = _segment(ct, t)
            return _point_mix(targets[i], targets[j], u)

        for switch in (b, c):
            if hypot(*(p - q for p, q in zip(free(switch), planted(switch)))) > span * 1e-9:
                raise ValueError(f"FK and contact do not match at {switch:g}s")

        cuts = sorted({*ft, *ct, a, b, c, d})
        times = [cuts[0]]
        for start, end in zip(cuts, cuts[1:]):
            spacing = (end - start) / max_step
            if spacing > 256 - len(times):
                raise ValueError("bake exceeds 256 keys; increase max_step or shorten the take")
            count = max(1, ceil(spacing))
            times.extend(_mix(start, end, n / count) for n in range(1, count))
            times.append(end)
        if any(t1 - t0 < 1e-9 for t0, t1 in zip(times, times[1:])):
            raise ValueError("baked key times must be at least 1 ns apart")

        def target(t):
            if t <= a or t >= d:
                return free(t)
            if b <= t <= c:
                return planted(t)
            weight = _smooth((t - a) / (b - a) if t < b else (d - t) / (d - c))
            return _point_mix(free(t), planted(t), weight)

        points = [target(t) for t in times]
        for p in points:
            _pair(p, "baked target", -10000, 10000)
        slopes = list(zip(*(_slopes(times, values) for values in zip(*points))))
        tracks = {"x": [], "y": []}
        for i, (start, end) in enumerate(zip(times, times[1:])):
            p, q = points[i:i + 2]
            third = (end - start) / 3
            m, n = [], []
            for axis, left, right, v0, v1 in zip(tracks, p, q, slopes[i], slopes[i + 1]):
                curve = "hold"
                if left != right:
                    y1 = (third * v0) / (right - left)
                    y2 = 1 - (third * v1) / (right - left)
                    curve = {"bezier": [1/3, y1, 2/3, y2]}
                    # Certify the serialized handles, not the pre-normalized tangents.
                    m.append(_mix(left, right, y1))
                    n.append(_mix(left, right, y2))
                else:
                    m.append(left)
                    n.append(left)
                tracks[axis].append((start, left, curve))
            if not _safe_curve([(x - sx, y - sy) for x, y in (p, m, n, q)], inner, outer):
                raise ValueError(f"baked curve leaves safe reach or could not be certified at {start:g}–{end:g}s")
        for axis, value in zip(tracks, points[-1]):
            tracks[axis].append((times[-1], value, "hold"))
        return tracks
