"""Author a bounded, seek-independent follow shot as ordinary camera tracks."""

from typing import Sequence, Union

from .camera import Camera2D, _bounded, _sequence

__all__ = ["follow_camera"]


def _clamp(value: float, low: float, high: float) -> float:
    return min(high, max(low, value))


def follow_camera(
    positions: Sequence[tuple[float, float]], *, fps: int, viewport: tuple[int, int],
    bounds: tuple[float, float, float, float], lead: float = 0, smoothing: float = 1,
    cuts: Sequence[int] = (), zoom: Union[float, Sequence[float]] = 1,
) -> Camera2D:
    """Follow one world position per frame with an axis-aligned, centered camera.

    ``bounds`` is (left, top, right, bottom) in world pixels. ``lead`` is a
    horizontal distance in the last direction of travel in the current shot.
    ``smoothing`` is the fraction of remaining distance moved per frame (1 is
    immediate). Each zero-based cut frame resets both smoothing and direction.
    """
    if (not _sequence(positions) or not 1 <= len(positions) <= 256
            or any(not _sequence(p) or len(p) != 2 or not all(_bounded(v, -10000, 10000) for v in p)
                   for p in positions)):
        raise ValueError("positions must be 1 to 256 world pixel pairs within ±10000")
    if type(fps) is not int or not 1 <= fps <= 240:
        raise ValueError("fps must be an integer in [1, 240]")
    if (not _sequence(viewport) or len(viewport) != 2
            or not all(type(v) is int and 1 <= v <= 8192 for v in viewport)):
        raise ValueError("viewport must be two integer dimensions in [1, 8192]")
    if (not _sequence(bounds) or len(bounds) != 4 or not all(_bounded(v, -10000, 10000) for v in bounds)
            or not (bounds[0] < bounds[2] and bounds[1] < bounds[3])):
        raise ValueError("bounds must be (left, top, right, bottom) within ±10000 with positive area")
    if not _bounded(lead, 0, 10000):
        raise ValueError("lead must be in [0, 10000] world pixels")
    if not _bounded(smoothing, 0, 1) or smoothing == 0:
        raise ValueError("smoothing must be in (0, 1]")

    count = len(positions)
    if (not _sequence(cuts) or any(type(frame) is not int or not 1 <= frame < count for frame in cuts)
            or any(a >= b for a, b in zip(cuts, cuts[1:]))):
        raise ValueError("cuts must be strictly increasing frame indices after 0 and before the end")
    cut_frames = set(cuts)
    width, height = viewport
    left, top, right, bottom = bounds
    minimum_zoom = max(width / (right - left), height / (bottom - top))
    scales = zoom if _sequence(zoom) else (zoom,) * count
    if len(scales) != count or not all(_bounded(scale, minimum_zoom, 10000) for scale in scales):
        raise ValueError("zoom must have one value or one per frame, fit the viewport in bounds, and be at most 10000")

    focus_keys, zoom_keys = [], []
    focus_x = focus_y = previous_x = 0.0
    direction = 0
    for frame, ((x, y), scale) in enumerate(zip(positions, scales)):
        reset = frame == 0 or frame in cut_frames
        if reset:
            direction = 0
        elif x != previous_x:
            direction = 1 if x > previous_x else -1
        previous_x = x
        half_w, half_h = width / (2 * scale), height / (2 * scale)
        x_min, x_max = left + half_w, right - half_w
        y_min, y_max = top + half_h, bottom - half_h
        target_x = _clamp(x + direction * lead, x_min, x_max)
        target_y = _clamp(y, y_min, y_max)
        if reset or smoothing == 1:
            focus_x, focus_y = target_x, target_y
        else:
            # Re-clamp against the current footprint if the lens widened.
            focus_x = _clamp(focus_x + smoothing * (target_x - focus_x), x_min, x_max)
            focus_y = _clamp(focus_y + smoothing * (target_y - focus_y), y_min, y_max)

        # The left key owns interpolation; hold it right up to the new shot.
        curve = "hold" if frame + 1 in cut_frames or frame == count - 1 else "linear"
        seconds = frame / fps
        focus_keys.append((seconds, (focus_x, focus_y), curve))
        zoom_keys.append((seconds, scale, curve))

    return Camera2D(screen_anchor=[(0, (width / 2, height / 2), "hold")], focus=focus_keys, zoom=zoom_keys)
